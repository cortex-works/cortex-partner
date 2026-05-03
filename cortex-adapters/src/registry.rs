use std::{collections::HashMap, sync::Arc};

use cortex_core::{execution::ProviderExecutionPolicy, registry::ProviderRegistry, types::*};

use crate::{
    factory::{AdapterFactory, AdapterFactoryError},
    traits::ModelAdapter,
};

pub type RegisteredAdapter = Arc<dyn ModelAdapter>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("adapter not found: {provider_id}/{model_id}")]
pub struct AdapterRegistryError {
    pub provider_id: String,
    pub model_id: String,
}

#[derive(Default)]
pub struct AdapterRegistry {
    adapters: HashMap<(String, String), RegisteredAdapter>,
}

impl AdapterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_provider_registry(
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> Result<Self, AdapterFactoryError> {
        let mut registry = Self::new();

        for provider in provider_registry.enabled_providers() {
            for model in &provider.models {
                if let Some(adapter) =
                    AdapterFactory::from_provider_config(provider, model, policy)?
                {
                    registry.register_arc(adapter);
                }
            }
        }

        Ok(registry)
    }

    pub fn register<A>(&mut self, adapter: A)
    where
        A: ModelAdapter + 'static,
    {
        self.register_arc(Arc::new(adapter));
    }

    pub fn register_arc(&mut self, adapter: RegisteredAdapter) {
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
    ) -> Result<RegisteredAdapter, AdapterRegistryError> {
        self.adapters
            .get(&(provider_id.to_string(), model_id.to_string()))
            .cloned()
            .ok_or_else(|| AdapterRegistryError {
                provider_id: provider_id.to_string(),
                model_id: model_id.to_string(),
            })
    }

    pub fn list(&self) -> Vec<(String, String)> {
        let mut registered: Vec<_> = self.adapters.keys().cloned().collect();
        registered.sort();
        registered
    }

    pub async fn health_check_all(&self) -> Vec<AdapterHealth> {
        let mut results = Vec::new();
        for (provider_id, model_id) in self.list() {
            let adapter = self
                .get(&provider_id, &model_id)
                .expect("registered adapter should be retrievable");
            results.push(adapter.health_check().await);
        }
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockAdapter;

    #[tokio::test]
    async fn test_register_and_lookup() {
        let mut reg = AdapterRegistry::new();
        reg.register(MockAdapter::new("openrouter", "test-model"));

        let found = reg.get("openrouter", "test-model");
        assert!(found.is_ok());
    }

    #[tokio::test]
    async fn test_missing_adapter() {
        let reg = AdapterRegistry::new();
        let err = reg
            .get("nonexistent", "model")
            .err()
            .expect("missing adapter should return an error");
        assert_eq!(
            err,
            AdapterRegistryError {
                provider_id: "nonexistent".to_string(),
                model_id: "model".to_string(),
            }
        );
    }

    #[tokio::test]
    async fn test_list_adapters() {
        let mut reg = AdapterRegistry::new();
        reg.register(MockAdapter::new("b", "m2"));
        reg.register(MockAdapter::new("a", "m1"));
        let list = reg.list();
        assert_eq!(
            list,
            vec![
                ("a".to_string(), "m1".to_string()),
                ("b".to_string(), "m2".to_string())
            ]
        );
    }

    #[tokio::test]
    async fn test_health_check_all() {
        let mut reg = AdapterRegistry::new();
        reg.register(MockAdapter::new("mock", "healthy"));
        let health = reg.health_check_all().await;
        assert_eq!(health.len(), 1);
        assert!(health[0].healthy);
        assert_eq!(health[0].provider_id, ProviderId::new("mock"));
    }
}
