# Home Assistant Guest Dashboards

A lightweight, secure Home Assistant App (Add-on) that lets admins deploy **Host-header routed guest dashboards** with a clean, mobile-first PWA built for **lamps**, **smart plugs**, **Motionblinds (including interactive Top-Down / Bottom-Up TDBU blinds)**, and **allowlisted automations**.

Built with a **Rust (Axum + Tokio + SQLite)** backend and a **React + TypeScript + Tailwind (Vite)** frontend.

## Key Features

- **Strict Container Isolation:** Keeps `host_network: false`. The Admin UI runs only behind Home Assistant Ingress (`:8099`). Guest dashboards are served on port `8124`, which is **not published on your LAN by default**. The Nginx Proxy Manager app reaches it over the internal Home Assistant network by hostname.
- **Host-Header Routing:** Assign one or more subdomains (e.g. `guest.home.sumitgt.com`) per dashboard via Nginx Proxy Manager. Unmatched `Host` headers return `404 Not Found`.
- **Minimal Security Surface:** Guests can only view and control the exact entities assigned to their dashboard through allowlisted actions — no HA account required, no access to Home Assistant's API, history, search, or device configuration.
- **Interactive TDBU Motionblinds Control:** Drag the top rail, bottom rail, or slide the entire fabric band while keeping covered height constant. Uses collision-safe `motion_blinds.set_absolute_position` math on the `Combined` entity.
- **Defense-in-Depth Options:** Per-dashboard Enable/Disable toggle, optional PIN gate (HMAC-signed session cookie invalidated on PIN change, plus a per-dashboard lockout after 20 wrong PINs in 15 minutes), trusted-proxy handling of `X-Forwarded-For`, an optional `X-Guest-Proxy-Secret` header check for proxies on other machines, and an optional token for a dedicated HA user (blocks admin-only operations in Core).
- **Admin Polish:** Room/section grouping with quick group actions, scannable QR code generator with printable/downloadable output, NPM configuration snippets, and an activity log of recent guest actions.

## Installation (Home Assistant OS)

1. In Home Assistant, go to **Settings → Apps → App Store → ⋮ → Repositories**.
2. Add:
   ```text
   https://github.com/sumitgouthaman/home-assistant-guest-dashboard
   ```
3. Install **Guest Dashboards**, start it, and open **Guest Dashboards** in the sidebar.
   - Multi-arch (`amd64`/`arm64`) container images are automatically built and published to GHCR on commits to `main`.
4. Set up Nginx Proxy Manager by following [guest_dashboards/DOCS.md](guest_dashboards/DOCS.md#setup-a-nginx-proxy-manager-as-a-home-assistant-app-recommended). In short: leave the app's `8124` port empty, and point an NPM proxy host at the app's internal hostname (shown in the Admin UI's QR panel) on port `8124`. If your proxy runs on another machine, see Setup B in the same document.

## Local Development (Mock Mode)

Run the backend with a built-in simulated Home Assistant instance (pre-seeded lamps, smart plugs, standard blinds, and TDBU Motionblinds):

```bash
# Build frontend
cd guest_dashboards/frontend
npm ci && npm run build

# Run backend in mock mode
cd ../backend
MOCK_MODE=true \
STATIC_DIR=../frontend/dist \
DB_PATH=../../data/guest_dashboards.db \
ADMIN_PORT=18099 \
GUEST_PORT=18124 \
cargo run
```

- Admin UI: `http://127.0.0.1:18099/`
- Guest UI (demo dashboard): `http://127.0.0.1:18124/` (seeded with `guest.home.sumitgt.com`, `localhost`, and `127.0.0.1` in mock mode)
- Optional environment variables: `TRUSTED_PROXIES` (comma-separated IPs/CIDRs allowed to set `X-Forwarded-For`; default `172.30.33.0/24`, empty means never trust) and `INTERNAL_HOSTNAME` (hostname shown in the QR panel's NPM instructions).

## License

MIT
