# Changelog

## 0.3.1

### Fixes

- Long automation names now wrap cleanly across multiple lines on guest automation cards and in the admin entity picker instead of truncating with an ellipsis.

## 0.3.0

### Features

- Allowlisted **Automations (`automation.*`)**: administrators can now assign specific Home Assistant automations to guest dashboard sections from a new **Automations** tab in the entity picker.
- Per-automation **Skip conditions** toggle in the dashboard editor (`skip_condition`, enabled by default to match Home Assistant's `automation.trigger` behavior). Enforced server-side so guests cannot override it or enable/disable automations.
- New momentary guest **Automation** card with tap-to-run feedback, live running state, custom icons, activity log tracking, and automatic SQLite schema migration for existing installations.

## 0.2.2

### Fixes

- Fixed Top-Down / Bottom-Up (TDBU) blind rail positioning so both rails remain visible and draggable inside the window frame at `0%` and `100%` (preventing the top rail from clipping off the top edge when closed or open) and sit flush against the pleated shade fabric.
- Prevented accidental `set_tdbu` commands on zero-movement taps or cancelled touch gestures.

### Changes

- On phones (`< 640px`) and touch screens, TDBU and standard roller blinds now display as compact, scroll-safe tiles with a live mini window preview and open a dedicated manipulation modal when tapped, avoiding vertical scroll-vs-drag conflicts.

## 0.2.1

### Fixes

- Fixed the Docker build so the published image contains the real `ha-guest-dashboards` server binary instead of the cached dummy `fn main() {}` binary used to precompile dependencies (which caused the app to exit immediately on start with empty logs).
- Added clean `SIGTERM`/`SIGINT` shutdown logging and container smoke verification in the Dockerfile and CI workflow.

## 0.2.0

### Security

- Spoofed `X-Forwarded-For` headers can no longer bypass the PIN rate limit. The client IP is only taken from forwarding headers when the connection comes from a trusted proxy (new `trusted_proxies` option).
- New per-dashboard PIN lockout: after 20 wrong PINs in 15 minutes, PIN entry is paused regardless of client IP. Changing the PIN clears it.
- Port `8124` is no longer published on the host by default. The Nginx Proxy Manager app forwards to the app's internal hostname, so LAN clients can't bypass the proxy.
- The QR print card now escapes the dashboard name and URL.

### Fixes

- `ha_token` now works. The app connects directly to Home Assistant Core (`http://homeassistant:8123`, configurable with the new `ha_url` option) instead of sending a user token through the Supervisor proxy, which rejected it.
- The Nginx Proxy Manager proxy-secret snippet now sets the header inside each `location` block, so it actually reaches the app.

### Changes

- `trust_proxy_headers` was replaced by `trusted_proxies` (default `172.30.33.0/24`).
- The Admin UI shows the internal hostname for NPM and which Home Assistant credential is in use.
- Rewritten installation docs.

### Upgrade notes

- If your proxy forwarded to `<HA-IP>:8124`, switch its Forward Hostname to the internal hostname shown in the QR panel, or set port `8124` again in the app's Network settings (see DOCS, Setup B).
- If you used a Proxy Secret, replace the old Advanced snippet with the one shown in the dashboard editor.

## 0.1.0

- Initial release.
- Rust (Axum + Tokio + SQLite) backend with isolated Ingress Admin server (`:8099`) and Host-header routed Guest server (`:8124`).
- React + TypeScript + Tailwind multi-page frontend (Admin UI + mobile-first Guest PWA).
- Built-in support for lamps (`light.*`), smart plugs (`switch.*` / `input_boolean.*`), standard blinds (`cover.*`), and interactive dual-rail Top-Down / Bottom-Up (TDBU) Motionblinds (`motion_blinds.set_absolute_position`).
- Optional PIN lock with HMAC-signed cookies, optional `X-Guest-Proxy-Secret` header validation, enable/disable toggle, QR code modal with NPM snippets, section grouping with quick actions, and activity log.
- Built-in Mock HA mode (`MOCK_MODE=true`) for local development and testing.
