use crate::config::AppConfig;
use crate::db::{Database, DbError};
use crate::ha::HaBackend;
use crate::models::{
    build_picker_entities, AdminStatus, SaveDashboardRequest, ToggleEnabledRequest,
};
use crate::security::is_ingress_ip_allowed;
use axum::{
    extract::{ConnectInfo, Path, Query, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, patch},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Arc<Database>,
    pub ha: Arc<dyn HaBackend>,
    pub pin_limiter: Arc<crate::security::RateLimiter>,
    /// Counts wrong PINs per dashboard, regardless of client IP (which can be spoofed
    /// through some reverse proxies). When full, PIN entry is locked for that dashboard.
    pub pin_failure_limiter: Arc<crate::security::RateLimiter>,
    pub action_limiter: Arc<crate::security::RateLimiter>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub dashboard_id: Option<String>,
    pub limit: Option<usize>,
}

pub fn build_admin_router(state: AppState) -> Router {
    let assets_dir = state.config.static_dir.join("assets");

    let api = Router::new()
        .route("/status", get(get_status))
        .route("/entities", get(get_entities))
        .route("/dashboards", get(list_dashboards).post(create_dashboard))
        .route(
            "/dashboards/{id}",
            get(get_dashboard)
                .put(update_dashboard)
                .delete(delete_dashboard),
        )
        .route("/dashboards/{id}/enabled", patch(toggle_enabled))
        .route("/activity", get(list_activity));

    let router = Router::new()
        .route("/", get(serve_admin_html))
        .route("/admin.html", get(serve_admin_html))
        .nest("/api/admin", api)
        .nest_service("/assets", ServeDir::new(assets_dir))
        .fallback(get(serve_admin_html))
        .with_state(state.clone());

    router.layer(middleware::from_fn_with_state(state, ingress_ip_guard))
}

async fn ingress_ip_guard(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if !state.config.ingress_strict {
        return next.run(req).await;
    }

    let allowed = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| is_ingress_ip_allowed(ci.0.ip()))
        .unwrap_or(false);

    if !allowed {
        tracing::warn!("Blocked non-Ingress request to admin port");
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Ingress access only" })),
        )
            .into_response();
    }

    next.run(req).await
}

async fn serve_admin_html(State(state): State<AppState>) -> Response {
    let path = state.config.static_dir.join("admin.html");
    match tokio::fs::read_to_string(&path).await {
        Ok(html) => Html(html).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Admin UI not built yet. Run npm run build in frontend/.",
        )
            .into_response(),
    }
}

async fn get_status(State(state): State<AppState>) -> Json<AdminStatus> {
    Json(AdminStatus {
        ha_connected: state.ha.is_connected(),
        mode: state.ha.mode().to_string(),
        default_guest_scheme: state.config.default_guest_scheme.clone(),
        guest_port: state.config.guest_port,
        version: env!("CARGO_PKG_VERSION").to_string(),
        auth_mode: state.config.auth_mode.as_str().to_string(),
        internal_hostname: state.config.internal_hostname.clone(),
    })
}

async fn get_entities(State(state): State<AppState>) -> Json<serde_json::Value> {
    let all = state.ha.get_all_states();
    let entities = build_picker_entities(&all);
    Json(json!({ "entities": entities }))
}

async fn list_dashboards(State(state): State<AppState>) -> Response {
    match state.db.list_dashboards() {
        Ok(list) => Json(json!({ "dashboards": list })).into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn get_dashboard(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.db.get_dashboard(&id) {
        Ok(dash) => Json(dash).into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn create_dashboard(
    State(state): State<AppState>,
    Json(req): Json<SaveDashboardRequest>,
) -> Response {
    match state.db.create_dashboard(req) {
        Ok(dash) => (StatusCode::CREATED, Json(dash)).into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn update_dashboard(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<SaveDashboardRequest>,
) -> Response {
    match state.db.update_dashboard(&id, req) {
        Ok(dash) => Json(dash).into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn toggle_enabled(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<ToggleEnabledRequest>,
) -> Response {
    match state.db.set_dashboard_enabled(&id, req.enabled) {
        Ok(dash) => Json(dash).into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn delete_dashboard(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.db.delete_dashboard(&id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => db_err_response(e),
    }
}

async fn list_activity(
    State(state): State<AppState>,
    Query(query): Query<ActivityQuery>,
) -> Response {
    let limit = query.limit.unwrap_or(100);
    match state.db.list_activity(query.dashboard_id.as_deref(), limit) {
        Ok(entries) => Json(json!({ "entries": entries })).into_response(),
        Err(e) => db_err_response(e),
    }
}

fn db_err_response(err: DbError) -> Response {
    match err {
        DbError::NotFound => (StatusCode::NOT_FOUND, Json(json!({ "error": "Not found" }))).into_response(),
        DbError::Validation(msg) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": msg })),
        )
            .into_response(),
        DbError::HostnameConflict(h) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("Hostname '{h}' is already assigned to another dashboard") })),
        )
            .into_response(),
        DbError::Sql(e) => {
            tracing::error!(error = %e, "SQLite error");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Database error" })),
            )
                .into_response()
        }
    }
}
