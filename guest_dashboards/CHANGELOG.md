# Changelog

## 0.1.0

- Initial release.
- Rust (Axum + Tokio + SQLite) backend with isolated Ingress Admin server (`:8099`) and Host-header routed Guest server (`:8124`).
- React + TypeScript + Tailwind multi-page frontend (Admin UI + mobile-first Guest PWA).
- Built-in support for lamps (`light.*`), smart plugs (`switch.*` / `input_boolean.*`), standard blinds (`cover.*`), and interactive dual-rail Top-Down / Bottom-Up (TDBU) Motionblinds (`motion_blinds.set_absolute_position`).
- Optional PIN lock with HMAC-signed cookies, optional `X-Guest-Proxy-Secret` header validation, enable/disable toggle, QR code modal with NPM snippets, section grouping with quick actions, and activity log.
- Built-in Mock HA mode (`MOCK_MODE=true`) for local development and testing.
