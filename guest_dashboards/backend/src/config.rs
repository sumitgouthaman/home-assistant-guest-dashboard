use ipnet::IpNet;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Default trusted proxy range: the Home Assistant app (add-on) network.
/// Apps such as Nginx Proxy Manager receive addresses from this range.
pub const DEFAULT_TRUSTED_PROXIES: &[&str] = &["172.30.33.0/24"];

/// URL of the Supervisor's Core API proxy. Only accepts the app's own Supervisor token.
pub const SUPERVISOR_CORE_URL: &str = "http://supervisor/core";

/// Direct URL to Home Assistant Core from inside an app container.
pub const DIRECT_CORE_URL: &str = "http://homeassistant:8123";

/// How the app authenticates to Home Assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    /// Supervisor token via the Supervisor Core proxy (admin-equivalent).
    Supervisor,
    /// A user's Long-Lived Access Token, sent directly to Core.
    Token,
    /// Simulated Home Assistant (development).
    Mock,
    /// No usable credentials.
    None,
}

impl AuthMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuthMode::Supervisor => "supervisor",
            AuthMode::Token => "token",
            AuthMode::Mock => "mock",
            AuthMode::None => "none",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub admin_port: u16,
    pub guest_port: u16,
    pub db_path: PathBuf,
    pub static_dir: PathBuf,
    pub ha_url: String,
    pub ha_token: Option<String>,
    pub auth_mode: AuthMode,
    pub mock_mode: bool,
    pub ingress_strict: bool,
    pub log_level: String,
    pub default_guest_scheme: String,
    /// Peers allowed to supply `X-Forwarded-For`. Empty = never trust proxy headers.
    pub trusted_proxies: Vec<IpNet>,
    /// Hostname of this app on the internal Home Assistant network (from `HOSTNAME`).
    pub internal_hostname: Option<String>,
}

/// Options written by the Supervisor to `/data/options.json`.
#[derive(Debug, Default, Deserialize)]
pub struct HaOptions {
    pub log_level: Option<String>,
    pub ha_token: Option<String>,
    pub ha_url: Option<String>,
    pub default_guest_scheme: Option<String>,
    pub trusted_proxies: Option<Vec<String>>,
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

fn truthy(v: &str) -> bool {
    matches!(v.to_lowercase().as_str(), "1" | "true" | "yes")
}

/// Parse a list of IPs / CIDRs. Bare IPs become single-host networks.
/// Invalid entries are logged and skipped.
pub fn parse_trusted_proxies<I, S>(entries: I) -> Vec<IpNet>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = Vec::new();
    for raw in entries {
        let s = raw.as_ref().trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(net) = s.parse::<IpNet>() {
            out.push(net.trunc());
        } else if let Ok(ip) = s.parse::<std::net::IpAddr>() {
            out.push(IpNet::from(ip));
        } else {
            tracing::warn!(entry = %s, "Ignoring invalid trusted_proxies entry");
        }
    }
    out
}

/// Result of resolving the Home Assistant connection settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HaConnection {
    pub url: String,
    pub token: Option<String>,
    pub auth_mode: AuthMode,
}

/// Decide which Home Assistant URL and token to use.
///
/// The Supervisor Core proxy (`http://supervisor/core`) only accepts the app's own
/// Supervisor token, so a user token is always sent directly to Core instead.
pub fn resolve_ha_connection(
    opts: &HaOptions,
    env: &HashMap<String, String>,
    mock_mode: bool,
) -> HaConnection {
    let get_env = |k: &str| non_empty(env.get(k).cloned());
    let supervisor_token = get_env("SUPERVISOR_TOKEN");
    let opt_token = non_empty(opts.ha_token.clone());
    let opt_url = non_empty(opts.ha_url.clone());
    let env_url = get_env("HA_URL");
    let env_token = get_env("HA_TOKEN");

    let clean = |u: String| u.trim_end_matches('/').to_string();

    if mock_mode {
        return HaConnection {
            url: clean(env_url.unwrap_or_else(|| "http://localhost:8123".into())),
            token: None,
            auth_mode: AuthMode::Mock,
        };
    }

    // 1. Explicit URL from the environment (development / testing).
    // 2. Explicit `ha_url` option.
    if let Some(url) = env_url.or(opt_url) {
        let url = clean(url);
        let is_supervisor_proxy = url.contains("supervisor/core");
        let user_token = env_token.or(opt_token);
        if is_supervisor_proxy {
            if user_token.is_some() {
                tracing::error!(
                    "A user token cannot be used with the Supervisor proxy URL; using the Supervisor token instead"
                );
            }
            return HaConnection {
                auth_mode: if supervisor_token.is_some() { AuthMode::Supervisor } else { AuthMode::None },
                token: supervisor_token,
                url,
            };
        }
        let token = user_token.or(supervisor_token.clone());
        let auth_mode = match &token {
            Some(t) if Some(t) == supervisor_token.as_ref() => AuthMode::Supervisor,
            Some(_) => AuthMode::Token,
            None => AuthMode::None,
        };
        return HaConnection { url, token, auth_mode };
    }

    // 3. A dedicated user token: talk to Core directly.
    if let Some(token) = opt_token.or(env_token) {
        let url = if supervisor_token.is_some() {
            DIRECT_CORE_URL.to_string()
        } else {
            "http://homeassistant.local:8123".to_string()
        };
        return HaConnection { url, token: Some(token), auth_mode: AuthMode::Token };
    }

    // 4. Default inside Home Assistant: the Supervisor proxy with the app's token.
    if let Some(token) = supervisor_token {
        return HaConnection {
            url: SUPERVISOR_CORE_URL.to_string(),
            token: Some(token),
            auth_mode: AuthMode::Supervisor,
        };
    }

    HaConnection {
        url: "http://homeassistant.local:8123".to_string(),
        token: None,
        auth_mode: AuthMode::None,
    }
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
        let env: HashMap<String, String> = std::env::vars().collect();
        Self::from_sources(ha_opts, &env)
    }

    /// Build the configuration from Supervisor options and environment variables.
    pub fn from_sources(ha_opts: HaOptions, env: &HashMap<String, String>) -> Self {
        let get_env = |k: &str| non_empty(env.get(k).cloned());

        let supervisor_present = get_env("SUPERVISOR_TOKEN").is_some();
        let mock_mode = get_env("MOCK_MODE").map(|v| truthy(&v)).unwrap_or(false);

        let admin_port = get_env("ADMIN_PORT").and_then(|v| v.parse().ok()).unwrap_or(8099);
        let guest_port = get_env("GUEST_PORT").and_then(|v| v.parse().ok()).unwrap_or(8124);

        let db_path = get_env("DB_PATH").map(PathBuf::from).unwrap_or_else(|| {
            if Path::new("/data").is_dir() {
                PathBuf::from("/data/guest_dashboards.db")
            } else {
                PathBuf::from("./data/guest_dashboards.db")
            }
        });

        let static_dir = get_env("STATIC_DIR").map(PathBuf::from).unwrap_or_else(|| {
            if Path::new("/app/static").is_dir() {
                PathBuf::from("/app/static")
            } else {
                PathBuf::from("../frontend/dist")
            }
        });

        let conn = resolve_ha_connection(&ha_opts, env, mock_mode);

        let ingress_strict = get_env("INGRESS_STRICT")
            .map(|v| truthy(&v))
            .unwrap_or(supervisor_present && !mock_mode);

        let log_level = get_env("LOG_LEVEL")
            .or(ha_opts.log_level)
            .unwrap_or_else(|| "info".to_string());

        let default_guest_scheme = get_env("DEFAULT_GUEST_SCHEME")
            .or(ha_opts.default_guest_scheme)
            .filter(|s| s == "http" || s == "https")
            .unwrap_or_else(|| "https".to_string());

        let trusted_proxies = match env.get("TRUSTED_PROXIES") {
            Some(v) => parse_trusted_proxies(v.split(',')),
            None => match ha_opts.trusted_proxies {
                Some(list) => parse_trusted_proxies(list),
                None => parse_trusted_proxies(DEFAULT_TRUSTED_PROXIES.iter()),
            },
        };

        // The Supervisor sets the container hostname to the app's internal DNS name.
        let internal_hostname = if supervisor_present && !mock_mode {
            get_env("HOSTNAME")
        } else {
            get_env("INTERNAL_HOSTNAME")
        };

        Self {
            admin_port,
            guest_port,
            db_path,
            static_dir,
            ha_url: conn.url,
            ha_token: conn.token,
            auth_mode: conn.auth_mode,
            mock_mode,
            ingress_strict,
            log_level,
            default_guest_scheme,
            trusted_proxies,
            internal_hostname,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn default_inside_ha_uses_supervisor_proxy() {
        let c = resolve_ha_connection(&HaOptions::default(), &env(&[("SUPERVISOR_TOKEN", "sup")]), false);
        assert_eq!(c.url, SUPERVISOR_CORE_URL);
        assert_eq!(c.token.as_deref(), Some("sup"));
        assert_eq!(c.auth_mode, AuthMode::Supervisor);
    }

    #[test]
    fn user_token_goes_directly_to_core() {
        let opts = HaOptions { ha_token: Some("llat".into()), ..Default::default() };
        let c = resolve_ha_connection(&opts, &env(&[("SUPERVISOR_TOKEN", "sup")]), false);
        assert_eq!(c.url, DIRECT_CORE_URL);
        assert_eq!(c.token.as_deref(), Some("llat"));
        assert_eq!(c.auth_mode, AuthMode::Token);
    }

    #[test]
    fn ha_url_option_is_honoured() {
        let opts = HaOptions {
            ha_token: Some("llat".into()),
            ha_url: Some("https://homeassistant:8443/".into()),
            ..Default::default()
        };
        let c = resolve_ha_connection(&opts, &env(&[("SUPERVISOR_TOKEN", "sup")]), false);
        assert_eq!(c.url, "https://homeassistant:8443");
        assert_eq!(c.token.as_deref(), Some("llat"));
        assert_eq!(c.auth_mode, AuthMode::Token);
    }

    #[test]
    fn user_token_never_sent_to_supervisor_proxy() {
        let opts = HaOptions {
            ha_token: Some("llat".into()),
            ha_url: Some("http://supervisor/core".into()),
            ..Default::default()
        };
        let c = resolve_ha_connection(&opts, &env(&[("SUPERVISOR_TOKEN", "sup")]), false);
        assert_eq!(c.token.as_deref(), Some("sup"));
        assert_eq!(c.auth_mode, AuthMode::Supervisor);
    }

    #[test]
    fn blank_token_option_falls_back_to_supervisor() {
        let opts = HaOptions { ha_token: Some("   ".into()), ..Default::default() };
        let c = resolve_ha_connection(&opts, &env(&[("SUPERVISOR_TOKEN", "sup")]), false);
        assert_eq!(c.url, SUPERVISOR_CORE_URL);
        assert_eq!(c.auth_mode, AuthMode::Supervisor);
    }

    #[test]
    fn mock_mode_has_no_token() {
        let c = resolve_ha_connection(&HaOptions::default(), &env(&[]), true);
        assert_eq!(c.auth_mode, AuthMode::Mock);
        assert!(c.token.is_none());
    }

    #[test]
    fn trusted_proxies_parsing() {
        let nets = parse_trusted_proxies(["192.168.1.20", " 172.30.33.0/24 ", "not-an-ip", "", "fd00::/8"]);
        assert_eq!(nets.len(), 3);
        assert_eq!(nets[0].to_string(), "192.168.1.20/32");
        assert_eq!(nets[1].to_string(), "172.30.33.0/24");
        assert_eq!(nets[2].to_string(), "fd00::/8");
    }

    #[test]
    fn trusted_proxies_defaults_and_env_override() {
        let cfg = AppConfig::from_sources(HaOptions::default(), &env(&[]));
        assert_eq!(cfg.trusted_proxies.len(), 1);
        assert_eq!(cfg.trusted_proxies[0].to_string(), "172.30.33.0/24");

        let cfg = AppConfig::from_sources(HaOptions::default(), &env(&[("TRUSTED_PROXIES", "")]));
        assert!(cfg.trusted_proxies.is_empty());

        let opts = HaOptions { trusted_proxies: Some(vec!["10.0.0.5".into()]), ..Default::default() };
        let cfg = AppConfig::from_sources(opts, &env(&[]));
        assert_eq!(cfg.trusted_proxies[0].to_string(), "10.0.0.5/32");
    }

    #[test]
    fn internal_hostname_from_supervisor_container() {
        let cfg = AppConfig::from_sources(
            HaOptions::default(),
            &env(&[("SUPERVISOR_TOKEN", "sup"), ("HOSTNAME", "a1b2c3d4-guest-dashboards")]),
        );
        assert_eq!(cfg.internal_hostname.as_deref(), Some("a1b2c3d4-guest-dashboards"));

        // Outside HA, the random Docker/host HOSTNAME must not be shown as an NPM target.
        let cfg = AppConfig::from_sources(HaOptions::default(), &env(&[("HOSTNAME", "devbox")]));
        assert!(cfg.internal_hostname.is_none());
    }
}
