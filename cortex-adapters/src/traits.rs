use async_trait::async_trait;
use cortex_core::types::*;

#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("Timeout")]
    Timeout,
    #[error("Authentication failed")]
    AuthError,
    #[error("Rate limited")]
    RateLimited { retry_after_secs: Option<u64> },
    #[error("Model error: {0}")]
    ModelError(String),
    #[error("Serialization error: {0}")]
    Serialization(String),
    #[error("Not connected")]
    NotConnected,
    #[error("Provider error: {0}")]
    ProviderError(String),
}

#[async_trait]
pub trait ModelAdapter: Send + Sync {
    fn provider_id(&self) -> ProviderId;

    async fn health_check(&self) -> AdapterHealth;

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError>;

    fn model_id(&self) -> ModelId;
}
