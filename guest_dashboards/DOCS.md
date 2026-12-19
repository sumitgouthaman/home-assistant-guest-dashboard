# Guest Dashboards Documentation

## Overview

Guest Dashboards exposes clean, isolated, mobile-friendly control pages for specific devices in your Home Assistant instance:

- **Lamps (`light.*`)** — power toggle, brightness slider, color temperature (warm → cool), and RGB color swatches when supported.
- **Smart Plugs (`switch.*`, `input_boolean.*`)** — tactile toggle with custom icon options (plug, fan, coffee, lamp, TV, power).
- **Motionblinds (`cover.*`)** — standard single-rail blinds (vertical drag + Open/Stop/Close + tilt when supported) and **Top-Down / Bottom-Up (TDBU)** dual-rail blinds using the `Combined` entity and `motion_blinds.set_absolute_position`.

---

## Configuration Options

| Option | Default | Description |
| --- | --- | --- |
| `log_level` | `info` | Log verbosity (`trace`, `debug`, `info`, `warn`, `error`). |
| `ha_token` | `""` | Optional Long-Lived Access Token for a dedicated **non-admin** HA user. When empty, the add-on uses `SUPERVISOR_TOKEN` automatically. Using a non-admin token provides defense-in-depth so HA Core itself blocks admin operations even if the add-on were compromised. |
| `default_guest_scheme` | `https` | URL scheme used by the Admin UI when building links and QR codes. |
| `trust_proxy_headers` | `true` | Reads the client IP from `X-Forwarded-For` when behind Nginx Proxy Manager (used for rate limiting and activity logs). |

---

## Nginx Proxy Manager Setup

All guest dashboards share a single isolated container port (`8124`) and are routed strictly by the HTTP `Host` header. Unmatched hostnames receive `404 Not Found`.

1. In **Nginx Proxy Manager**, create a **Proxy Host**:
   - **Domain Names:** e.g. `guest.home.sumitgt.com`
   - **Scheme:** `http`
   - **Forward Hostname / IP:** your Home Assistant IP (e.g. `192.168.1.10`)
   - **Forward Port:** `8124`
   - **Websockets Support:** optional (updates use Server-Sent Events)
   - **SSL:** enable your certificate / Force SSL if desired
2. Under the **Advanced** tab, paste the following to keep live SSE state updates snappy (disable buffering):

```nginx
location /api/guest/stream {
    proxy_pass http://$server:$port;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
    proxy_set_header Connection "";
    proxy_buffering off;
    proxy_cache off;
    proxy_read_timeout 3600s;
    chunked_transfer_encoding off;
}
```

3. *(Optional)* If you enable a **Proxy Secret** on a dashboard in the Admin UI, add this header inside **Advanced → Custom Nginx Configuration** so direct LAN requests bypassing NPM are rejected:

```nginx
proxy_set_header X-Guest-Proxy-Secret "YOUR_SECRET_HERE";
```

*(When using both the `/api/guest/stream` location block and a proxy secret, include `proxy_set_header X-Guest-Proxy-Secret "YOUR_SECRET_HERE";` inside that location block as well.)*

---

## Top-Down / Bottom-Up (TDBU) Motionblinds

The official Home Assistant `motion_blinds` integration creates three `cover` entities per TDBU blind:

- **`*_combined`** ← **Always select this entity**
- `*_top` (individual rail — de-emphasized in the picker)
- `*_bottom` (individual rail — de-emphasized in the picker)

This add-on translates the interactive window handles (`top%`, `bottom%`, where `0` = bottom sill and `100` = top header) into collision-safe `motion_blinds.set_absolute_position` calls with `absolute_position` and `width`.

---

## Optional Non-Admin Home Assistant Token

To restrict the add-on's upstream credentials to a non-admin HA user:

1. In Home Assistant, go to **Settings → People → Users → Add user**.
2. Create a user (e.g. `guest_dashboards_svc`) with **Administrator turned OFF**.
3. Log in as that user in an incognito window, open **Profile → Security → Long-Lived Access Tokens**, and create a token.
4. Paste it into this add-on's `ha_token` option and restart the add-on.

---

## Troubleshooting

- **`404 Not Found` on your subdomain:** Ensure the exact hostname (without `http://` or port) is listed on an existing dashboard in the Admin UI.
- **Updates don't appear live:** Check that `proxy_buffering off;` is configured for `/api/guest/stream` in Nginx Proxy Manager.
- **`Dashboard Paused` screen:** Re-enable the toggle switch for that dashboard in the Admin UI.
