use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Raw Home Assistant entity state snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityState {
    pub entity_id: String,
    pub state: String,
    #[serde(default)]
    pub attributes: serde_json::Value,
    #[serde(default)]
    pub last_changed: Option<String>,
    #[serde(default)]
    pub last_updated: Option<String>,
}

impl EntityState {
    pub fn domain(&self) -> &str {
        self.entity_id.split('.').next().unwrap_or("")
    }

    pub fn friendly_name(&self) -> String {
        self.attributes
            .get("friendly_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.entity_id.clone())
    }
}

/// Supported device kinds in Guest Dashboards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Lamp,
    SmartPlug,
    Blind,
    TdbuBlind,
    Automation,
}

impl DeviceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DeviceKind::Lamp => "lamp",
            DeviceKind::SmartPlug => "smart_plug",
            DeviceKind::Blind => "blind",
            DeviceKind::TdbuBlind => "tdbu_blind",
            DeviceKind::Automation => "automation",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "lamp" => Some(DeviceKind::Lamp),
            "smart_plug" => Some(DeviceKind::SmartPlug),
            "blind" => Some(DeviceKind::Blind),
            "tdbu_blind" => Some(DeviceKind::TdbuBlind),
            "automation" => Some(DeviceKind::Automation),
            _ => None,
        }
    }
}

/// Admin-facing dashboard configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    pub id: String,
    pub name: String,
    pub hostnames: Vec<String>,
    pub enabled: bool,
    pub has_pin: bool,
    #[serde(skip_serializing)]
    pub pin_hash: Option<String>,
    pub pin_version: i64,
    pub proxy_secret: Option<String>,
    pub sections: Vec<Section>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub id: String,
    pub name: String,
    pub hostnames: Vec<String>,
    pub enabled: bool,
    pub has_pin: bool,
    pub has_proxy_secret: bool,
    pub section_count: usize,
    pub device_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    pub id: String,
    pub dashboard_id: String,
    pub name: String,
    pub sort_order: i64,
    pub show_quick_actions: bool,
    pub devices: Vec<DeviceConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub id: String,
    pub section_id: String,
    pub entity_id: String,
    pub kind: DeviceKind,
    pub display_name: String,
    pub icon: Option<String>,
    pub sort_order: i64,
    #[serde(default = "default_true")]
    pub skip_condition: bool,
}

/// Admin payload to create/update a dashboard.
#[derive(Debug, Clone, Deserialize)]
pub struct SaveDashboardRequest {
    pub name: String,
    pub hostnames: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// If omitted, keep existing PIN. If Some(""), clear PIN. If Some("1234"), set/update PIN (bumps pin_version).
    #[serde(default)]
    pub pin: Option<String>,
    /// If omitted, keep existing proxy_secret. If Some(""), clear it. If Some(s), set it.
    #[serde(default)]
    pub proxy_secret: Option<String>,
    #[serde(default)]
    pub sections: Vec<SaveSectionRequest>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveSectionRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default = "default_true")]
    pub show_quick_actions: bool,
    #[serde(default)]
    pub devices: Vec<SaveDeviceRequest>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveDeviceRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub entity_id: String,
    pub kind: DeviceKind,
    pub display_name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default = "default_true")]
    pub skip_condition: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToggleEnabledRequest {
    pub enabled: bool,
}

/// Admin entity picker item.
#[derive(Debug, Clone, Serialize)]
pub struct PickerEntity {
    pub entity_id: String,
    pub domain: String,
    pub friendly_name: String,
    pub state: String,
    pub suggested_kind: DeviceKind,
    pub is_tdbu_sub_entity: bool,
    pub tdbu_parent_hint: Option<String>,
    pub supports_brightness: bool,
    pub supports_color_temp: bool,
    pub supports_color: bool,
    pub supports_position: bool,
    pub supports_tilt: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityEntry {
    pub id: i64,
    pub timestamp: String,
    pub dashboard_id: String,
    pub dashboard_name: String,
    pub device_id: Option<String>,
    pub device_name: String,
    pub entity_id: String,
    pub action: String,
    pub details: serde_json::Value,
    pub client_ip: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminStatus {
    pub ha_connected: bool,
    pub mode: String,
    pub default_guest_scheme: String,
    pub guest_port: u16,
    pub version: String,
    /// "supervisor" | "token" | "mock" | "none"
    pub auth_mode: String,
    /// Internal hostname for reverse proxies running as Home Assistant apps.
    pub internal_hostname: Option<String>,
}

/// Sanitized device state exposed to guest browsers (no raw HA attributes or internal metadata).
#[derive(Debug, Clone, Serialize)]
pub struct GuestDeviceState {
    pub available: bool,
    pub state: String,
    // Lamp / Smart Plug
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_on: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_running: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness_pct: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_brightness: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_color_temp: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_temp_kelvin: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_color_temp_kelvin: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_color_temp_kelvin: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_color: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgb_color: Option<[u8; 3]>,
    // Standard blind
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_position: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supports_tilt: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tilt_position: Option<u8>,
    // TDBU blind
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_position: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom_position: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuestDeviceView {
    pub id: String,
    pub kind: DeviceKind,
    pub display_name: String,
    pub icon: Option<String>,
    pub state: GuestDeviceState,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuestSectionView {
    pub id: String,
    pub name: String,
    pub show_quick_actions: bool,
    pub devices: Vec<GuestDeviceView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuestDashboardView {
    pub dashboard_name: String,
    pub sections: Vec<GuestSectionView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuestSseEvent {
    pub device_id: String,
    pub state: GuestDeviceState,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuestActionRequest {
    pub device_id: String,
    pub action: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuestSectionActionRequest {
    pub section_id: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PinAuthRequest {
    pub pin: String,
}

/// Helper to build sanitized GuestDeviceState from raw HA EntityState.
pub fn sanitize_device_state(kind: DeviceKind, entity: Option<&EntityState>) -> GuestDeviceState {
    let Some(e) = entity else {
        return GuestDeviceState {
            available: false,
            state: "unavailable".into(),
            is_on: None,
            is_running: None,
            brightness_pct: None,
            supports_brightness: None,
            supports_color_temp: None,
            color_temp_kelvin: None,
            min_color_temp_kelvin: None,
            max_color_temp_kelvin: None,
            supports_color: None,
            rgb_color: None,
            position: None,
            supports_position: None,
            supports_tilt: None,
            tilt_position: None,
            top_position: None,
            bottom_position: None,
            width: None,
        };
    };

    let available = e.state != "unavailable" && e.state != "unknown";
    let attrs = &e.attributes;

    match kind {
        DeviceKind::Lamp => {
            let is_on = e.state == "on";
            let color_modes: Vec<&str> = attrs
                .get("supported_color_modes")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|i| i.as_str()).collect())
                .unwrap_or_default();

            let supports_brightness = color_modes.iter().any(|m| {
                matches!(
                    *m,
                    "brightness" | "color_temp" | "hs" | "rgb" | "rgbw" | "rgbww" | "xy" | "white"
                )
            }) || attrs.get("brightness").is_some();

            let supports_color_temp = color_modes.iter().any(|m| *m == "color_temp");
            let supports_color = color_modes
                .iter()
                .any(|m| matches!(*m, "rgb" | "rgbw" | "rgbww" | "hs" | "xy"));

            let brightness_pct = attrs.get("brightness").and_then(|v| v.as_f64()).map(|b| {
                ((b / 255.0) * 100.0).round().clamp(0.0, 100.0) as u8
            });

            let color_temp_kelvin = attrs
                .get("color_temp_kelvin")
                .and_then(|v| v.as_u64())
                .map(|k| k as u32)
                .or_else(|| {
                    attrs
                        .get("color_temp")
                        .and_then(|v| v.as_f64())
                        .filter(|&m| m > 0.0)
                        .map(|mireds| (1_000_000.0 / mireds).round() as u32)
                });

            let min_color_temp_kelvin = attrs
                .get("min_color_temp_kelvin")
                .and_then(|v| v.as_u64())
                .map(|k| k as u32)
                .or_else(|| {
                    attrs
                        .get("max_mireds")
                        .and_then(|v| v.as_f64())
                        .filter(|&m| m > 0.0)
                        .map(|m| (1_000_000.0 / m).round() as u32)
                })
                .or(if supports_color_temp { Some(2200) } else { None });

            let max_color_temp_kelvin = attrs
                .get("max_color_temp_kelvin")
                .and_then(|v| v.as_u64())
                .map(|k| k as u32)
                .or_else(|| {
                    attrs
                        .get("min_mireds")
                        .and_then(|v| v.as_f64())
                        .filter(|&m| m > 0.0)
                        .map(|m| (1_000_000.0 / m).round() as u32)
                })
                .or(if supports_color_temp { Some(6500) } else { None });

            let rgb_color = attrs.get("rgb_color").and_then(|v| v.as_array()).and_then(|a| {
                if a.len() == 3 {
                    Some([
                        a[0].as_u64()? as u8,
                        a[1].as_u64()? as u8,
                        a[2].as_u64()? as u8,
                    ])
                } else {
                    None
                }
            });

            GuestDeviceState {
                available,
                state: e.state.clone(),
                is_on: Some(is_on),
                is_running: None,
                brightness_pct: if supports_brightness {
                    Some(brightness_pct.unwrap_or(if is_on { 100 } else { 0 }))
                } else {
                    None
                },
                supports_brightness: Some(supports_brightness),
                supports_color_temp: Some(supports_color_temp),
                color_temp_kelvin,
                min_color_temp_kelvin,
                max_color_temp_kelvin,
                supports_color: Some(supports_color),
                rgb_color,
                position: None,
                supports_position: None,
                supports_tilt: None,
                tilt_position: None,
                top_position: None,
                bottom_position: None,
                width: None,
            }
        }
        DeviceKind::SmartPlug => GuestDeviceState {
            available,
            state: e.state.clone(),
            is_on: Some(e.state == "on"),
            is_running: None,
            brightness_pct: None,
            supports_brightness: None,
            supports_color_temp: None,
            color_temp_kelvin: None,
            min_color_temp_kelvin: None,
            max_color_temp_kelvin: None,
            supports_color: None,
            rgb_color: None,
            position: None,
            supports_position: None,
            supports_tilt: None,
            tilt_position: None,
            top_position: None,
            bottom_position: None,
            width: None,
        },
        DeviceKind::Blind => {
            let sf = attrs
                .get("supported_features")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            // CoverEntityFeature.SET_POSITION = 4, SET_TILT_POSITION = 128
            let supports_position = (sf & 4) != 0 || attrs.get("current_position").is_some();
            let supports_tilt = (sf & 128) != 0 || attrs.get("current_tilt_position").is_some();
            let position = attrs
                .get("current_position")
                .and_then(|v| v.as_f64())
                .map(|p| p.round().clamp(0.0, 100.0) as u8);
            let tilt_position = attrs
                .get("current_tilt_position")
                .and_then(|v| v.as_f64())
                .map(|p| p.round().clamp(0.0, 100.0) as u8);

            GuestDeviceState {
                available,
                state: e.state.clone(),
                is_on: None,
                is_running: None,
                brightness_pct: None,
                supports_brightness: None,
                supports_color_temp: None,
                color_temp_kelvin: None,
                min_color_temp_kelvin: None,
                max_color_temp_kelvin: None,
                supports_color: None,
                rgb_color: None,
                position,
                supports_position: Some(supports_position),
                supports_tilt: Some(supports_tilt),
                tilt_position,
                top_position: None,
                bottom_position: None,
                width: None,
            }
        }
        DeviceKind::TdbuBlind => {
            let abs_pos = attrs
                .get("absolute_position")
                .and_then(|v| v.as_f64())
                .or_else(|| attrs.get("current_position").and_then(|v| v.as_f64()))
                .unwrap_or(50.0);
            let width = attrs
                .get("width")
                .and_then(|v| v.as_f64())
                .unwrap_or(if e.state == "open" { 0.0 } else { 100.0 });
            let (top, bottom) = crate::tdbu::from_ha_attrs(abs_pos, width);
            let actual_width = top.saturating_sub(bottom);

            GuestDeviceState {
                available,
                state: e.state.clone(),
                is_on: None,
                is_running: None,
                brightness_pct: None,
                supports_brightness: None,
                supports_color_temp: None,
                color_temp_kelvin: None,
                min_color_temp_kelvin: None,
                max_color_temp_kelvin: None,
                supports_color: None,
                rgb_color: None,
                position: None,
                supports_position: None,
                supports_tilt: None,
                tilt_position: None,
                top_position: Some(top),
                bottom_position: Some(bottom),
                width: Some(actual_width),
            }
        }
        DeviceKind::Automation => {
            let is_running = attrs
                .get("current")
                .and_then(|v| v.as_u64())
                .is_some_and(|c| c > 0);
            GuestDeviceState {
                available,
                state: e.state.clone(),
                is_on: None,
                is_running: Some(is_running),
                brightness_pct: None,
                supports_brightness: None,
                supports_color_temp: None,
                color_temp_kelvin: None,
                min_color_temp_kelvin: None,
                max_color_temp_kelvin: None,
                supports_color: None,
                rgb_color: None,
                position: None,
                supports_position: None,
                supports_tilt: None,
                tilt_position: None,
                top_position: None,
                bottom_position: None,
                width: None,
            }
        }
    }
}

/// Categorize HA entities for the Admin Entity Picker.
pub fn build_picker_entities(states: &[EntityState]) -> Vec<PickerEntity> {
    // Collect combined stems so we can flag companion _top and _bottom sub-entities.
    let mut combined_stems: HashMap<String, String> = HashMap::new();
    for s in states {
        if s.domain() == "cover" {
            let has_width = s.attributes.get("width").is_some();
            if has_width {
                if let Some(stem) = s.entity_id.strip_suffix("_combined") {
                    combined_stems.insert(stem.to_string(), s.entity_id.clone());
                }
            }
        }
    }

    let mut out = Vec::new();
    for s in states {
        let domain = s.domain();
        if !matches!(domain, "light" | "switch" | "input_boolean" | "cover" | "automation") {
            continue;
        }

        let attrs = &s.attributes;
        let mut is_tdbu_sub_entity = false;
        let mut tdbu_parent_hint = None;

        let suggested_kind = match domain {
            "light" => DeviceKind::Lamp,
            "switch" | "input_boolean" => DeviceKind::SmartPlug,
            "automation" => DeviceKind::Automation,
            "cover" => {
                let has_width = attrs.get("width").is_some();
                let has_abs = attrs.get("absolute_position").is_some();
                if let Some(stem) = s
                    .entity_id
                    .strip_suffix("_top")
                    .or_else(|| s.entity_id.strip_suffix("_bottom"))
                {
                    if let Some(parent) = combined_stems.get(stem) {
                        is_tdbu_sub_entity = true;
                        tdbu_parent_hint = Some(parent.clone());
                    }
                }
                if !is_tdbu_sub_entity
                    && has_width
                    && has_abs
                    && s.entity_id.ends_with("_combined")
                {
                    DeviceKind::TdbuBlind
                } else if !is_tdbu_sub_entity
                    && has_width
                    && !s.entity_id.ends_with("_top")
                    && !s.entity_id.ends_with("_bottom")
                {
                    DeviceKind::TdbuBlind
                } else {
                    DeviceKind::Blind
                }
            }
            _ => continue,
        };

        let color_modes: Vec<&str> = attrs
            .get("supported_color_modes")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|i| i.as_str()).collect())
            .unwrap_or_default();

        let supports_brightness = domain == "light"
            && (color_modes.iter().any(|m| {
                matches!(
                    *m,
                    "brightness" | "color_temp" | "hs" | "rgb" | "rgbw" | "rgbww" | "xy" | "white"
                )
            }) || attrs.get("brightness").is_some());
        let supports_color_temp = domain == "light" && color_modes.iter().any(|m| *m == "color_temp");
        let supports_color = domain == "light"
            && color_modes
                .iter()
                .any(|m| matches!(*m, "rgb" | "rgbw" | "rgbww" | "hs" | "xy"));

        let sf = attrs
            .get("supported_features")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let supports_position =
            domain == "cover" && ((sf & 4) != 0 || attrs.get("current_position").is_some());
        let supports_tilt =
            domain == "cover" && ((sf & 128) != 0 || attrs.get("current_tilt_position").is_some());

        out.push(PickerEntity {
            entity_id: s.entity_id.clone(),
            domain: domain.to_string(),
            friendly_name: s.friendly_name(),
            state: s.state.clone(),
            suggested_kind,
            is_tdbu_sub_entity,
            tdbu_parent_hint,
            supports_brightness,
            supports_color_temp,
            supports_color,
            supports_position,
            supports_tilt,
        });
    }

    out.sort_by(|a, b| a.friendly_name.to_lowercase().cmp(&b.friendly_name.to_lowercase()));
    out
}
