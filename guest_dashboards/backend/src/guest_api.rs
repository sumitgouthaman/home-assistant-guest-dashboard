use crate::admin_api::AppState;
use crate::models::{
    sanitize_device_state, Dashboard, DeviceConfig, DeviceKind, GuestActionRequest,
    GuestDashboardView, GuestDeviceView, GuestSectionActionRequest, GuestSectionView,
    GuestSseEvent, PinAuthRequest,
};
use crate::security::{
    constant_time_eq, extract_cookie, resolve_client_ip, sign_session_token, verify_pin,
    verify_session_token, SESSION_COOKIE_NAME,
};
use crate::tdbu;
use axum::{
    extract::{ConnectInfo, State},
    http::{header, Extensions, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Response,
    },
    routing::{get, post},
    Json, Router,
};
use futures_util::stream::Stream;
use serde_json::json;
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;
use tower_http::services::ServeDir;

const SESSION_TTL_SECS: i64 = 7 * 24 * 3600; // 7 days

/// Wrong PINs allowed per dashboard (from any client) within the lockout window.
pub const PIN_LOCKOUT_MAX_FAILURES: usize = 20;
/// Lockout window: once the limit is hit, PIN entry stays locked until old failures age out.
pub const PIN_LOCKOUT_WINDOW_SECS: u64 = 15 * 60;

pub fn build_guest_router(state: AppState) -> Router {
    let assets_dir = state.config.static_dir.join("assets");

    Router::new()
        .route("/", get(serve_guest_html))
        .route("/guest.html", get(serve_guest_html))
        .route("/manifest.webmanifest", get(serve_manifest))
        .route("/api/guest/auth/pin", post(auth_pin))
        .route("/api/guest/dashboard", get(get_dashboard))
        .route("/api/guest/stream", get(stream_updates))
        .route("/api/guest/action", post(handle_action))
        .route("/api/guest/section-action", post(handle_section_action))
        .nest_service("/assets", ServeDir::new(assets_dir))
        .with_state(state)
}

enum ResolvedDashboard {
    Ready(Dashboard),
    Err(Response),
}

fn resolve_dashboard(
    state: &AppState,
    headers: &HeaderMap,
    require_pin_cookie: bool,
    html_mode: bool,
) -> ResolvedDashboard {
    let raw_host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let dash = match state.db.find_dashboard_by_host(raw_host) {
        Ok(Some(d)) => d,
        Ok(None) => {
            let resp = if html_mode {
                (
                    StatusCode::NOT_FOUND,
                    Html(NOT_FOUND_HTML.to_string()),
                )
                    .into_response()
            } else {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": "not_found" })),
                )
                    .into_response()
            };
            return ResolvedDashboard::Err(resp);
        }
        Err(e) => {
            tracing::error!(error = %e, "Failed to look up dashboard by host");
            return ResolvedDashboard::Err(
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "internal_error" })),
                )
                    .into_response(),
            );
        }
    };

    // Optional Nginx Proxy Manager shared secret header check
    if let Some(expected_secret) = dash.proxy_secret.as_deref().filter(|s| !s.is_empty()) {
        let provided = headers
            .get("x-guest-proxy-secret")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !constant_time_eq(provided, expected_secret) {
            let resp = if html_mode {
                (StatusCode::FORBIDDEN, Html(FORBIDDEN_HTML.to_string())).into_response()
            } else {
                (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": "proxy_secret_invalid" })),
                )
                    .into_response()
            };
            return ResolvedDashboard::Err(resp);
        }
    }

    if !dash.enabled {
        let resp = if html_mode {
            (
                StatusCode::FORBIDDEN,
                Html(PAUSED_HTML.replace("{{NAME}}", &escape_html(&dash.name))),
            )
                .into_response()
        } else {
            (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "dashboard_disabled" })),
            )
                .into_response()
        };
        return ResolvedDashboard::Err(resp);
    }

    if require_pin_cookie && dash.has_pin {
        let cookie_hdr = headers.get(header::COOKIE).and_then(|v| v.to_str().ok());
        let token = extract_cookie(cookie_hdr, SESSION_COOKIE_NAME);
        let valid = token.is_some_and(|tok| {
            verify_session_token(&state.db.session_secret, &tok, &dash.id, dash.pin_version)
        });
        if !valid {
            return ResolvedDashboard::Err(
                (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "pin_required", "dashboard_name": dash.name })),
                )
                    .into_response(),
            );
        }
    }

    ResolvedDashboard::Ready(dash)
}

fn client_ip_from_request(
    state: &AppState,
    headers: &HeaderMap,
    connect_info: Option<&ConnectInfo<SocketAddr>>,
) -> String {
    let Some(peer) = connect_info.map(|ci| ci.0.ip()) else {
        return "unknown".into();
    };
    let xff = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok());
    resolve_client_ip(peer, xff, &state.config.trusted_proxies).to_string()
}

async fn serve_guest_html(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match resolve_dashboard(&state, &headers, false, true) {
        ResolvedDashboard::Err(resp) => resp,
        ResolvedDashboard::Ready(dash) => {
            let path = state.config.static_dir.join("guest.html");
            match tokio::fs::read_to_string(&path).await {
                Ok(html) => {
                    let titled = html.replace(
                        "<title>Guest Dashboard</title>",
                        &format!("<title>{}</title>", escape_html(&dash.name)),
                    );
                    Html(titled).into_response()
                }
                Err(_) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Guest UI not built yet. Run npm run build in frontend/.",
                )
                    .into_response(),
            }
        }
    }
}

async fn serve_manifest(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let dash = match resolve_dashboard(&state, &headers, false, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return resp,
    };

    let manifest = json!({
        "name": dash.name,
        "short_name": dash.name,
        "start_url": "/",
        "display": "standalone",
        "background_color": "#0f172a",
        "theme_color": "#0f172a",
        "description": "Home guest controls"
    });
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/manifest+json")],
        manifest.to_string(),
    )
        .into_response()
}

async fn auth_pin(
    State(state): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Json(req): Json<PinAuthRequest>,
) -> Response {
    let dash = match resolve_dashboard(&state, &headers, false, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return resp,
    };

    let Some(pin_hash) = dash.pin_hash.as_deref() else {
        return Json(json!({ "ok": true })).into_response();
    };

    // Per-dashboard lockout, independent of client IP. Keyed by pin_version so that
    // changing the PIN in the admin UI clears an active lockout.
    let lockout_key = format!("{}:{}", dash.id, dash.pin_version);
    if state.pin_failure_limiter.is_limited(&lockout_key) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "pin_locked" })),
        )
            .into_response();
    }

    let ip = client_ip_from_request(&state, &headers, extensions.get::<ConnectInfo<SocketAddr>>());
    if !state.pin_limiter.allow(&format!("{}:{}", dash.id, ip)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "rate_limited" })),
        )
            .into_response();
    }

    if !verify_pin(req.pin.trim(), pin_hash) {
        state.pin_failure_limiter.record(&lockout_key);
        tracing::warn!(dashboard = %dash.name, client_ip = %ip, "Incorrect guest PIN attempt");
        if state.pin_failure_limiter.is_limited(&lockout_key) {
            tracing::warn!(
                dashboard = %dash.name,
                max_failures = PIN_LOCKOUT_MAX_FAILURES,
                window_secs = PIN_LOCKOUT_WINDOW_SECS,
                "PIN entry locked for this dashboard after too many incorrect attempts"
            );
        }
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_pin" })),
        )
            .into_response();
    }

    let token = sign_session_token(
        &state.db.session_secret,
        &dash.id,
        dash.pin_version,
        SESSION_TTL_SECS,
    );
    let cookie = format!(
        "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}"
    );
    let mut resp = Json(json!({ "ok": true })).into_response();
    resp.headers_mut()
        .insert(header::SET_COOKIE, cookie.parse().unwrap());
    resp
}

async fn get_dashboard(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let dash = match resolve_dashboard(&state, &headers, true, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return resp,
    };

    let sections = dash
        .sections
        .iter()
        .map(|sec| {
            let devices = sec
                .devices
                .iter()
                .map(|dev| {
                    let raw = state.ha.get_state(&dev.entity_id);
                    GuestDeviceView {
                        id: dev.id.clone(),
                        kind: dev.kind,
                        display_name: dev.display_name.clone(),
                        icon: dev.icon.clone(),
                        state: sanitize_device_state(dev.kind, raw.as_ref()),
                    }
                })
                .collect();
            GuestSectionView {
                id: sec.id.clone(),
                name: sec.name.clone(),
                show_quick_actions: sec.show_quick_actions,
                devices,
            }
        })
        .collect();

    Json(GuestDashboardView {
        dashboard_name: dash.name,
        sections,
    })
    .into_response()
}

async fn stream_updates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Response> {
    let dash = match resolve_dashboard(&state, &headers, true, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return Err(resp),
    };

    // Map entity_id -> Vec<(device_id, kind)> strictly scoped to this dashboard
    let mut entity_map: HashMap<String, Vec<(String, DeviceKind)>> = HashMap::new();
    for sec in &dash.sections {
        for dev in &sec.devices {
            entity_map
                .entry(dev.entity_id.clone())
                .or_default()
                .push((dev.id.clone(), dev.kind));
        }
    }

    let mut rx = state.ha.subscribe();
    let (tx, mpsc_rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(entity) => {
                    let Some(targets) = entity_map.get(&entity.entity_id) else {
                        continue;
                    };
                    for (device_id, kind) in targets {
                        let payload = GuestSseEvent {
                            device_id: device_id.clone(),
                            state: sanitize_device_state(*kind, Some(&entity)),
                        };
                        if let Ok(data) = serde_json::to_string(&payload) {
                            if tx
                                .send(Ok(Event::default().event("state").data(data)))
                                .await
                                .is_err()
                            {
                                return;
                            }
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    Ok(Sse::new(ReceiverStream::new(mpsc_rx)).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(25))
            .text("ping"),
    ))
}

async fn handle_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Json(req): Json<GuestActionRequest>,
) -> Response {
    let dash = match resolve_dashboard(&state, &headers, true, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return resp,
    };

    let ip = client_ip_from_request(&state, &headers, extensions.get::<ConnectInfo<SocketAddr>>());
    if !state.action_limiter.allow(&format!("{}:{}", dash.id, ip)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "rate_limited" })),
        )
            .into_response();
    }

    let Some(device) = dash
        .sections
        .iter()
        .flat_map(|s| s.devices.iter())
        .find(|d| d.id == req.device_id)
        .cloned()
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "device_not_found" })),
        )
            .into_response();
    };

    if let Err(resp) = dispatch_device_action(&state, &dash, &device, &req.action, &req.params, &ip).await {
        return resp;
    }

    let latest = state.ha.get_state(&device.entity_id);
    Json(json!({
        "ok": true,
        "device_id": device.id,
        "state": sanitize_device_state(device.kind, latest.as_ref()),
    }))
    .into_response()
}

async fn handle_section_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    extensions: Extensions,
    Json(req): Json<GuestSectionActionRequest>,
) -> Response {
    let dash = match resolve_dashboard(&state, &headers, true, false) {
        ResolvedDashboard::Ready(d) => d,
        ResolvedDashboard::Err(resp) => return resp,
    };

    let ip = client_ip_from_request(&state, &headers, extensions.get::<ConnectInfo<SocketAddr>>());
    if !state.action_limiter.allow(&format!("{}:{}", dash.id, ip)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "rate_limited" })),
        )
            .into_response();
    }

    let Some(section) = dash
        .sections
        .iter()
        .find(|s| s.id == req.section_id)
        .cloned()
    else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "section_not_found" })),
        )
            .into_response();
    };

    let mut applied = 0usize;
    for dev in &section.devices {
        let mapped: Option<(&str, serde_json::Value)> = match (req.action.as_str(), dev.kind) {
            ("lights_off", DeviceKind::Lamp) => Some(("turn_off", json!({}))),
            ("lights_on", DeviceKind::Lamp) => Some(("turn_on", json!({}))),
            ("plugs_off", DeviceKind::SmartPlug) => Some(("turn_off", json!({}))),
            ("blinds_open", DeviceKind::Blind) => Some(("open", json!({}))),
            ("blinds_close", DeviceKind::Blind) => Some(("close", json!({}))),
            ("blinds_open", DeviceKind::TdbuBlind) => Some(("set_tdbu", json!({ "top": 100, "bottom": 100 }))),
            ("blinds_close", DeviceKind::TdbuBlind) => Some(("set_tdbu", json!({ "top": 100, "bottom": 0 }))),
            ("blinds_privacy", DeviceKind::TdbuBlind) => Some(("set_tdbu", json!({ "top": 50, "bottom": 0 }))),
            _ => None,
        };

        if let Some((action, params)) = mapped {
            if dispatch_device_action(&state, &dash, dev, action, &params, &ip)
                .await
                .is_ok()
            {
                applied += 1;
            }
        }
    }

    if applied == 0 && !matches!(req.action.as_str(), "lights_off" | "lights_on" | "plugs_off" | "blinds_open" | "blinds_close" | "blinds_privacy") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "unsupported_section_action" })),
        )
            .into_response();
    }

    Json(json!({ "ok": true, "applied": applied })).into_response()
}

async fn dispatch_device_action(
    state: &AppState,
    dash: &Dashboard,
    device: &DeviceConfig,
    action: &str,
    params: &serde_json::Value,
    client_ip: &str,
) -> Result<(), Response> {
    let entity_id = &device.entity_id;
    let domain = entity_id.split('.').next().unwrap_or("");

    let (svc_domain, svc_name, svc_data): (&str, &str, serde_json::Value) = match (device.kind, action) {
        (DeviceKind::Lamp, "toggle") => ("light", "toggle", json!({ "entity_id": entity_id })),
        (DeviceKind::Lamp, "turn_on") => {
            let mut d = json!({ "entity_id": entity_id });
            if let Some(pct) = params.get("brightness_pct").and_then(|v| v.as_f64()) {
                d["brightness_pct"] = json!(pct.round().clamp(0.0, 100.0) as u8);
            }
            if let Some(k) = params.get("color_temp_kelvin").and_then(|v| v.as_u64()) {
                d["color_temp_kelvin"] = json!(k.clamp(1500, 9000));
            }
            if let Some(rgb) = params.get("rgb_color").and_then(|v| v.as_array()) {
                if rgb.len() == 3 {
                    let r = rgb[0].as_u64().unwrap_or(255).min(255);
                    let g = rgb[1].as_u64().unwrap_or(255).min(255);
                    let b = rgb[2].as_u64().unwrap_or(255).min(255);
                    d["rgb_color"] = json!([r, g, b]);
                }
            }
            ("light", "turn_on", d)
        }
        (DeviceKind::Lamp, "turn_off") => ("light", "turn_off", json!({ "entity_id": entity_id })),
        (DeviceKind::Lamp, "set_brightness") => {
            let pct = params
                .get("brightness_pct")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| bad_req("brightness_pct is required"))?;
            let pct = pct.round().clamp(0.0, 100.0) as u8;
            if pct == 0 {
                ("light", "turn_off", json!({ "entity_id": entity_id }))
            } else {
                (
                    "light",
                    "turn_on",
                    json!({ "entity_id": entity_id, "brightness_pct": pct }),
                )
            }
        }
        (DeviceKind::Lamp, "set_color_temp") => {
            let kelvin = params
                .get("color_temp_kelvin")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| bad_req("color_temp_kelvin is required"))?;
            (
                "light",
                "turn_on",
                json!({ "entity_id": entity_id, "color_temp_kelvin": kelvin.clamp(1500, 9000) }),
            )
        }
        (DeviceKind::Lamp, "set_color") => {
            let arr = params
                .get("rgb_color")
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .ok_or_else(|| bad_req("rgb_color [r,g,b] is required"))?;
            let r = arr[0].as_u64().ok_or_else(|| bad_req("invalid r"))?.min(255);
            let g = arr[1].as_u64().ok_or_else(|| bad_req("invalid g"))?.min(255);
            let b = arr[2].as_u64().ok_or_else(|| bad_req("invalid b"))?.min(255);
            (
                "light",
                "turn_on",
                json!({ "entity_id": entity_id, "rgb_color": [r, g, b] }),
            )
        }
        (DeviceKind::SmartPlug, "toggle") if matches!(domain, "switch" | "input_boolean") => {
            (domain, "toggle", json!({ "entity_id": entity_id }))
        }
        (DeviceKind::SmartPlug, "turn_on") if matches!(domain, "switch" | "input_boolean") => {
            (domain, "turn_on", json!({ "entity_id": entity_id }))
        }
        (DeviceKind::SmartPlug, "turn_off") if matches!(domain, "switch" | "input_boolean") => {
            (domain, "turn_off", json!({ "entity_id": entity_id }))
        }
        (DeviceKind::Blind, "open") => ("cover", "open_cover", json!({ "entity_id": entity_id })),
        (DeviceKind::Blind, "close") => ("cover", "close_cover", json!({ "entity_id": entity_id })),
        (DeviceKind::Blind, "stop") => ("cover", "stop_cover", json!({ "entity_id": entity_id })),
        (DeviceKind::Blind, "set_position") => {
            let pos = params
                .get("position")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| bad_req("position is required"))?;
            (
                "cover",
                "set_cover_position",
                json!({ "entity_id": entity_id, "position": pos.round().clamp(0.0, 100.0) as u8 }),
            )
        }
        (DeviceKind::Blind, "set_tilt") => {
            let tilt = params
                .get("tilt_position")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| bad_req("tilt_position is required"))?;
            (
                "cover",
                "set_cover_tilt_position",
                json!({ "entity_id": entity_id, "tilt_position": tilt.round().clamp(0.0, 100.0) as u8 }),
            )
        }
        (DeviceKind::TdbuBlind, "open") => (
            "motion_blinds",
            "set_absolute_position",
            json!({ "entity_id": entity_id, "absolute_position": 100, "width": 0 }),
        ),
        (DeviceKind::TdbuBlind, "close") => (
            "motion_blinds",
            "set_absolute_position",
            json!({ "entity_id": entity_id, "absolute_position": 50, "width": 100 }),
        ),
        (DeviceKind::TdbuBlind, "privacy") => (
            "motion_blinds",
            "set_absolute_position",
            json!({ "entity_id": entity_id, "absolute_position": 25, "width": 50 }),
        ),
        (DeviceKind::TdbuBlind, "stop") => {
            ("cover", "stop_cover", json!({ "entity_id": entity_id }))
        }
        (DeviceKind::TdbuBlind, "set_tdbu") => {
            let top = params
                .get("top")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| bad_req("top is required"))?;
            let bottom = params
                .get("bottom")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| bad_req("bottom is required"))?;
            let top_u8 = top.round().clamp(0.0, 100.0) as u8;
            let bottom_u8 = bottom.round().clamp(0.0, 100.0) as u8;
            let (abs_pos, width) =
                tdbu::to_ha_command(top_u8, bottom_u8).map_err(|e| bad_req(&e.to_string()))?;
            (
                "motion_blinds",
                "set_absolute_position",
                json!({
                    "entity_id": entity_id,
                    "absolute_position": abs_pos,
                    "width": width
                }),
            )
        }
        (DeviceKind::Automation, "trigger") if domain == "automation" => (
            "automation",
            "trigger",
            json!({
                "entity_id": entity_id,
                "skip_condition": device.skip_condition,
            }),
        ),
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "action_not_allowed" })),
            )
                .into_response());
        }
    };

    state
        .ha
        .call_service(svc_domain, svc_name, svc_data)
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, entity_id = %entity_id, action = %action, "HA service call failed");
            (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response()
        })?;

    let log_details = if device.kind == DeviceKind::Automation && action == "trigger" {
        json!({ "skip_condition": device.skip_condition })
    } else {
        params.clone()
    };

    let _ = state.db.log_activity(
        &dash.id,
        &dash.name,
        Some(&device.id),
        &device.display_name,
        entity_id,
        action,
        &log_details,
        Some(client_ip),
    );

    Ok(())
}

fn bad_req(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

const NOT_FOUND_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Not Found</title>
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;font-family:system-ui,-apple-system,sans-serif;background:#0f172a;color:#e2e8f0;padding:24px;text-align:center}.card{max-width:380px;background:#1e293b;border:1px solid #334155;border-radius:20px;padding:32px}h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#94a3b8;font-size:14px;line-height:1.5}</style>
</head><body><div class="card"><h1>Dashboard Not Found</h1><p>No guest dashboard is configured for this address.</p></div></body></html>"#;

const FORBIDDEN_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Forbidden</title>
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;font-family:system-ui,-apple-system,sans-serif;background:#0f172a;color:#e2e8f0;padding:24px;text-align:center}.card{max-width:380px;background:#1e293b;border:1px solid #334155;border-radius:20px;padding:32px}h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#94a3b8;font-size:14px;line-height:1.5}</style>
</head><body><div class="card"><h1>Access Denied</h1><p>Direct access is disabled for this dashboard.</p></div></body></html>"#;

const PAUSED_HTML: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{{NAME}}</title>
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;font-family:system-ui,-apple-system,sans-serif;background:#0f172a;color:#e2e8f0;padding:24px;text-align:center}.card{max-width:380px;background:#1e293b;border:1px solid #334155;border-radius:20px;padding:32px}h1{margin:0 0 8px;font-size:20px}p{margin:0;color:#94a3b8;font-size:14px;line-height:1.5}</style>
</head><body><div class="card"><h1>{{NAME}} is Paused</h1><p>This guest dashboard is currently disabled by the host.</p></div></body></html>"#;
