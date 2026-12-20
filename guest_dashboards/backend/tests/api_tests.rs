use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use ha_guest_dashboards::{
    admin_api::{build_admin_router, AppState},
    config::{parse_trusted_proxies, AppConfig, AuthMode},
    db::Database,
    guest_api::{build_guest_router, PIN_LOCKOUT_MAX_FAILURES, PIN_LOCKOUT_WINDOW_SECS},
    ha::{mock::MockHaBackend, HaBackend},
    security::RateLimiter,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

fn test_state(ingress_strict: bool) -> (AppState, tempfile::NamedTempFile) {
    let tmp = tempfile::NamedTempFile::new().expect("temp db");
    let db = Arc::new(Database::open(tmp.path()).expect("open db"));
    let ha: Arc<dyn HaBackend> = Arc::new(MockHaBackend::new());
    let config = Arc::new(AppConfig {
        admin_port: 8099,
        guest_port: 8124,
        db_path: tmp.path().to_path_buf(),
        static_dir: PathBuf::from("../frontend/dist"),
        ha_url: "http://localhost:8123".into(),
        ha_token: None,
        auth_mode: AuthMode::Mock,
        mock_mode: true,
        ingress_strict,
        log_level: "error".into(),
        default_guest_scheme: "https".into(),
        trusted_proxies: parse_trusted_proxies(["172.30.33.0/24"]),
        internal_hostname: None,
    });
    let state = AppState {
        config,
        db,
        ha,
        pin_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
        pin_failure_limiter: Arc::new(RateLimiter::new(
            PIN_LOCKOUT_MAX_FAILURES,
            Duration::from_secs(PIN_LOCKOUT_WINDOW_SECS),
        )),
        action_limiter: Arc::new(RateLimiter::new(60, Duration::from_secs(60))),
    };
    (state, tmp)
}

async fn json_body(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(json!({}))
}

#[tokio::test]
async fn test_host_routing_and_isolation_and_tdbu_action() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());

    // Create dashboard A
    let create_a = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Guest Room",
                "hostnames": ["Guest.Home.SumitGT.com"],
                "enabled": true,
                "sections": [
                    {
                        "name": "Bedroom",
                        "show_quick_actions": true,
                        "devices": [
                            { "entity_id": "cover.guest_window_combined", "kind": "tdbu_blind", "display_name": "Window" },
                            { "entity_id": "light.guest_bedside_lamp", "kind": "lamp", "display_name": "Bedside" }
                        ]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap();
    let resp = admin.clone().oneshot(create_a).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    let dash_a = json_body(resp).await;
    let dash_a_id = dash_a["id"].as_str().unwrap().to_string();
    let blind_id = dash_a["sections"][0]["devices"][0]["id"].as_str().unwrap().to_string();
    let lamp_id = dash_a["sections"][0]["devices"][1]["id"].as_str().unwrap().to_string();

    // Hostname conflict returns 409
    let conflict = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Duplicate",
                "hostnames": ["guest.home.sumitgt.com"],
                "sections": []
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(admin.clone().oneshot(conflict).await.unwrap().status(), StatusCode::CONFLICT);

    // Create dashboard B with a different entity
    let create_b = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Living Room",
                "hostnames": ["living.home.sumitgt.com"],
                "enabled": true,
                "sections": [
                    {
                        "name": "Living",
                        "devices": [
                            { "entity_id": "switch.coffee_maker_plug", "kind": "smart_plug", "display_name": "Coffee" }
                        ]
                    }
                ]
            })
            .to_string(),
        ))
        .unwrap();
    let resp_b = admin.clone().oneshot(create_b).await.unwrap();
    assert_eq!(resp_b.status(), StatusCode::CREATED);
    let dash_b = json_body(resp_b).await;
    let coffee_id = dash_b["sections"][0]["devices"][0]["id"].as_str().unwrap().to_string();

    // Unknown host -> 404
    let unknown = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "unknown.home.sumitgt.com:8124")
        .body(Body::empty())
        .unwrap();
    assert_eq!(guest.clone().oneshot(unknown).await.unwrap().status(), StatusCode::NOT_FOUND);

    // Case-insensitive + port-stripped host match -> 200
    let get_a = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "GUEST.HOME.SUMITGT.COM:8124")
        .body(Body::empty())
        .unwrap();
    let resp = guest.clone().oneshot(get_a).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body_a = json_body(resp).await;
    assert_eq!(body_a["dashboard_name"], "Guest Room");
    // Ensure entity_id is not leaked to guest JSON
    assert!(body_a["sections"][0]["devices"][0].get("entity_id").is_none());

    // Cross-dashboard device action rejected (404)
    let cross = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "guest.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "device_id": coffee_id, "action": "toggle" }).to_string(),
        ))
        .unwrap();
    assert_eq!(guest.clone().oneshot(cross).await.unwrap().status(), StatusCode::NOT_FOUND);

    // Disallowed action for lamp rejected (400)
    let bad_action = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "guest.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "device_id": lamp_id, "action": "set_tdbu", "params": { "top": 80, "bottom": 20 } }).to_string(),
        ))
        .unwrap();
    assert_eq!(guest.clone().oneshot(bad_action).await.unwrap().status(), StatusCode::BAD_REQUEST);

    // Odd-width TDBU action (top=100, bottom=25 -> width=75) succeeds collision-safe!
    // Sent via a trusted proxy (NPM app range); the client forged the leftmost XFF hop.
    let mut tdbu_req = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "guest.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "6.6.6.6, 192.168.1.99")
        .body(Body::from(
            json!({
                "device_id": blind_id,
                "action": "set_tdbu",
                "params": { "top": 100, "bottom": 25 }
            })
            .to_string(),
        ))
        .unwrap();
    tdbu_req
        .extensions_mut()
        .insert(ConnectInfo("172.30.33.5:40000".parse::<SocketAddr>().unwrap()));
    let tdbu_resp = guest.clone().oneshot(tdbu_req).await.unwrap();
    assert_eq!(tdbu_resp.status(), StatusCode::OK);
    let tdbu_json = json_body(tdbu_resp).await;
    assert_eq!(tdbu_json["state"]["top_position"], 100);
    assert_eq!(tdbu_json["state"]["bottom_position"], 25);
    assert_eq!(tdbu_json["state"]["width"], 75);

    // Verify activity log recorded the action with forwarded client IP
    let act_req = Request::builder()
        .uri(format!("/api/admin/activity?dashboard_id={dash_a_id}"))
        .body(Body::empty())
        .unwrap();
    let act_json = json_body(admin.clone().oneshot(act_req).await.unwrap()).await;
    assert_eq!(act_json["entries"][0]["action"], "set_tdbu");
    assert_eq!(act_json["entries"][0]["client_ip"], "192.168.1.99");

    // Disable dashboard -> 403
    let disable_req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/admin/dashboards/{dash_a_id}/enabled"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "enabled": false }).to_string()))
        .unwrap();
    assert_eq!(admin.clone().oneshot(disable_req).await.unwrap().status(), StatusCode::OK);

    let get_disabled = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "guest.home.sumitgt.com")
        .body(Body::empty())
        .unwrap();
    assert_eq!(guest.clone().oneshot(get_disabled).await.unwrap().status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_pin_auth_invalidation_and_proxy_secret() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());

    let create = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Secure Suite",
                "hostnames": ["secure.home.sumitgt.com"],
                "enabled": true,
                "pin": "1234",
                "proxy_secret": "npm-secret-xyz",
                "sections": []
            })
            .to_string(),
        ))
        .unwrap();
    let dash = json_body(admin.clone().oneshot(create).await.unwrap()).await;
    let id = dash["id"].as_str().unwrap().to_string();

    // Missing proxy secret -> 403
    let no_secret = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "secure.home.sumitgt.com")
        .body(Body::empty())
        .unwrap();
    assert_eq!(guest.clone().oneshot(no_secret).await.unwrap().status(), StatusCode::FORBIDDEN);

    // Valid proxy secret, no PIN cookie -> 401
    let no_pin = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "secure.home.sumitgt.com")
        .header("x-guest-proxy-secret", "npm-secret-xyz")
        .body(Body::empty())
        .unwrap();
    assert_eq!(guest.clone().oneshot(no_pin).await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // Wrong PIN -> 401
    let bad_pin = Request::builder()
        .method("POST")
        .uri("/api/guest/auth/pin")
        .header(header::HOST, "secure.home.sumitgt.com")
        .header("x-guest-proxy-secret", "npm-secret-xyz")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "pin": "9999" }).to_string()))
        .unwrap();
    assert_eq!(guest.clone().oneshot(bad_pin).await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // Correct PIN -> 200 with session cookie
    let good_pin = Request::builder()
        .method("POST")
        .uri("/api/guest/auth/pin")
        .header(header::HOST, "secure.home.sumitgt.com")
        .header("x-guest-proxy-secret", "npm-secret-xyz")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "pin": "1234" }).to_string()))
        .unwrap();
    let pin_resp = guest.clone().oneshot(good_pin).await.unwrap();
    assert_eq!(pin_resp.status(), StatusCode::OK);
    let cookie = pin_resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Valid cookie -> 200
    let ok_req = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "secure.home.sumitgt.com")
        .header("x-guest-proxy-secret", "npm-secret-xyz")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(guest.clone().oneshot(ok_req).await.unwrap().status(), StatusCode::OK);

    // Update PIN -> bumps pin_version -> old cookie rejected (401)
    let update = Request::builder()
        .method("PUT")
        .uri(format!("/api/admin/dashboards/{id}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Secure Suite",
                "hostnames": ["secure.home.sumitgt.com"],
                "enabled": true,
                "pin": "5678",
                "sections": []
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(admin.clone().oneshot(update).await.unwrap().status(), StatusCode::OK);

    let stale_cookie = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "secure.home.sumitgt.com")
        .header("x-guest-proxy-secret", "npm-secret-xyz")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        guest.clone().oneshot(stale_cookie).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn test_admin_ingress_ip_guard() {
    let (state, _tmp) = test_state(true);
    let admin = build_admin_router(state);

    // Allowed Supervisor IP (172.30.32.2)
    let mut req_ok = Request::builder()
        .uri("/api/admin/status")
        .body(Body::empty())
        .unwrap();
    req_ok
        .extensions_mut()
        .insert(ConnectInfo("172.30.32.2:54321".parse::<SocketAddr>().unwrap()));
    assert_eq!(admin.clone().oneshot(req_ok).await.unwrap().status(), StatusCode::OK);

    // Blocked LAN IP (192.168.1.50)
    let mut req_denied = Request::builder()
        .uri("/api/admin/status")
        .body(Body::empty())
        .unwrap();
    req_denied
        .extensions_mut()
        .insert(ConnectInfo("192.168.1.50:54321".parse::<SocketAddr>().unwrap()));
    assert_eq!(
        admin.clone().oneshot(req_denied).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}

/// Create a PIN-protected dashboard and return its id.
async fn create_pin_dashboard(admin: &axum::Router, host: &str, pin: &str) -> String {
    let create = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "name": host, "hostnames": [host], "enabled": true, "pin": pin, "sections": [] })
                .to_string(),
        ))
        .unwrap();
    let resp = admin.clone().oneshot(create).await.unwrap();
    assert_eq!(resp.status(), StatusCode::CREATED);
    json_body(resp).await["id"].as_str().unwrap().to_string()
}

/// POST a PIN attempt from `peer`, with an optional X-Forwarded-For header.
async fn pin_attempt(
    guest: &axum::Router,
    host: &str,
    pin: &str,
    peer: &str,
    xff: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/api/guest/auth/pin")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(x) = xff {
        builder = builder.header("x-forwarded-for", x);
    }
    let mut req = builder
        .body(Body::from(json!({ "pin": pin }).to_string()))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
    let resp = guest.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    (status, json_body(resp).await)
}

#[tokio::test]
async fn test_spoofed_xff_from_untrusted_peer_does_not_bypass_pin_limit() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());
    let host = "spoof.home.sumitgt.com";
    create_pin_dashboard(&admin, host, "123456").await;

    // A LAN client connecting directly, forging a new X-Forwarded-For each time.
    for i in 0..5 {
        let fake = format!("10.9.8.{i}");
        let (status, _) = pin_attempt(&guest, host, "000000", "192.168.1.50:5000", Some(&fake)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {i}");
    }
    let (status, body) =
        pin_attempt(&guest, host, "000000", "192.168.1.50:5000", Some("10.9.8.200")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"], "rate_limited");
}

#[tokio::test]
async fn test_dashboard_pin_lockout_is_independent_of_ip() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());
    let host = "lock.home.sumitgt.com";
    let other = "other.home.sumitgt.com";
    let id = create_pin_dashboard(&admin, host, "123456").await;
    create_pin_dashboard(&admin, other, "654321").await;

    // Through a trusted proxy, each attempt claims a different client IP
    // (as a LAN client can do via NPM's X-Real-IP handling).
    for i in 0..PIN_LOCKOUT_MAX_FAILURES {
        let xff = format!("192.168.2.{i}");
        let (status, _) = pin_attempt(&guest, host, "000000", "172.30.33.5:5000", Some(&xff)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {i}");
    }

    // Even the correct PIN is refused while locked.
    let (status, body) =
        pin_attempt(&guest, host, "123456", "172.30.33.5:5000", Some("192.168.2.250")).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"], "pin_locked");

    // Another dashboard is unaffected.
    let (status, _) = pin_attempt(&guest, other, "654321", "172.30.33.5:5000", Some("192.168.2.1")).await;
    assert_eq!(status, StatusCode::OK);

    // Changing the PIN (admin action) clears the lockout.
    let update = Request::builder()
        .method("PUT")
        .uri(format!("/api/admin/dashboards/{id}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "name": host, "hostnames": [host], "enabled": true, "pin": "777777", "sections": [] })
                .to_string(),
        ))
        .unwrap();
    assert_eq!(admin.clone().oneshot(update).await.unwrap().status(), StatusCode::OK);
    let (status, _) = pin_attempt(&guest, host, "777777", "172.30.33.5:5000", Some("192.168.2.251")).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn test_successful_pins_do_not_count_toward_lockout() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());
    let host = "ok.home.sumitgt.com";
    create_pin_dashboard(&admin, host, "123456").await;

    for i in 0..(PIN_LOCKOUT_MAX_FAILURES + 5) {
        let xff = format!("192.168.3.{i}");
        let (status, _) = pin_attempt(&guest, host, "123456", "172.30.33.5:5000", Some(&xff)).await;
        assert_eq!(status, StatusCode::OK, "attempt {i}");
    }
}

#[tokio::test]
async fn test_admin_status_reports_auth_mode() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state);
    let req = Request::builder().uri("/api/admin/status").body(Body::empty()).unwrap();
    let body = json_body(admin.oneshot(req).await.unwrap()).await;
    assert_eq!(body["auth_mode"], "mock");
    assert!(body["internal_hostname"].is_null());
}

#[tokio::test]
async fn test_automation_allowlist_and_skip_condition_and_migration() {
    let (state, _tmp) = test_state(false);
    let admin = build_admin_router(state.clone());
    let guest = build_guest_router(state.clone());

    // Entity picker includes automation.* entities with suggested_kind == "automation"
    let ent_req = Request::builder().uri("/api/admin/entities").body(Body::empty()).unwrap();
    let ent_body = json_body(admin.clone().oneshot(ent_req).await.unwrap()).await;
    let entities = ent_body["entities"].as_array().expect("entities array");
    let goodnight_ent = entities
        .iter()
        .find(|e| e["entity_id"] == "automation.guest_goodnight")
        .expect("goodnight automation in picker");
    assert_eq!(goodnight_ent["suggested_kind"], "automation");

    // Domain mismatch validations rejected (400)
    let bad_kind_req = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Bad 1",
                "hostnames": ["bad1.home.sumitgt.com"],
                "sections": [{
                    "name": "Room",
                    "devices": [{ "entity_id": "light.guest_bedside_lamp", "kind": "automation", "display_name": "Wrong" }]
                }]
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(admin.clone().oneshot(bad_kind_req).await.unwrap().status(), StatusCode::BAD_REQUEST);

    let bad_domain_req = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Bad 2",
                "hostnames": ["bad2.home.sumitgt.com"],
                "sections": [{
                    "name": "Room",
                    "devices": [{ "entity_id": "automation.guest_goodnight", "kind": "smart_plug", "display_name": "Wrong" }]
                }]
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(admin.clone().oneshot(bad_domain_req).await.unwrap().status(), StatusCode::BAD_REQUEST);

    // Create dashboard with two automations: skip_condition true and false
    let create = Request::builder()
        .method("POST")
        .uri("/api/admin/dashboards")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Auto Suite",
                "hostnames": ["auto.home.sumitgt.com"],
                "enabled": true,
                "sections": [{
                    "name": "Guest Room",
                    "show_quick_actions": true,
                    "devices": [
                        {
                            "entity_id": "automation.guest_goodnight",
                            "kind": "automation",
                            "display_name": "Goodnight",
                            "skip_condition": true
                        },
                        {
                            "entity_id": "automation.guest_movie_mode",
                            "kind": "automation",
                            "display_name": "Movie Mode",
                            "skip_condition": false
                        }
                    ]
                }]
            })
            .to_string(),
        ))
        .unwrap();
    let create_resp = admin.clone().oneshot(create).await.unwrap();
    assert_eq!(create_resp.status(), StatusCode::CREATED);
    let dash = json_body(create_resp).await;
    let dash_id = dash["id"].as_str().unwrap().to_string();
    let sec_id = dash["sections"][0]["id"].as_str().unwrap().to_string();
    let goodnight_id = dash["sections"][0]["devices"][0]["id"].as_str().unwrap().to_string();
    let movie_id = dash["sections"][0]["devices"][1]["id"].as_str().unwrap().to_string();

    // Admin GET preserves both skip_condition flags
    let admin_get = Request::builder()
        .uri(format!("/api/admin/dashboards/{dash_id}"))
        .body(Body::empty())
        .unwrap();
    let admin_dash = json_body(admin.clone().oneshot(admin_get).await.unwrap()).await;
    assert_eq!(admin_dash["sections"][0]["devices"][0]["skip_condition"], true);
    assert_eq!(admin_dash["sections"][0]["devices"][1]["skip_condition"], false);

    // Guest GET hides entity_id and skip_condition
    let guest_get = Request::builder()
        .uri("/api/guest/dashboard")
        .header(header::HOST, "auto.home.sumitgt.com")
        .body(Body::empty())
        .unwrap();
    let guest_dash = json_body(guest.clone().oneshot(guest_get).await.unwrap()).await;
    assert!(guest_dash["sections"][0]["devices"][0].get("entity_id").is_none());
    assert!(guest_dash["sections"][0]["devices"][0].get("skip_condition").is_none());
    assert!(guest_dash["sections"][0]["devices"][1].get("skip_condition").is_none());

    // Trigger both automations; attempt to override skip_condition from guest params on movie_mode
    let trig1 = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "auto.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "device_id": goodnight_id, "action": "trigger" }).to_string(),
        ))
        .unwrap();
    assert_eq!(guest.clone().oneshot(trig1).await.unwrap().status(), StatusCode::OK);

    let trig2 = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "auto.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "device_id": movie_id,
                "action": "trigger",
                "params": { "skip_condition": true }
            })
            .to_string(),
        ))
        .unwrap();
    assert_eq!(guest.clone().oneshot(trig2).await.unwrap().status(), StatusCode::OK);

    // Backend received admin-configured skip_condition values, ignoring guest params
    let s1 = state.ha.get_state("automation.guest_goodnight").unwrap();
    assert_eq!(s1.attributes["last_skip_condition"], true);
    assert_eq!(s1.attributes["triggered_count"], 1);
    let s2 = state.ha.get_state("automation.guest_movie_mode").unwrap();
    assert_eq!(s2.attributes["last_skip_condition"], false);
    assert_eq!(s2.attributes["triggered_count"], 1);

    // Activity log records trigger action and admin-configured skip_condition
    let act_req = Request::builder()
        .uri(format!("/api/admin/activity?dashboard_id={dash_id}"))
        .body(Body::empty())
        .unwrap();
    let act = json_body(admin.clone().oneshot(act_req).await.unwrap()).await;
    assert_eq!(act["entries"][0]["action"], "trigger");
    assert_eq!(act["entries"][0]["details"]["skip_condition"], false);
    assert_eq!(act["entries"][1]["action"], "trigger");
    assert_eq!(act["entries"][1]["details"]["skip_condition"], true);

    // Section quick action does not trigger automations
    let sec_act = Request::builder()
        .method("POST")
        .uri("/api/guest/section-action")
        .header(header::HOST, "auto.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "section_id": sec_id, "action": "lights_off" }).to_string(),
        ))
        .unwrap();
    let sec_body = json_body(guest.clone().oneshot(sec_act).await.unwrap()).await;
    assert_eq!(sec_body["applied"], 0);
    assert_eq!(
        state.ha.get_state("automation.guest_goodnight").unwrap().attributes["triggered_count"],
        1
    );

    // Disallowed actions on automations return 400
    for forbidden_action in ["turn_off", "turn_on", "toggle"] {
        let bad = Request::builder()
            .method("POST")
            .uri("/api/guest/action")
            .header(header::HOST, "auto.home.sumitgt.com")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({ "device_id": goodnight_id, "action": forbidden_action }).to_string(),
            ))
            .unwrap();
        assert_eq!(
            guest.clone().oneshot(bad).await.unwrap().status(),
            StatusCode::BAD_REQUEST,
            "action {forbidden_action} must be rejected"
        );
    }

    // Legacy SQLite migration: 7-column devices table without skip_condition column
    let legacy_tmp = tempfile::NamedTempFile::new().expect("legacy temp db");
    {
        let conn = rusqlite::Connection::open(legacy_tmp.path()).expect("open legacy sqlite");
        conn.execute_batch(
            "
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE dashboards (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                hostnames TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                pin_hash TEXT,
                pin_version INTEGER NOT NULL DEFAULT 1,
                proxy_secret TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE sections (
                id TEXT PRIMARY KEY,
                dashboard_id TEXT NOT NULL REFERENCES dashboards(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL,
                show_quick_actions INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE devices (
                id TEXT PRIMARY KEY,
                section_id TEXT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
                entity_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                display_name TEXT NOT NULL,
                icon TEXT,
                sort_order INTEGER NOT NULL
            );
            INSERT INTO dashboards VALUES ('d1', 'Legacy', '[\"legacy.local\"]', 1, NULL, 1, NULL, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
            INSERT INTO sections VALUES ('s1', 'd1', 'Room', 0, 1);
            INSERT INTO devices VALUES ('dev1', 's1', 'automation.guest_goodnight', 'automation', 'Legacy Auto', 'moon', 0);
            ",
        )
        .expect("seed legacy schema");
    }

    let migrated_db = Database::open(legacy_tmp.path()).expect("migrate legacy db");
    let loaded = migrated_db.get_dashboard("d1").expect("load migrated dashboard");
    assert_eq!(loaded.sections[0].devices[0].skip_condition, true);

    migrated_db
        .update_dashboard(
            "d1",
            serde_json::from_value(json!({
                "name": "Legacy",
                "hostnames": ["legacy.local"],
                "enabled": true,
                "sections": [{
                    "id": "s1",
                    "name": "Room",
                    "show_quick_actions": true,
                    "devices": [{
                        "id": "dev1",
                        "entity_id": "automation.guest_goodnight",
                        "kind": "automation",
                        "display_name": "Legacy Auto",
                        "icon": "moon",
                        "skip_condition": false
                    }]
                }]
            }))
            .unwrap(),
        )
        .expect("update migrated dashboard");
    let reloaded = migrated_db.get_dashboard("d1").expect("reload migrated dashboard");
    assert_eq!(reloaded.sections[0].devices[0].skip_condition, false);
}
