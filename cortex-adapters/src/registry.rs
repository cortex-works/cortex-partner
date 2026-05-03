use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use cortex_core::types::*;

use crate::traits::{AdapterError, ModelAdapter};

#[async_trait]
pub trait AsyncModelAdapter: Send + Sync {
    fn provider_id(&self) -> ProviderId;
    fn model_id(&self) -> ModelId;
    async fn health_check(&self) -> AdapterHealth;
    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError>;
}

#[async_trait]
impl<T: ModelAdapter> AsyncModelAdapter for T {
    fn provider_id(&self) -> ProviderId {
        ModelAdapter::provider_id(self)
    }

    fn model_id(&self) -> ModelId {
        ModelAdapter::model_id(self)
    }

    async fn health_check(&self) -> AdapterHealth {
        ModelAdapter::health_check(self).await
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        ModelAdapter::complete(self, request).await
    }
}

pub type RegisteredAdapter = Arc<dyn AsyncModelAdapter>;

#[derive(Default)]
pub struct AdapterRegistry {
    adapters: HashMap<(String, String), RegisteredAdapter>,
}

impl AdapterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, adapter: RegisteredAdapter) {
        let key = (
            adapter.provider_id().to_string(),
            adapter.model_id().to_string(),
        );
        self.adapters.insert(key, adapter);
    }

    pub fn get(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> Option<&RegisteredAdapter> {
        self.adapters.get(&(provider_id.to_string(), model_id.to_string()))
    }

    pub fn list(&self) -> Vec<(String, String)> {
        self.adapters.keys().cloned().collect()
    }

    pub async fn health_check_all(&self) -> Vec<AdapterHealth> {
        let mut results = Vec::new();
        for adapter in self.adapters.values() {
            results.push(adapter.health_check().await);
        }
        results
    }
}

pub struct AdapterNotFound {
    pub provider: String,
    pub model: String,
}

impl std::fmt::Display for AdapterNotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "adapter not found: {}/{}", self.provider, self.model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockAdapter;

    fn mock_adapter(provider: &str, model: &str) -> RegisteredAdapter {
        Arc::new(MockAdapter::new(provider, model))
    }

    #[tokio::test]
    async fn test_register_and_lookup() {
        let mut reg = AdapterRegistry::new();
        reg.register(mock_adapter("openrouter", "test-model"));

        let found = reg.get("openrouter", "test-model");
        assert!(found.is_some());
    }

    #[tokio::test]
    async fn test_missing_adapter() {
        let reg = AdapterRegistry::new();
        assert!(reg.get("nonexistent", "model").is_none());
    }

    #[tokio::test]
    async fn test_list_adapters() {
        let mut reg = AdapterRegistry::new();
        reg.register(mock_adapter("a", "m1"));
        reg.register(mock_adapter("b", "m2"));
        let list = reg.list();
        assert_eq!(list.len(), 2);
    }

    #[tokio::test]
    async fn test_health_check_all() {
        let mut reg = AdapterRegistry::new();
        reg.register(mock_adapter("mock", "healthy"));
        let health = reg.health_check_all().await;
        assert_eq!(health.len(), 1);
        assert!(health[0].healthy);
    }
}
