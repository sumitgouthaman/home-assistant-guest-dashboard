pub mod live;
pub mod mock;

use crate::models::EntityState;
use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::broadcast;

#[derive(Debug, Error)]
pub enum HaError {
    #[error("not connected to Home Assistant")]
    NotConnected,
    #[error("entity not found: {0}")]
    EntityNotFound(String),
    #[error("service call rejected: {0}")]
    ServiceRejected(String),
    #[error("upstream error: {0}")]
    Upstream(String),
}

#[async_trait]
pub trait HaBackend: Send + Sync {
    fn mode(&self) -> &'static str;
    fn is_connected(&self) -> bool;
    fn get_all_states(&self) -> Vec<EntityState>;
    fn get_state(&self, entity_id: &str) -> Option<EntityState>;
    fn subscribe(&self) -> broadcast::Receiver<EntityState>;
    async fn call_service(
        &self,
        domain: &str,
        service: &str,
        data: serde_json::Value,
    ) -> Result<(), HaError>;
}
