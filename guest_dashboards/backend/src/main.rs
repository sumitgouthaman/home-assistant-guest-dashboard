use ha_guest_dashboards::{
    admin_api::{build_admin_router, AppState},
    config::{AppConfig, AuthMode},
    db::Database,
    guest_api::{build_guest_router, PIN_LOCKOUT_MAX_FAILURES, PIN_LOCKOUT_WINDOW_SECS},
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
    if std::env::args()
        .skip(1)
        .any(|a| a == "--version" || a == "-V")
    {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return;
    }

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
        match config.auth_mode {
            AuthMode::Supervisor => tracing::info!(
                url = %config.ha_url,
                "Connecting to Home Assistant through the Supervisor (app token, admin-equivalent access)"
            ),
            AuthMode::Token => tracing::info!(
                url = %config.ha_url,
                "Connecting to Home Assistant directly with the configured user token (ha_token)"
            ),
            _ => tracing::warn!(
                "No ha_token or SUPERVISOR_TOKEN configured; live HA connection will fail until provided"
            ),
        }
        let token = config.ha_token.clone().unwrap_or_default();
        LiveHaBackend::new(config.ha_url.clone(), token)
    };

    let trusted: Vec<String> = config.trusted_proxies.iter().map(|n| n.to_string()).collect();
    if trusted.is_empty() {
        tracing::info!("trusted_proxies is empty; X-Forwarded-For headers are ignored");
    } else {
        tracing::info!(trusted_proxies = ?trusted, "Trusting X-Forwarded-For only from these peers");
    }

    let state = AppState {
        config: Arc::clone(&config),
        db,
        ha,
        pin_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
        pin_failure_limiter: Arc::new(RateLimiter::new(
            PIN_LOCKOUT_MAX_FAILURES,
            Duration::from_secs(PIN_LOCKOUT_WINDOW_SECS),
        )),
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
        _ = shutdown_signal() => {
            tracing::info!("Shutdown signal received; stopping HA Guest Dashboards");
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}
