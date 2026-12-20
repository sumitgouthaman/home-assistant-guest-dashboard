# Guest Dashboards Documentation

## Overview

Guest Dashboards exposes clean, isolated, mobile-friendly control pages for specific devices in your Home Assistant instance:

- **Lamps (`light.*`)** — power toggle, brightness slider, color temperature (warm → cool), and RGB color swatches when supported.
- **Smart Plugs (`switch.*`, `input_boolean.*`)** — tactile toggle with custom icon options (plug, fan, coffee, lamp, TV, power).
- **Motionblinds (`cover.*`)** — standard single-rail blinds (vertical drag + Open/Stop/Close + tilt when supported) and **Top-Down / Bottom-Up (TDBU)** dual-rail blinds using the `Combined` entity and `motion_blinds.set_absolute_position`.
- **Automations (`automation.*`)** — one-tap `automation.trigger` button with an admin-only **Skip conditions** setting (enabled by default to match Home Assistant). Guests cannot enable/disable automations or override `skip_condition`.

The app runs two servers:

| Server | Port | Reachable from |
| --- | --- | --- |
| Admin UI | `8099` | Home Assistant Ingress only (administrators). Never published. |
| Guest dashboards | `8124` | The internal Home Assistant network. **Not published on your LAN by default.** |

Guests reach their dashboard through a reverse proxy (normally the Nginx Proxy Manager app), which forwards to the app by its internal hostname. Requests are routed by the HTTP `Host` header, and unknown hostnames get `404 Not Found`.

---

## Configuration Options

| Option | Default | Description |
| --- | --- | --- |
| `log_level` | `info` | Log verbosity (`trace`, `debug`, `info`, `warn`, `error`). |
| `ha_token` | *(empty)* | Optional Long-Lived Access Token for a dedicated Home Assistant user. When set, the app connects **directly to Home Assistant Core** as that user instead of going through the Supervisor. See [Dedicated user token](#dedicated-user-token-optional). |
| `ha_url` | *(empty)* | Only used with `ha_token`. Defaults to `http://homeassistant:8123`. Change it if Core uses TLS or a different port (for example `https://homeassistant:8123`). |
| `default_guest_scheme` | `https` | URL scheme used by the Admin UI when building links and QR codes. |
| `trusted_proxies` | `172.30.33.0/24` | IPs or CIDR ranges allowed to report the real client IP via `X-Forwarded-For`. The default covers apps on the internal Home Assistant network, such as Nginx Proxy Manager. Add your proxy's IP if it runs on another machine. Remove every entry to never trust forwarding headers. |

The client IP is used for the per-IP PIN rate limit and the activity log.

---

## Setup A: Nginx Proxy Manager as a Home Assistant app (recommended)

This is the secure default. Port `8124` stays unpublished, so nobody on your LAN can reach the app directly, bypassing the proxy.

1. Install and start **Guest Dashboards**. In the app's **Network** settings, leave the `8124/tcp` port **empty**.
2. Open **Guest Dashboards** in the sidebar, create a dashboard, and add the hostname guests will use (for example `guest.home.example.com`).
3. Click the dashboard's **QR** button. The Nginx Proxy Manager panel shows the app's **Forward Hostname**, for example `a1b2c3d4-guest-dashboards`.
   - You can also work it out yourself: take the app slug from the URL of the app's page in **Settings → Apps** (for example `a1b2c3d4_guest_dashboards`) and replace `_` with `-`.
4. In **Nginx Proxy Manager**, create a **Proxy Host**:
   - **Domain Names:** the hostname from step 2
   - **Scheme:** `http`
   - **Forward Hostname / IP:** the internal hostname from step 3
   - **Forward Port:** `8124`
   - **Websockets Support:** optional (live updates use Server-Sent Events)
   - **SSL:** add your certificate and enable Force SSL if you like
5. In the proxy host's **Advanced** tab, paste this block so live updates aren't buffered:

```nginx
location /api/guest/stream {
    include conf.d/include/proxy.conf;
    proxy_http_version 1.1;
    proxy_set_header Connection "";
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 3600s;
}
```

6. Point the hostname's DNS at your Home Assistant machine (where Nginx Proxy Manager listens) and open the URL on a phone.

No Proxy Secret is needed in this setup, because only apps on the internal network can reach port `8124`. Keep `trusted_proxies` at its default.

---

## Setup B: Reverse proxy on another machine

Only use this if your proxy can't run as a Home Assistant app.

1. In the app's **Network** settings, set a host port for `8124/tcp` (for example `8124`) and restart the app.
2. Add the proxy machine's IP to `trusted_proxies` (for example `192.168.1.20`). You can remove the default `172.30.33.0/24` entry if no proxy runs as an app.
3. Point the proxy at `http://<HA-IP>:8124`.
4. Set a **Proxy Secret** on every dashboard in the Admin UI. Without it, anyone on your LAN can bypass the proxy by talking to port `8124` directly. For Nginx Proxy Manager, the dashboard editor shows a ready-to-paste **Advanced** block like this:

```nginx
location / {
    proxy_set_header X-Guest-Proxy-Secret "YOUR_SECRET";
    include conf.d/include/proxy.conf;
}

location /api/guest/stream {
    proxy_set_header X-Guest-Proxy-Secret "YOUR_SECRET";
    include conf.d/include/proxy.conf;
    proxy_http_version 1.1;
    proxy_set_header Connection "";
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 3600s;
}
```

   The secret has to be set inside each `location` block. A `proxy_set_header` at the top level of the Advanced tab is ignored, because Nginx Proxy Manager's own location sets its own headers.
5. If you can, firewall port `8124` so that only the proxy machine can reach it.

---

## Security Notes

- **PIN lockout:** each dashboard accepts at most **20 wrong PINs in 15 minutes**, no matter which IP they come from. After that, PIN entry is locked (even for the correct PIN) until the window clears. Changing the PIN clears the lockout immediately. There is also a per-IP limit of 5 attempts per minute.
- **Use 6+ digit PINs.** With the lockout, guessing a 6-digit PIN would take months; a 4-digit PIN could fall in about 2 days.
- **Guests can only use what you assign.** The guest API only accepts allowlisted actions on the entities in that dashboard. It can't read history, other entities, or Home Assistant's API. Only assign devices you're happy for any guest to control.
- **Keep it on your LAN.** The app is designed for local guest access. Don't forward ports from your router to it.
- The Admin UI is only reachable through Home Assistant Ingress and requires an administrator.

---

## Dedicated user token (optional)

By default, the app talks to Home Assistant through the Supervisor using its own Supervisor token, which has admin-level access to Core.

If you set `ha_token`, the app instead connects **directly to Home Assistant Core** (`http://homeassistant:8123`, or `ha_url`) as the user who owns the token. The admin header shows **"· user token"** when this is active.

1. In Home Assistant, go to **Settings → People → Users → Add user**.
2. Create a user (for example `guest_dashboards_svc`) with **Administrator turned off**.
3. Log in as that user in a private window, open **Profile → Security → Long-Lived Access Tokens**, and create a token.
4. Paste it into the app's `ha_token` option and restart the app.

> **What this does and doesn't protect.** A non-admin user is blocked from admin-only operations (configuration, user management, and similar). It can still read all entity states and call most services on any entity, so it's a modest extra layer, not a sandbox. What actually keeps guests limited is this app's per-dashboard allowlist.

---

## Top-Down / Bottom-Up (TDBU) Motionblinds

The official Home Assistant `motion_blinds` integration creates three `cover` entities per TDBU blind:

- **`*_combined`** ← **Always select this entity**
- `*_top` (individual rail — de-emphasized in the picker)
- `*_bottom` (individual rail — de-emphasized in the picker)

This app translates the interactive window handles (`top%`, `bottom%`, where `0` = bottom sill and `100` = top header) into collision-safe `motion_blinds.set_absolute_position` calls with `absolute_position` and `width`.

---

## Troubleshooting

- **`502 Bad Gateway` from Nginx Proxy Manager:** NPM can't reach the app. Check that the Forward Hostname matches the one shown in the QR panel, the port is `8124`, the scheme is `http`, and Guest Dashboards is running. For Setup B, check that a host port is set in the app's Network settings.
- **`404 Not Found` on your subdomain:** make sure the exact hostname (without `http://` or a port) is listed on a dashboard in the Admin UI.
- **"Too many incorrect attempts. PIN entry is paused…" on the PIN screen:** the dashboard's PIN lockout was triggered. Wait 15 minutes, or change the PIN in the Admin UI to clear it right away.
- **Updates don't appear live:** check that the `/api/guest/stream` block with `proxy_buffering off;` is in the proxy host's Advanced tab.
- **`403 Forbidden` on every guest request:** a Proxy Secret is set on the dashboard, but the proxy isn't sending it. Use the snippet from the dashboard editor, or clear the secret if you use Setup A.
- **`Dashboard Paused` screen:** turn the dashboard's toggle back on in the Admin UI.
- **"authentication failed" in the logs with `ha_token` set:** the token is invalid or revoked, or `ha_url` is wrong.

---

## Upgrading from 0.1.0

- Port `8124` is **no longer published** by default. If your proxy forwarded to `<HA-IP>:8124`, either switch the Forward Hostname to the internal hostname (Setup A), or set the port again in the app's Network settings (Setup B).
- `trust_proxy_headers` was replaced by `trusted_proxies`.
- The old top-level `proxy_set_header X-Guest-Proxy-Secret` snippet didn't work. If you use a Proxy Secret, replace it with the Setup B block.
