use hmac::{Hmac, Mac};
use ipnet::IpNet;
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

const PIN_HASH_ITERATIONS: u32 = 10_000;
pub const SESSION_COOKIE_NAME: &str = "gd_session";

/// Constant-time string comparison.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    ab.ct_eq(bb).into()
}

/// Generate a random 32-byte hex secret.
pub fn generate_secret_hex() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Hash a PIN with a random 16-byte salt using iterated HMAC-SHA256.
/// Format: `v1$<iterations>$<salt_hex>$<hash_hex>`
pub fn hash_pin(pin: &str) -> String {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let derived = derive_pin_key(pin.as_bytes(), &salt, PIN_HASH_ITERATIONS);
    format!(
        "v1${}${}${}",
        PIN_HASH_ITERATIONS,
        hex::encode(salt),
        hex::encode(derived)
    )
}

/// Verify a PIN against a stored hash in constant time.
pub fn verify_pin(pin: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != "v1" {
        return false;
    }
    let Ok(iterations) = parts[1].parse::<u32>() else {
        return false;
    };
    let Ok(salt) = hex::decode(parts[2]) else {
        return false;
    };
    let Ok(expected) = hex::decode(parts[3]) else {
        return false;
    };
    let derived = derive_pin_key(pin.as_bytes(), &salt, iterations);
    if derived.len() != expected.len() {
        return false;
    }
    derived.ct_eq(&expected).into()
}

fn derive_pin_key(pin: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(pin).expect("HMAC accepts any key length");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u: [u8; 32] = mac.finalize().into_bytes().into();
    let mut acc = u;
    for _ in 1..iterations {
        let mut m = HmacSha256::new_from_slice(pin).expect("HMAC accepts any key length");
        m.update(&u);
        u = m.finalize().into_bytes().into();
        for (a, b) in acc.iter_mut().zip(u.iter()) {
            *a ^= *b;
        }
    }
    acc
}

/// Create an HMAC-SHA256 signed session token bound to `(dashboard_id, pin_version, exp_unix)`.
pub fn sign_session_token(
    secret: &[u8],
    dashboard_id: &str,
    pin_version: i64,
    ttl_secs: i64,
) -> String {
    let exp = chrono::Utc::now().timestamp() + ttl_secs;
    let payload = format!("{dashboard_id}:{pin_version}:{exp}");
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC key");
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("{payload}:{sig}")
}

/// Verify a signed session token for the given dashboard and pin_version.
pub fn verify_session_token(
    secret: &[u8],
    token: &str,
    expected_dashboard_id: &str,
    expected_pin_version: i64,
) -> bool {
    let parts: Vec<&str> = token.split(':').collect();
    if parts.len() != 4 {
        return false;
    }
    let dashboard_id = parts[0];
    let Ok(pin_version) = parts[1].parse::<i64>() else {
        return false;
    };
    let Ok(exp) = parts[2].parse::<i64>() else {
        return false;
    };
    let provided_sig = parts[3];

    if dashboard_id != expected_dashboard_id || pin_version != expected_pin_version {
        return false;
    }
    if chrono::Utc::now().timestamp() > exp {
        return false;
    }

    let payload = format!("{dashboard_id}:{pin_version}:{exp}");
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC key");
    mac.update(payload.as_bytes());
    let expected_sig = hex::encode(mac.finalize().into_bytes());
    constant_time_eq(provided_sig, &expected_sig)
}

/// Extract a named cookie value from the Cookie header.
pub fn extract_cookie(cookie_header: Option<&str>, name: &str) -> Option<String> {
    let header = cookie_header?;
    for part in header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// Normalize an HTTP Host header by stripping any port suffix and lowercasing.
pub fn normalize_host(raw: &str) -> String {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.starts_with('[') {
        // IPv6 literal like [::1]:8124
        if let Some(end) = trimmed.find(']') {
            return trimmed[..=end].to_string();
        }
        return trimmed;
    }
    trimmed
        .split(':')
        .next()
        .unwrap_or("")
        .trim_end_matches('.')
        .to_string()
}

/// Check if an IP is permitted to access Home Assistant Ingress port (:8099).
pub fn is_ingress_ip_allowed(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.octets() == [172, 30, 32, 2],
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6
                    .to_ipv4_mapped()
                    .map(|v4| v4.is_loopback() || v4.octets() == [172, 30, 32, 2])
                    .unwrap_or(false)
        }
    }
}

/// Normalize IPv4-mapped IPv6 addresses (`::ffff:a.b.c.d`) to plain IPv4.
pub fn canonical_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    }
}

fn is_trusted(ip: IpAddr, trusted: &[IpNet]) -> bool {
    trusted.iter().any(|net| net.contains(&ip))
}

/// Resolve the real client IP for rate limiting and activity logs.
///
/// - If the connecting peer is not a trusted proxy, its address is used and any
///   forwarding headers are ignored (they are client-controlled).
/// - If the peer is trusted, `X-Forwarded-For` is walked right-to-left, skipping
///   trusted hops; the first untrusted, parseable address is the client. The
///   leftmost entries are never trusted because proxies append to whatever the
///   client sent.
/// - If nothing usable is found, the peer address is used.
pub fn resolve_client_ip(peer: IpAddr, xff: Option<&str>, trusted: &[IpNet]) -> IpAddr {
    let peer = canonical_ip(peer);
    if !is_trusted(peer, trusted) {
        return peer;
    }
    let Some(xff) = xff else {
        return peer;
    };
    for hop in xff.rsplit(',') {
        let hop = hop.trim();
        let Ok(ip) = hop.parse::<IpAddr>() else {
            // A malformed hop means the chain can't be trusted beyond this point.
            return peer;
        };
        let ip = canonical_ip(ip);
        if !is_trusted(ip, trusted) {
            return ip;
        }
    }
    peer
}

/// Simple sliding-window in-memory rate limiter keyed by string (e.g. IP or IP+bucket).
pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    buckets: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    fn prune(map: &mut HashMap<String, Vec<Instant>>, cutoff: Instant) {
        // Opportunistic cleanup to keep memory bounded.
        if map.len() > 2048 {
            map.retain(|_, v| {
                v.retain(|&t| t >= cutoff);
                !v.is_empty()
            });
        }
    }

    fn cutoff(&self, now: Instant) -> Instant {
        now.checked_sub(self.window).unwrap_or(now)
    }

    /// Record a hit and return whether it was within the limit.
    pub fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let cutoff = self.cutoff(now);
        let mut map = self.buckets.lock().unwrap();
        Self::prune(&mut map, cutoff);
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|&t| t >= cutoff);
        if entry.len() >= self.max_requests {
            false
        } else {
            entry.push(now);
            true
        }
    }

    /// Return true if the bucket is full, without recording a hit.
    pub fn is_limited(&self, key: &str) -> bool {
        let cutoff = self.cutoff(Instant::now());
        let mut map = self.buckets.lock().unwrap();
        match map.get_mut(key) {
            Some(entry) => {
                entry.retain(|&t| t >= cutoff);
                entry.len() >= self.max_requests
            }
            None => false,
        }
    }

    /// Record a hit unconditionally.
    pub fn record(&self, key: &str) {
        let now = Instant::now();
        let cutoff = self.cutoff(now);
        let mut map = self.buckets.lock().unwrap();
        Self::prune(&mut map, cutoff);
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|&t| t >= cutoff);
        entry.push(now);
    }
}

/// SHA-256 hex digest helper (unused by runtime, handy if needed for tests).
#[allow(dead_code)]
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pin_hash_and_verify() {
        let h = hash_pin("4242");
        assert!(verify_pin("4242", &h));
        assert!(!verify_pin("4243", &h));
        assert!(!verify_pin("", &h));
    }

    #[test]
    fn test_session_token_roundtrip_and_version_invalidation() {
        let secret = b"super-secret-signing-key-32-bytes";
        let tok = sign_session_token(secret, "dash-1", 1, 3600);
        assert!(verify_session_token(secret, &tok, "dash-1", 1));
        assert!(!verify_session_token(secret, &tok, "dash-2", 1));
        assert!(!verify_session_token(secret, &tok, "dash-1", 2));
        assert!(!verify_session_token(b"wrong-key", &tok, "dash-1", 1));

        let expired = sign_session_token(secret, "dash-1", 1, -10);
        assert!(!verify_session_token(secret, &expired, "dash-1", 1));
    }

    #[test]
    fn test_normalize_host() {
        assert_eq!(normalize_host("Guest.Home.SumitGT.com:8124"), "guest.home.sumitgt.com");
        assert_eq!(normalize_host("127.0.0.1:18124"), "127.0.0.1");
        assert_eq!(normalize_host("localhost."), "localhost");
        assert_eq!(normalize_host("[::1]:8124"), "[::1]");
    }

    #[test]
    fn test_ingress_ip_check() {
        assert!(is_ingress_ip_allowed("127.0.0.1".parse().unwrap()));
        assert!(is_ingress_ip_allowed("::1".parse().unwrap()));
        assert!(is_ingress_ip_allowed("172.30.32.2".parse().unwrap()));
        assert!(!is_ingress_ip_allowed("192.168.1.50".parse().unwrap()));
        assert!(!is_ingress_ip_allowed("172.30.32.1".parse().unwrap()));
    }

    #[test]
    fn test_rate_limiter() {
        let rl = RateLimiter::new(2, Duration::from_secs(60));
        assert!(rl.allow("ip1"));
        assert!(rl.allow("ip1"));
        assert!(!rl.allow("ip1"));
        assert!(rl.allow("ip2"));
    }

    #[test]
    fn test_rate_limiter_check_and_record() {
        let rl = RateLimiter::new(2, Duration::from_secs(60));
        assert!(!rl.is_limited("d"));
        assert!(!rl.is_limited("d")); // checking does not consume
        rl.record("d");
        assert!(!rl.is_limited("d"));
        rl.record("d");
        assert!(rl.is_limited("d"));
        assert!(!rl.is_limited("other"));
    }

    fn nets(list: &[&str]) -> Vec<IpNet> {
        list.iter().map(|s| s.parse().unwrap()).collect()
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn test_untrusted_peer_ignores_xff() {
        let trusted = nets(&["172.30.33.0/24"]);
        assert_eq!(
            resolve_client_ip(ip("192.168.1.50"), Some("1.2.3.4"), &trusted),
            ip("192.168.1.50")
        );
    }

    #[test]
    fn test_trusted_peer_uses_rightmost_untrusted_hop() {
        let trusted = nets(&["172.30.33.0/24"]);
        // Client forged "6.6.6.6"; the proxy appended the real address.
        assert_eq!(
            resolve_client_ip(ip("172.30.33.5"), Some("6.6.6.6, 192.168.1.77"), &trusted),
            ip("192.168.1.77")
        );
    }

    #[test]
    fn test_trusted_chain_is_skipped() {
        let trusted = nets(&["172.30.33.0/24", "10.0.0.0/8"]);
        assert_eq!(
            resolve_client_ip(ip("172.30.33.5"), Some("192.168.1.77, 10.1.2.3"), &trusted),
            ip("192.168.1.77")
        );
    }

    #[test]
    fn test_garbage_or_missing_xff_falls_back_to_peer() {
        let trusted = nets(&["172.30.33.0/24"]);
        let peer = ip("172.30.33.5");
        assert_eq!(resolve_client_ip(peer, None, &trusted), peer);
        assert_eq!(resolve_client_ip(peer, Some(""), &trusted), peer);
        assert_eq!(resolve_client_ip(peer, Some("1.2.3.4, not-an-ip"), &trusted), peer);
    }

    #[test]
    fn test_empty_trusted_list_never_trusts_headers() {
        assert_eq!(
            resolve_client_ip(ip("172.30.33.5"), Some("1.2.3.4"), &[]),
            ip("172.30.33.5")
        );
    }

    #[test]
    fn test_ipv4_mapped_peer_is_matched() {
        let trusted = nets(&["172.30.33.0/24"]);
        assert_eq!(
            resolve_client_ip(ip("::ffff:172.30.33.5"), Some("192.168.1.9"), &trusted),
            ip("192.168.1.9")
        );
        assert_eq!(
            resolve_client_ip(ip("::ffff:192.168.1.9"), Some("1.2.3.4"), &trusted),
            ip("192.168.1.9")
        );
    }
}
