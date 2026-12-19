use ha_guest_dashboards::{
    admin_api::{build_admin_router, AppState},
    config::AppConfig,
    db::Database,
    guest_api::build_guest_router,
    ha::{live::LiveHaBackend, mock::MockHaBackend, HaBackend},
    security::RateLimiter,
};
use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let config = Arc::new(AppConfig::load());

    let filter = EnvFilter::try_new(&config.log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let db = Arc::new(Database::open(&config.db_path).expect("failed to open SQLite database"));

    let ha: Arc<dyn HaBackend> = if config.mock_mode {
        tracing::info!("Starting in MOCK_MODE with simulated Home Assistant entities");
        db.seed_mock_dashboard_if_empty()
            .expect("failed to seed mock dashboard");
        Arc::new(MockHaBackend::new())
    } else {
        let token = config.ha_token.clone().unwrap_or_default();
        if token.is_empty() {
            tracing::warn!(
                "No HA_TOKEN or SUPERVISOR_TOKEN configured; live HA connection will fail until provided"
            );
        }
        LiveHaBackend::new(config.ha_url.clone(), token)
    };

    let state = AppState {
        config: Arc::clone(&config),
        db,
        ha,
        pin_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
        action_limiter: Arc::new(RateLimiter::new(60, Duration::from_secs(60))),
    };

    let admin_router = build_admin_router(state.clone());
    let guest_router = build_guest_router(state);

    let admin_addr = SocketAddr::from(([0, 0, 0, 0], config.admin_port));
    let guest_addr = SocketAddr::from(([0, 0, 0, 0], config.guest_port));

    let admin_listener = tokio::net::TcpListener::bind(admin_addr)
        .await
        .expect("failed to bind admin port");
    let guest_listener = tokio::net::TcpListener::bind(guest_addr)
        .await
        .expect("failed to bind guest port");

    tracing::info!(
        admin_port = config.admin_port,
        guest_port = config.guest_port,
        ingress_strict = config.ingress_strict,
        mode = if config.mock_mode { "mock" } else { "live" },
        static_dir = %config.static_dir.display(),
        "HA Guest Dashboards server started"
    );

    let admin_srv = axum::serve(
        admin_listener,
        admin_router.into_make_service_with_connect_info::<SocketAddr>(),
    );
    let guest_srv = axum::serve(
        guest_listener,
        guest_router.into_make_service_with_connect_info::<SocketAddr>(),
    );

    tokio::select! {
        r = admin_srv.into_future() => {
            if let Err(e) = r {
                tracing::error!(error = %e, "Admin server exited with error");
            }
        }
        r = guest_srv.into_future() => {
            if let Err(e) = r {
                tracing::error!(error = %e, "Guest server exited with error");
            }
        }
    }
}
