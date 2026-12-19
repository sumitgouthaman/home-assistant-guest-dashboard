# Home Assistant Guest Dashboards

A lightweight, secure Home Assistant App (Add-on) that lets admins deploy **Host-header routed guest dashboards** with a clean, mobile-first PWA built for **lamps**, **smart plugs**, and **Motionblinds (including interactive Top-Down / Bottom-Up TDBU blinds)**.

Built with a **Rust (Axum + Tokio + SQLite)** backend and a **React + TypeScript + Tailwind (Vite)** frontend.

## Key Features

- **Strict Container Isolation:** Keeps `host_network: false`. Admin UI runs exclusively behind Home Assistant Ingress (`:8099`), while guest dashboards are served from a single isolated port (`:8124`).
- **Host-Header Routing:** Assign one or more subdomains (e.g. `guest.home.sumitgt.com`) per dashboard via Nginx Proxy Manager. Unmatched `Host` headers return `404 Not Found`.
- **Minimal Security Surface:** Guests can only view and control the exact entities assigned to their dashboard through allowlisted actions — no HA account required, no access to Home Assistant's API, history, search, or device configuration.
- **Interactive TDBU Motionblinds Control:** Drag the top rail, bottom rail, or slide the entire fabric band while keeping covered height constant. Uses collision-safe `motion_blinds.set_absolute_position` math on the `Combined` entity.
- **Defense-in-Depth Options:** Per-dashboard Enable/Disable toggle, optional PIN gate (HMAC-signed session cookie invalidated on PIN change), optional `X-Guest-Proxy-Secret` header check for Nginx Proxy Manager, and optional override token for a dedicated non-admin HA user.
- **Admin Polish:** Room/section grouping with quick group actions, scannable QR code generator with printable/downloadable output, NPM configuration snippets, and an activity log of recent guest actions.

## Installation (Home Assistant OS)

1. In Home Assistant, go to **Settings → Apps → App Store → ⋮ → Repositories**.
2. Add:
   ```text
   https://github.com/sumitgouthaman/home-assistant-guest-dashboard
   ```
3. Install **Guest Dashboards**, start it, and open **Guest Dashboards** in the sidebar.
   - Out of the box, Home Assistant OS builds the add-on container locally on your HA device when you click **Install**.
   - **Optional prebuilt multi-arch (`amd64`/`arm64`) GHCR images:** copy [`docs/github-actions-build.yml`](docs/github-actions-build.yml) to `.github/workflows/build.yml` in the GitHub UI (to enable automated tests, smoke test, and GHCR pushes) and uncomment `image:` in `guest_dashboards/config.yaml`.
4. See [guest_dashboards/DOCS.md](guest_dashboards/DOCS.md) for Nginx Proxy Manager setup and options.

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

## License

MIT
