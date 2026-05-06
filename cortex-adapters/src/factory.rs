use std::{env, sync::Arc};

use cortex_core::{
    execution::{ProviderExecutionMode, ProviderExecutionPolicy},
    types::{ModelConfig, ProviderConfig, ProviderKind},
};

use crate::{
    gemini::GeminiAdapter, mock::MockAdapter, ollama::OllamaAdapter, openai_compat::OpenAICompatibleAdapter,
    registry::RegisteredAdapter, traits::AdapterError,
};

pub struct AdapterFactory;

impl AdapterFactory {
    pub fn from_provider_config(
        provider: &ProviderConfig,
        model: &ModelConfig,
        policy: &ProviderExecutionPolicy,
    ) -> Result<Option<RegisteredAdapter>, AdapterFactoryError> {
        if !provider.enabled {
            return Ok(None);
        }

        match provider.kind {
            ProviderKind::Mock => {
                if policy.allows_mock() {
                    Ok(Some(Arc::new(MockAdapter::new(
                        provider.provider_id.0.as_str(),
                        model.model_id.0.as_str(),
                    ))))
                } else {
                    Ok(None)
                }
            }
            ProviderKind::OpenAiCompatible => {
                Self::build_openai_compatible(provider, model, policy)
            }
            ProviderKind::Gemini => {
                Self::build_gemini(provider, model, policy)
            }
            ProviderKind::LocalOllama => Self::build_ollama(provider, model, policy),
            _ => Self::skip_or_error(
                policy,
                AdapterFactoryError::UnsupportedProviderKind(provider.kind.clone()),
            ),
        }
    }

    fn build_openai_compatible(
        provider: &ProviderConfig,
        model: &ModelConfig,
        policy: &ProviderExecutionPolicy,
    ) -> Result<Option<RegisteredAdapter>, AdapterFactoryError> {
        if matches!(policy.mode, ProviderExecutionMode::MockOnly) {
            return Ok(None);
        }

        if !policy.enable_real_cloud {
            return Self::skip_or_error(
                policy,
                AdapterFactoryError::PolicyBlocked {
                    provider_id: provider.provider_id.to_string(),
                    mode: policy.mode,
                    capability: "real_cloud",
                },
            );
        }

        let base_url = match provider.base_url.as_deref() {
            Some(base_url) => base_url,
            None => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::MissingBaseUrl {
                        provider_id: provider.provider_id.to_string(),
                    },
                );
            }
        };

        let env_name = match provider.api_key_env.as_deref() {
            Some(env_name) => env_name,
            None => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::MissingApiKeyEnv {
                        provider_id: provider.provider_id.to_string(),
                    },
                );
            }
        };

        let api_key = match env::var(env_name) {
            Ok(api_key) => api_key,
            Err(env::VarError::NotPresent) => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::AuthError {
                        provider_id: provider.provider_id.to_string(),
                        env_name: env_name.to_string(),
                    },
                );
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::InvalidApiKeyEnv {
                        provider_id: provider.provider_id.to_string(),
                        env_name: env_name.to_string(),
                    },
                );
            }
        };

        let adapter = OpenAICompatibleAdapter::new_with_key(
            provider.provider_id.0.as_str(),
            model.model_id.0.as_str(),
            base_url,
            &api_key,
        )
        .map_err(AdapterFactoryError::Adapter)?;

        Ok(Some(Arc::new(adapter)))
    }

    fn build_ollama(
        provider: &ProviderConfig,
        model: &ModelConfig,
        policy: &ProviderExecutionPolicy,
    ) -> Result<Option<RegisteredAdapter>, AdapterFactoryError> {
        if matches!(policy.mode, ProviderExecutionMode::MockOnly) {
            return Ok(None);
        }

        if !policy.enable_local {
            return Self::skip_or_error(
                policy,
                AdapterFactoryError::PolicyBlocked {
                    provider_id: provider.provider_id.to_string(),
                    mode: policy.mode,
                    capability: "local",
                },
            );
        }

        let adapter = OllamaAdapter::new(
            provider.provider_id.0.as_str(),
            model.model_id.0.as_str(),
            provider.base_url.as_deref(),
        );

        Ok(Some(Arc::new(adapter)))
    }

    fn build_gemini(
        provider: &ProviderConfig,
        model: &ModelConfig,
        policy: &ProviderExecutionPolicy,
    ) -> Result<Option<RegisteredAdapter>, AdapterFactoryError> {
        if matches!(policy.mode, ProviderExecutionMode::MockOnly) {
            return Ok(None);
        }

        if !policy.enable_real_cloud {
            return Self::skip_or_error(
                policy,
                AdapterFactoryError::PolicyBlocked {
                    provider_id: provider.provider_id.to_string(),
                    mode: policy.mode,
                    capability: "real_cloud",
                },
            );
        }

        let base_url = match provider.base_url.as_deref() {
            Some(base_url) => base_url,
            None => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::MissingBaseUrl {
                        provider_id: provider.provider_id.to_string(),
                    },
                );
            }
        };

        let env_name = match provider.api_key_env.as_deref() {
            Some(env_name) => env_name,
            None => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::MissingApiKeyEnv {
                        provider_id: provider.provider_id.to_string(),
                    },
                );
            }
        };

        let _api_key = match env::var(env_name) {
            Ok(api_key) => api_key,
            Err(env::VarError::NotPresent) => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::AuthError {
                        provider_id: provider.provider_id.to_string(),
                        env_name: env_name.to_string(),
                    },
                );
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Self::skip_or_error(
                    policy,
                    AdapterFactoryError::InvalidApiKeyEnv {
                        provider_id: provider.provider_id.to_string(),
                        env_name: env_name.to_string(),
                    },
                );
            }
        };

        let adapter = GeminiAdapter::new(
            &provider.provider_id.0,
            &model.model_id.0,
            base_url,
            env_name,
        )
        .map_err(|e| AdapterFactoryError::Adapter(e))?;

        Ok(Some(Arc::new(adapter)))
    }

    fn skip_or_error<T>(
        policy: &ProviderExecutionPolicy,
        err: AdapterFactoryError,
    ) -> Result<Option<T>, AdapterFactoryError> {
        if matches!(policy.mode, ProviderExecutionMode::RealOnly) {
            Err(err)
        } else {
            Ok(None)
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AdapterFactoryError {
    #[error("provider {provider_id} is blocked by execution policy {mode:?} for {capability}")]
    PolicyBlocked {
        provider_id: String,
        mode: ProviderExecutionMode,
        capability: &'static str,
    },
    #[error("provider {provider_id} missing base_url")]
    MissingBaseUrl { provider_id: String },
    #[error("provider {provider_id} missing api_key_env")]
    MissingApiKeyEnv { provider_id: String },
    #[error("authentication failed for provider {provider_id}: {env_name} not set")]
    AuthError {
        provider_id: String,
        env_name: String,
    },
    #[error("authentication value for provider {provider_id} is not valid unicode: {env_name}")]
    InvalidApiKeyEnv {
        provider_id: String,
        env_name: String,
    },
    #[error("unsupported provider kind for adapter factory: {0:?}")]
    UnsupportedProviderKind(ProviderKind),
    #[error(transparent)]
    Adapter(#[from] AdapterError),
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        env,
        sync::{LazyLock, Mutex},
    };

    use cortex_core::{
        execution::{ENABLE_OLLAMA_ENV, ENABLE_REAL_PROVIDERS_ENV, PROVIDER_MODE_ENV},
        types::{LimitConfig, ModelId, ProviderClass, ProviderId},
    };

    use super::*;

    static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    struct EnvGuard {
        saved: Vec<(&'static str, Option<String>)>,
    }

    impl EnvGuard {
        fn set(values: &[(&'static str, Option<&str>)]) -> Self {
            let saved = values
                .iter()
                .map(|(name, _)| (*name, env::var(name).ok()))
                .collect::<Vec<_>>();

            for (name, value) in values {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }

            Self { saved }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (name, value) in &self.saved {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }
        }
    }

    fn make_model(kind: ProviderKind) -> ModelConfig {
        ModelConfig {
            model_id: ModelId::new("test-model"),
            kind,
            class: ProviderClass::FreeCloud,
            limits: LimitConfig::default(),
            supports_tools: false,
            tags: vec![],
            metadata: HashMap::new(),
        }
    }

    fn make_provider(
        kind: ProviderKind,
        base_url: Option<&str>,
        api_key_env: Option<&str>,
    ) -> ProviderConfig {
        ProviderConfig {
            provider_id: ProviderId::new("test-provider"),
            kind: kind.clone(),
            class: match kind {
                ProviderKind::LocalOllama => ProviderClass::Local,
                ProviderKind::Mock => ProviderClass::Cli,
                _ => ProviderClass::FreeCloud,
            },
            display_name: "Test Provider".to_string(),
            base_url: base_url.map(str::to_string),
            api_key_env: api_key_env.map(str::to_string),
            models: vec![make_model(kind)],
            limits: LimitConfig::default(),
            privacy_tags: vec![],
            enabled: true,
            user_configurable: true,
                free_first: false,
                requires_api_key: true,
                safe_for_alpha_probe: false,
                probe_model: None,
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_mock_only_skips_real_providers() {
        let provider = make_provider(
            ProviderKind::OpenAiCompatible,
            Some("https://example.com/v1"),
            Some("TEST_API_KEY"),
        );
        let model = provider.models[0].clone();
        let policy = ProviderExecutionPolicy::default();

        let adapter = AdapterFactory::from_provider_config(&provider, &model, &policy).unwrap();

        assert!(adapter.is_none());
    }

    #[test]
    fn test_missing_env_key_returns_none_or_auth_error() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("auto")),
            (ENABLE_REAL_PROVIDERS_ENV, Some("true")),
            (ENABLE_OLLAMA_ENV, None),
        ]);
        let provider = make_provider(
            ProviderKind::OpenAiCompatible,
            Some("https://example.com/v1"),
            Some("MISSING_KEY"),
        );
        let model = provider.models[0].clone();

        let auto_policy = ProviderExecutionPolicy::from_env().unwrap();
        let auto_adapter =
            AdapterFactory::from_provider_config(&provider, &model, &auto_policy).unwrap();
        assert!(auto_adapter.is_none());

        let real_policy = auto_policy.with_mode(ProviderExecutionMode::RealOnly);
        match AdapterFactory::from_provider_config(&provider, &model, &real_policy) {
            Err(AdapterFactoryError::AuthError { .. }) => {}
            Err(other) => panic!("unexpected error: {other}"),
            Ok(_) => panic!("expected auth error for real-only mode"),
        }
    }

    #[test]
    fn test_openai_compatible_adapter_is_built_when_env_key_is_set() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("auto")),
            (ENABLE_REAL_PROVIDERS_ENV, Some("true")),
            (ENABLE_OLLAMA_ENV, None),
            ("TEST_API_KEY", Some("sk-test")),
        ]);

        let provider = make_provider(
            ProviderKind::OpenAiCompatible,
            Some("https://example.com/v1"),
            Some("TEST_API_KEY"),
        );
        let model = provider.models[0].clone();
        let policy = ProviderExecutionPolicy::from_env().unwrap();

        let adapter = AdapterFactory::from_provider_config(&provider, &model, &policy)
            .unwrap()
            .unwrap();

        assert_eq!(adapter.provider_id(), ProviderId::new("test-provider"));
        assert_eq!(adapter.model_id(), ModelId::new("test-model"));
    }

    #[test]
    fn test_ollama_adapter_config_parses_without_live_server() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("auto")),
            (ENABLE_REAL_PROVIDERS_ENV, None),
            (ENABLE_OLLAMA_ENV, Some("true")),
        ]);

        let provider = make_provider(
            ProviderKind::LocalOllama,
            Some("http://127.0.0.1:11434"),
            None,
        );
        let model = provider.models[0].clone();
        let policy = ProviderExecutionPolicy::from_env().unwrap();

        let adapter = AdapterFactory::from_provider_config(&provider, &model, &policy)
            .unwrap()
            .unwrap();

        assert_eq!(adapter.provider_id(), ProviderId::new("test-provider"));
        assert_eq!(adapter.model_id(), ModelId::new("test-model"));
    }

    #[test]
    fn test_mock_adapter_respects_execution_policy() {
        let provider = make_provider(ProviderKind::Mock, None, None);
        let model = provider.models[0].clone();

        let mock_adapter = AdapterFactory::from_provider_config(
            &provider,
            &model,
            &ProviderExecutionPolicy::default(),
        )
        .unwrap()
        .unwrap();

        let auto_policy = ProviderExecutionPolicy::default().with_mode(ProviderExecutionMode::Auto);
        let auto_adapter =
            AdapterFactory::from_provider_config(&provider, &model, &auto_policy).unwrap();

        let fallback_policy = auto_policy.with_mock_fallback(true);
        let fallback_adapter =
            AdapterFactory::from_provider_config(&provider, &model, &fallback_policy)
                .unwrap()
                .unwrap();

        let real_adapter = AdapterFactory::from_provider_config(
            &provider,
            &model,
            &ProviderExecutionPolicy::default().with_mode(ProviderExecutionMode::RealOnly),
        )
        .unwrap();

        assert_eq!(mock_adapter.provider_id(), ProviderId::new("test-provider"));
        assert_eq!(mock_adapter.model_id(), ModelId::new("test-model"));
        assert!(auto_adapter.is_none());
        assert_eq!(
            fallback_adapter.provider_id(),
            ProviderId::new("test-provider")
        );
        assert!(real_adapter.is_none());
    }
}
