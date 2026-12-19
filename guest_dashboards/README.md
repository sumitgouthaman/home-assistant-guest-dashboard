# Guest Dashboards

Host-routed, mobile-first guest dashboards for Home Assistant focused on **lamps**, **smart plugs**, and **Motionblinds (including Top-Down / Bottom-Up TDBU blinds)**.

- Admin UI runs behind Home Assistant Ingress (administrators only).
- Guest dashboards are served on port `8124` and routed by HTTP `Host` header (e.g. `guest.home.sumitgt.com`).
- Zero-login by default, with optional PIN lock, instant Enable/Disable toggle, and optional reverse-proxy secret header.
- Built with Rust (Axum + Tokio + SQLite) and React + TypeScript + Tailwind.

See the **Documentation** tab (`DOCS.md`) for Nginx Proxy Manager setup instructions and security options.
