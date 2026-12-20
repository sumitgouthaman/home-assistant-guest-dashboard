# Guest Dashboards

Host-routed, mobile-first guest dashboards for Home Assistant focused on **lamps**, **smart plugs**, **Motionblinds (including Top-Down / Bottom-Up TDBU blinds)**, and **allowlisted automations**.

- Admin UI runs behind Home Assistant Ingress (administrators only).
- Guest dashboards are served on port `8124` and routed by HTTP `Host` header (e.g. `guest.home.sumitgt.com`). The port is not published on your LAN by default; the Nginx Proxy Manager app forwards to it by internal hostname.
- Zero-login by default, with optional PIN lock (with brute-force lockout), instant Enable/Disable toggle, and optional reverse-proxy secret header.
- Built with Rust (Axum + Tokio + SQLite) and React + TypeScript + Tailwind.

See the **Documentation** tab (`DOCS.md`) for Nginx Proxy Manager setup instructions and security options.
