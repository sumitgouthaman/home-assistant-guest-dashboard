use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Request, StatusCode},
};
use ha_guest_dashboards::{
    admin_api::{build_admin_router, AppState},
    config::AppConfig,
    db::Database,
    guest_api::build_guest_router,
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
        mock_mode: true,
        ingress_strict,
        log_level: "error".into(),
        default_guest_scheme: "https".into(),
        trust_proxy_headers: true,
    });
    let state = AppState {
        config,
        db,
        ha,
        pin_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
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
    let tdbu_req = Request::builder()
        .method("POST")
        .uri("/api/guest/action")
        .header(header::HOST, "guest.home.sumitgt.com")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "192.168.1.99")
        .body(Body::from(
            json!({
                "device_id": blind_id,
                "action": "set_tdbu",
                "params": { "top": 100, "bottom": 25 }
            })
            .to_string(),
        ))
        .unwrap();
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
