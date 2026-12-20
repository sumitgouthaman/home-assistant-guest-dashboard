use crate::ha::{HaBackend, HaError};
use crate::models::EntityState;
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;

pub struct LiveHaBackend {
    ha_url: String,
    token: String,
    http: reqwest::Client,
    states: Arc<RwLock<HashMap<String, EntityState>>>,
    connected: Arc<AtomicBool>,
    tx: broadcast::Sender<EntityState>,
}

impl LiveHaBackend {
    pub fn new(ha_url: String, token: String) -> Arc<Self> {
        let (tx, _) = broadcast::channel(512);
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("reqwest client");

        let backend = Arc::new(Self {
            ha_url: ha_url.trim_end_matches('/').to_string(),
            token,
            http,
            states: Arc::new(RwLock::new(HashMap::new())),
            connected: Arc::new(AtomicBool::new(false)),
            tx,
        });

        let bg = Arc::clone(&backend);
        tokio::spawn(async move {
            bg.run_ws_loop().await;
        });

        backend
    }

    fn ws_url(&self) -> String {
        if let Some(rest) = self.ha_url.strip_prefix("https://") {
            format!("wss://{rest}/api/websocket")
        } else if let Some(rest) = self.ha_url.strip_prefix("http://") {
            if self.ha_url.contains("supervisor/core") {
                format!("ws://{rest}/websocket")
            } else {
                format!("ws://{rest}/api/websocket")
            }
        } else {
            format!("ws://{}/api/websocket", self.ha_url)
        }
    }

    fn rest_service_url(&self, domain: &str, service: &str) -> String {
        // Same path for the Supervisor proxy (`http://supervisor/core`) and direct Core.
        format!("{}/api/services/{domain}/{service}", self.ha_url)
    }

    async fn run_ws_loop(self: Arc<Self>) {
        let mut backoff = Duration::from_secs(1);
        loop {
            let ws_url = self.ws_url();
            tracing::info!(url = %ws_url, "Connecting to Home Assistant WebSocket");
            match self.ws_session(&ws_url).await {
                Ok(()) => {
                    tracing::warn!("Home Assistant WebSocket closed; reconnecting");
                    backoff = Duration::from_secs(1);
                }
                Err(e) => {
                    tracing::warn!(error = %e, retry_secs = backoff.as_secs(), "Home Assistant WebSocket error");
                }
            }
            self.connected.store(false, Ordering::SeqCst);
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(30));
        }
    }

    async fn ws_session(&self, ws_url: &str) -> Result<(), String> {
        let (ws_stream, _) = tokio_tungstenite::connect_async(ws_url)
            .await
            .map_err(|e| format!("connect failed: {e}"))?;
        let (mut write, mut read) = ws_stream.split();

        // Expect auth_required
        if let Some(msg) = read.next().await {
            let _ = msg.map_err(|e| format!("read auth_required: {e}"))?;
        }

        // Send auth
        let auth_msg = json!({
            "type": "auth",
            "access_token": self.token,
        });
        write
            .send(Message::Text(auth_msg.to_string().into()))
            .await
            .map_err(|e| format!("send auth: {e}"))?;

        let auth_resp = read
            .next()
            .await
            .ok_or_else(|| "connection closed waiting for auth_ok".to_string())?
            .map_err(|e| format!("read auth resp: {e}"))?;
        let auth_json: serde_json::Value =
            serde_json::from_str(&auth_resp.into_text().map_err(|e| e.to_string())?)
                .map_err(|e| format!("parse auth resp: {e}"))?;

        if auth_json.get("type").and_then(|v| v.as_str()) != Some("auth_ok") {
            let hint = if self.ha_url.contains("supervisor/core") {
                "the Supervisor proxy only accepts the app's own Supervisor token"
            } else {
                "check that ha_token is a valid Long-Lived Access Token and ha_url points at Home Assistant Core"
            };
            return Err(format!("authentication failed ({hint}): {auth_json}"));
        }

        tracing::info!("Authenticated with Home Assistant WebSocket");
        self.connected.store(true, Ordering::SeqCst);

        // Request initial states & subscribe to state_changed
        write
            .send(Message::Text(json!({ "id": 1, "type": "get_states" }).to_string().into()))
            .await
            .map_err(|e| format!("send get_states: {e}"))?;
        write
            .send(Message::Text(
                json!({
                    "id": 2,
                    "type": "subscribe_events",
                    "event_type": "state_changed"
                })
                .to_string()
                .into(),
            ))
            .await
            .map_err(|e| format!("send subscribe_events: {e}"))?;

        while let Some(frame) = read.next().await {
            let frame = frame.map_err(|e| format!("ws read: {e}"))?;
            let text = match frame {
                Message::Text(t) => t,
                Message::Ping(p) => {
                    let _ = write.send(Message::Pong(p)).await;
                    continue;
                }
                Message::Close(_) => return Ok(()),
                _ => continue,
            };

            let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };

            match v.get("type").and_then(|x| x.as_str()) {
                Some("result") if v.get("id").and_then(|x| x.as_i64()) == Some(1) => {
                    if let Some(arr) = v.get("result").and_then(|x| x.as_array()) {
                        let mut map = self.states.write().unwrap();
                        map.clear();
                        for item in arr {
                            if let Ok(state) = serde_json::from_value::<EntityState>(item.clone()) {
                                map.insert(state.entity_id.clone(), state);
                            }
                        }
                        tracing::info!(count = map.len(), "Loaded initial Home Assistant states");
                    }
                }
                Some("event") => {
                    if let Some(new_state_val) = v
                        .pointer("/event/data/new_state")
                        .filter(|x| !x.is_null())
                    {
                        if let Ok(state) =
                            serde_json::from_value::<EntityState>(new_state_val.clone())
                        {
                            self.states
                                .write()
                                .unwrap()
                                .insert(state.entity_id.clone(), state.clone());
                            let _ = self.tx.send(state);
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(())
    }
}

#[async_trait]
impl HaBackend for LiveHaBackend {
    fn mode(&self) -> &'static str {
        "live"
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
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
        if !self.is_connected() {
            return Err(HaError::NotConnected);
        }
        let url = self.rest_service_url(domain, service);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.token)
            .json(&data)
            .send()
            .await
            .map_err(|e| HaError::Upstream(e.to_string()))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(HaError::Upstream(format!("HTTP {status}: {body}")));
        }
        Ok(())
    }
}
