use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub admin_port: u16,
    pub guest_port: u16,
    pub db_path: PathBuf,
    pub static_dir: PathBuf,
    pub ha_url: String,
    pub ha_token: Option<String>,
    pub mock_mode: bool,
    pub ingress_strict: bool,
    pub log_level: String,
    pub default_guest_scheme: String,
    pub trust_proxy_headers: bool,
}

#[derive(Debug, Default, Deserialize)]
struct HaOptions {
    log_level: Option<String>,
    ha_token: Option<String>,
    default_guest_scheme: Option<String>,
    trust_proxy_headers: Option<bool>,
}

impl AppConfig {
    pub fn load() -> Self {
        let options_path = Path::new("/data/options.json");
        let ha_opts: HaOptions = if options_path.exists() {
            std::fs::read_to_string(options_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        } else {
            HaOptions::default()
        };

        let supervisor_token = std::env::var("SUPERVISOR_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let mock_mode = std::env::var("MOCK_MODE")
            .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        let admin_port = std::env::var("ADMIN_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8099);

        let guest_port = std::env::var("GUEST_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8124);

        let db_path = std::env::var("DB_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if Path::new("/data").is_dir() {
                    PathBuf::from("/data/guest_dashboards.db")
                } else {
                    PathBuf::from("./data/guest_dashboards.db")
                }
            });

        let static_dir = std::env::var("STATIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if Path::new("/app/static").is_dir() {
                    PathBuf::from("/app/static")
                } else {
                    PathBuf::from("../frontend/dist")
                }
            });

        let ha_url = std::env::var("HA_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if supervisor_token.is_some() {
                    "http://supervisor/core".to_string()
                } else {
                    "http://homeassistant.local:8123".to_string()
                }
            })
            .trim_end_matches('/')
            .to_string();

        let opt_token = ha_opts.ha_token.filter(|s| !s.trim().is_empty());
        let env_token = std::env::var("HA_TOKEN")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let ha_token = opt_token.or(env_token).or_else(|| supervisor_token.clone());

        let ingress_strict = std::env::var("INGRESS_STRICT")
            .ok()
            .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or_else(|| supervisor_token.is_some() && !mock_mode);

        let log_level = std::env::var("LOG_LEVEL")
            .ok()
            .or(ha_opts.log_level)
            .unwrap_or_else(|| "info".to_string());

        let default_guest_scheme = std::env::var("DEFAULT_GUEST_SCHEME")
            .ok()
            .or(ha_opts.default_guest_scheme)
            .filter(|s| s == "http" || s == "https")
            .unwrap_or_else(|| "https".to_string());

        let trust_proxy_headers = std::env::var("TRUST_PROXY_HEADERS")
            .ok()
            .map(|v| matches!(v.to_lowercase().as_str(), "1" | "true" | "yes"))
            .or(ha_opts.trust_proxy_headers)
            .unwrap_or(true);

        Self {
            admin_port,
            guest_port,
            db_path,
            static_dir,
            ha_url,
            ha_token,
            mock_mode,
            ingress_strict,
            log_level,
            default_guest_scheme,
            trust_proxy_headers,
        }
    }
}
