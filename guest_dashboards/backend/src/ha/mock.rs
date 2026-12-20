use crate::ha::{HaBackend, HaError};
use crate::models::EntityState;
use crate::tdbu;
use async_trait::async_trait;
use serde_json::json;
use std::collections::HashMap;
use std::sync::RwLock;
use tokio::sync::broadcast;

pub struct MockHaBackend {
    states: RwLock<HashMap<String, EntityState>>,
    tx: broadcast::Sender<EntityState>,
}

impl MockHaBackend {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        let mut map = HashMap::new();

        let seeded = vec![
            EntityState {
                entity_id: "light.guest_bedside_lamp".into(),
                state: "on".into(),
                attributes: json!({
                    "friendly_name": "Guest Bedside Lamp",
                    "supported_color_modes": ["color_temp"],
                    "color_mode": "color_temp",
                    "brightness": 180,
                    "color_temp_kelvin": 2700,
                    "min_color_temp_kelvin": 2200,
                    "max_color_temp_kelvin": 6500
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "light.living_floor_lamp".into(),
                state: "on".into(),
                attributes: json!({
                    "friendly_name": "Living Room Floor Lamp",
                    "supported_color_modes": ["color_temp", "rgb"],
                    "color_mode": "rgb",
                    "brightness": 215,
                    "rgb_color": [255, 198, 125],
                    "color_temp_kelvin": 3000,
                    "min_color_temp_kelvin": 2000,
                    "max_color_temp_kelvin": 6500
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "light.reading_lamp".into(),
                state: "off".into(),
                attributes: json!({
                    "friendly_name": "Reading Corner Lamp",
                    "supported_color_modes": ["onoff"]
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "switch.guest_fan_plug".into(),
                state: "off".into(),
                attributes: json!({
                    "friendly_name": "Guest Fan Plug"
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "switch.coffee_maker_plug".into(),
                state: "on".into(),
                attributes: json!({
                    "friendly_name": "Coffee Maker Plug"
                }),
                last_changed: None,
                last_updated: None,
            },
            // Motionblinds TDBU set #1 (Guest Bedroom)
            EntityState {
                entity_id: "cover.guest_window_combined".into(),
                state: "open".into(),
                attributes: json!({
                    "friendly_name": "Guest Window Combined",
                    "device_class": "shade",
                    "supported_features": 15,
                    "current_position": 35,
                    "absolute_position": 35,
                    "width": 50
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "cover.guest_window_top".into(),
                state: "open".into(),
                attributes: json!({
                    "friendly_name": "Guest Window Top",
                    "device_class": "shade",
                    "supported_features": 15,
                    "current_position": 60,
                    "absolute_position": 60,
                    "width": 50
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "cover.guest_window_bottom".into(),
                state: "open".into(),
                attributes: json!({
                    "friendly_name": "Guest Window Bottom",
                    "device_class": "shade",
                    "supported_features": 15,
                    "current_position": 10,
                    "absolute_position": 10,
                    "width": 50
                }),
                last_changed: None,
                last_updated: None,
            },
            // Motionblinds TDBU set #2 (Living Bay Window — Privacy mode: bottom 0, top 50)
            EntityState {
                entity_id: "cover.living_bay_window_combined".into(),
                state: "open".into(),
                attributes: json!({
                    "friendly_name": "Living Bay Window Combined",
                    "device_class": "shade",
                    "supported_features": 15,
                    "current_position": 25,
                    "absolute_position": 25,
                    "width": 50
                }),
                last_changed: None,
                last_updated: None,
            },
            // Standard Motionblinds single-rail cover with tilt
            EntityState {
                entity_id: "cover.patio_roller_blind".into(),
                state: "open".into(),
                attributes: json!({
                    "friendly_name": "Patio Roller Blind",
                    "device_class": "blind",
                    "supported_features": 255,
                    "current_position": 70,
                    "current_tilt_position": 55
                }),
                last_changed: None,
                last_updated: None,
            },
            // Automations
            EntityState {
                entity_id: "automation.guest_goodnight".into(),
                state: "on".into(),
                attributes: json!({
                    "friendly_name": "Goodnight Routine",
                    "current": 0
                }),
                last_changed: None,
                last_updated: None,
            },
            EntityState {
                entity_id: "automation.guest_movie_mode".into(),
                state: "on".into(),
                attributes: json!({
                    "friendly_name": "Movie Mode",
                    "current": 0
                }),
                last_changed: None,
                last_updated: None,
            },
        ];

        for s in seeded {
            map.insert(s.entity_id.clone(), s);
        }

        Self {
            states: RwLock::new(map),
            tx,
        }
    }

    fn update_entity(&self, entity: EntityState) {
        self.states
            .write()
            .unwrap()
            .insert(entity.entity_id.clone(), entity.clone());
        let _ = self.tx.send(entity);
    }
}

impl Default for MockHaBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl HaBackend for MockHaBackend {
    fn mode(&self) -> &'static str {
        "mock"
    }

    fn is_connected(&self) -> bool {
        true
    }

    fn get_all_states(&self) -> Vec<EntityState> {
        self.states.read().unwrap().values().cloned().collect()
    }

    fn get_state(&self, entity_id: &str) -> Option<EntityState> {
        self.states.read().unwrap().get(entity_id).cloned()
    }

    fn subscribe(&self) -> broadcast::Receiver<EntityState> {
        self.tx.subscribe()
    }

    async fn call_service(
        &self,
        domain: &str,
        service: &str,
        data: serde_json::Value,
    ) -> Result<(), HaError> {
        let entity_id = data
            .get("entity_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| HaError::ServiceRejected("missing entity_id".into()))?
            .to_string();

        let mut entity = self
            .get_state(&entity_id)
            .ok_or_else(|| HaError::EntityNotFound(entity_id.clone()))?;

        match (domain, service) {
            ("light", "turn_on") => {
                entity.state = "on".into();
                if let Some(obj) = entity.attributes.as_object_mut() {
                    if let Some(pct) = data.get("brightness_pct").and_then(|v| v.as_f64()) {
                        let b = ((pct.clamp(0.0, 100.0) / 100.0) * 255.0).round() as u64;
                        obj.insert("brightness".into(), json!(b));
                    } else if let Some(b) = data.get("brightness").and_then(|v| v.as_u64()) {
                        obj.insert("brightness".into(), json!(b.min(255)));
                    } else if obj.get("supported_color_modes").is_some_and(|m| {
                        m.as_array()
                            .is_some_and(|a| a.iter().any(|x| x.as_str() != Some("onoff")))
                    }) && obj.get("brightness").is_none()
                    {
                        obj.insert("brightness".into(), json!(255));
                    }

                    if let Some(kelvin) = data.get("color_temp_kelvin").and_then(|v| v.as_u64()) {
                        obj.insert("color_temp_kelvin".into(), json!(kelvin));
                        obj.insert("color_mode".into(), json!("color_temp"));
                    }
                    if let Some(rgb) = data.get("rgb_color").and_then(|v| v.as_array()) {
                        if rgb.len() == 3 {
                            obj.insert("rgb_color".into(), json!(rgb));
                            obj.insert("color_mode".into(), json!("rgb"));
                        }
                    }
                }
            }
            ("light", "turn_off") => {
                entity.state = "off".into();
            }
            ("light", "toggle") => {
                entity.state = if entity.state == "on" { "off" } else { "on" }.into();
            }
            ("switch" | "input_boolean", "turn_on") => {
                entity.state = "on".into();
            }
            ("switch" | "input_boolean", "turn_off") => {
                entity.state = "off".into();
            }
            ("switch" | "input_boolean", "toggle") => {
                entity.state = if entity.state == "on" { "off" } else { "on" }.into();
            }
            ("cover", "open_cover") => {
                entity.state = "open".into();
                if let Some(obj) = entity.attributes.as_object_mut() {
                    if obj.contains_key("width") {
                        obj.insert("absolute_position".into(), json!(100));
                        obj.insert("width".into(), json!(0));
                        obj.insert("current_position".into(), json!(100));
                    } else {
                        obj.insert("current_position".into(), json!(100));
                    }
                }
            }
            ("cover", "close_cover") => {
                entity.state = "closed".into();
                if let Some(obj) = entity.attributes.as_object_mut() {
                    if obj.contains_key("width") {
                        obj.insert("absolute_position".into(), json!(50));
                        obj.insert("width".into(), json!(100));
                        obj.insert("current_position".into(), json!(0));
                    } else {
                        obj.insert("current_position".into(), json!(0));
                    }
                }
            }
            ("cover", "stop_cover") => {
                // Keep current position; just broadcast current state.
            }
            ("cover", "set_cover_position") => {
                let pos = data
                    .get("position")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| HaError::ServiceRejected("missing position".into()))?
                    .min(100);
                entity.state = if pos == 0 { "closed" } else { "open" }.into();
                if let Some(obj) = entity.attributes.as_object_mut() {
                    obj.insert("current_position".into(), json!(pos));
                }
            }
            ("cover", "set_cover_tilt_position") => {
                let tilt = data
                    .get("tilt_position")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| HaError::ServiceRejected("missing tilt_position".into()))?
                    .min(100);
                if let Some(obj) = entity.attributes.as_object_mut() {
                    obj.insert("current_tilt_position".into(), json!(tilt));
                }
            }
            ("motion_blinds", "set_absolute_position") => {
                let abs_pos = data
                    .get("absolute_position")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| HaError::ServiceRejected("missing absolute_position".into()))?
                    as f64;
                let width = data
                    .get("width")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as f64;

                // Mirror Motionblinds firmware collision validation
                let half = width / 2.0;
                if abs_pos - half < 0.0 || abs_pos + half > 100.0 || width > 100.0 {
                    return Err(HaError::ServiceRejected(format!(
                        "TDBU collision detected for absolute_position={abs_pos}, width={width}"
                    )));
                }

                let (top, bottom) = tdbu::from_ha_attrs(abs_pos, width);
                entity.state = if width >= 99.0 { "closed" } else { "open" }.into();
                if let Some(obj) = entity.attributes.as_object_mut() {
                    obj.insert("absolute_position".into(), json!(abs_pos.round() as u8));
                    obj.insert("width".into(), json!(width.round() as u8));
                    obj.insert("current_position".into(), json!(abs_pos.round() as u8));
                }
                tracing::debug!(entity_id = %entity_id, top, bottom, abs_pos, width, "Mock TDBU updated");
            }
            ("automation", "trigger") => {
                if !entity_id.starts_with("automation.") {
                    return Err(HaError::ServiceRejected(format!(
                        "expected automation.* entity_id, got {entity_id}"
                    )));
                }
                let skip_condition = match data.get("skip_condition") {
                    Some(v) => v.as_bool().ok_or_else(|| {
                        HaError::ServiceRejected("skip_condition must be a boolean".into())
                    })?,
                    None => true,
                };
                if let Some(obj) = entity.attributes.as_object_mut() {
                    obj.insert("last_skip_condition".into(), json!(skip_condition));
                    let count = obj
                        .get("triggered_count")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0)
                        + 1;
                    obj.insert("triggered_count".into(), json!(count));
                }
                tracing::debug!(entity_id = %entity_id, skip_condition, "Mock automation triggered");
            }
            _ => {
                return Err(HaError::ServiceRejected(format!(
                    "unsupported mock service {domain}.{service}"
                )));
            }
        }

        self.update_entity(entity);
        Ok(())
    }
}
