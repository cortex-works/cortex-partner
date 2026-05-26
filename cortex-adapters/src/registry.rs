use std::{collections::HashMap, sync::Arc};

use cortex_core::{
    cli_engine_registry::CliEngineRegistry,
    execution::ProviderExecutionPolicy,
    registry::ProviderRegistry,
    types::{CliEngineConfig, CliEngineKind, *},
};

use crate::{
    cli_adapter::{AiderCliAdapter, GeminiCliAdapter, GenericCliAdapter, OpencodeCliAdapter},
    cli_process_runner::CliProcessRunner,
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
        let mut last_error = None;

        for provider in provider_registry.enabled_providers() {
            for model in &provider.models {
                match AdapterFactory::from_provider_config(provider, model, policy) {
                    Ok(Some(adapter)) => registry.register_arc(adapter),
                    Ok(None) => {}
                    Err(error) => last_error = Some(error),
                }
            }
        }

        registry.register_enabled_cli_engines();

        if registry.adapters.is_empty() {
            if let Some(error) = last_error {
                return Err(error);
            }
        }

        Ok(registry)
    }

    fn register_enabled_cli_engines(&mut self) {
        if !cli_engines_opt_in_enabled() {
            return;
        }

        let config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
            .unwrap_or_else(|_| "config/default-cli-engines.json".to_string());
        let path = std::path::Path::new(&config_path);
        if !path.exists() {
            return;
        }

        let Ok(cli_registry) = CliEngineRegistry::load_from_path(path) else {
            return;
        };

        for engine in cli_registry.list_enabled() {
            let probe = CliProcessRunner::probe(engine);
            if !probe.available {
                continue;
            }
            if let Some(adapter) = build_cli_adapter(engine.clone()) {
                self.register_arc(adapter);
            }
        }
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

fn cli_engines_opt_in_enabled() -> bool {
    std::env::var("CORTEX_ENABLE_CLI_ENGINES")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            normalized == "1" || normalized == "true" || normalized == "yes"
        })
        .unwrap_or(false)
}

fn build_cli_adapter(config: CliEngineConfig) -> Option<RegisteredAdapter> {
    match config.kind {
        CliEngineKind::GeminiCli => Some(Arc::new(GeminiCliAdapter::new(config))),
        CliEngineKind::OpencodeCli => Some(Arc::new(OpencodeCliAdapter::new(config))),
        CliEngineKind::AiderCli => Some(Arc::new(AiderCliAdapter::new(config))),
        CliEngineKind::Custom => Some(Arc::new(GenericCliAdapter::new(
            &format!("cli:{}", config.engine_id),
            "cli-default",
            config,
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        sync::{LazyLock, Mutex},
    };

    use cortex_core::{execution::ProviderExecutionMode, types::CliWorkingDirPolicy};

    use super::*;
    use crate::mock::MockAdapter;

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

    fn test_policy() -> ProviderExecutionPolicy {
        ProviderExecutionPolicy {
            mode: ProviderExecutionMode::Auto,
            enable_real_cloud: false,
            enable_local: false,
            allow_mock_fallback: true,
        }
    }

    fn write_cli_config(path: &std::path::Path, enabled: bool, executable: &str) {
        let config = vec![
            CliEngineConfig {
                engine_id: "custom_cli".to_string(),
                kind: CliEngineKind::Custom,
                display_name: "custom".to_string(),
                executable: executable.to_string(),
                args_template: vec![],
                env_var_names: vec!["PATH".to_string()],
                working_dir_policy: CliWorkingDirPolicy::SafeCurrentDir,
                timeout_ms: CliEngineConfig::DEFAULT_TIMEOUT_MS,
                max_input_chars: CliEngineConfig::DEFAULT_MAX_INPUT_CHARS,
                max_output_chars: CliEngineConfig::DEFAULT_MAX_OUTPUT_CHARS,
                supports_stdin: false,
                supports_json_output: false,
                command_profiles: vec![],
                mutation_guard: true,
                allow_mutation: false,
                enabled,
                metadata_json: HashMap::new(),
            }
            .with_safe_defaults(),
        ];
        fs::write(path, serde_json::to_string(&config).unwrap()).unwrap();
    }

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

    #[test]
    fn test_registry_excludes_cli_engines_by_default() {
        let _lock = ENV_LOCK.lock().unwrap();
        let tmp = std::env::temp_dir().join("cortex-cli-engine-registry-default.json");
        write_cli_config(&tmp, true, "/bin/echo");
        let _guard = EnvGuard::set(&[
            ("CORTEX_ENABLE_CLI_ENGINES", Some("false")),
            (
                "CORTEX_CLI_ENGINE_CONFIG_PATH",
                Some(tmp.to_str().unwrap_or_default()),
            ),
        ]);

        let providers = ProviderRegistry::new();
        let registry = AdapterRegistry::from_provider_registry(&providers, &test_policy()).unwrap();
        assert!(registry.list().is_empty());
        let _ = fs::remove_file(tmp);
    }

    #[test]
    fn test_env_opt_in_includes_available_cli_engine() {
        let _lock = ENV_LOCK.lock().unwrap();
        let tmp = std::env::temp_dir().join("cortex-cli-engine-registry-enabled.json");
        write_cli_config(&tmp, true, "/bin/echo");
        let _guard = EnvGuard::set(&[
            ("CORTEX_ENABLE_CLI_ENGINES", Some("true")),
            (
                "CORTEX_CLI_ENGINE_CONFIG_PATH",
                Some(tmp.to_str().unwrap_or_default()),
            ),
        ]);

        let providers = ProviderRegistry::new();
        let registry = AdapterRegistry::from_provider_registry(&providers, &test_policy()).unwrap();
        assert!(
            registry
                .list()
                .contains(&("cli:custom_cli".to_string(), "cli-default".to_string()))
        );
        let _ = fs::remove_file(tmp);
    }

    #[test]
    fn test_real_mode_skips_blocked_local_provider_when_cloud_adapter_is_available() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            ("TEST_REAL_API_KEY", Some("test-key")),
            ("CORTEX_ENABLE_CLI_ENGINES", Some("false")),
            ("CORTEX_CLI_ENGINE_CONFIG_PATH", None),
        ]);

        let mut providers = ProviderRegistry::new();
        providers.load_configs(vec![
            ProviderConfig {
                provider_id: ProviderId::new("cloud"),
                kind: ProviderKind::OpenAiCompatible,
                class: ProviderClass::FreeCloud,
                display_name: "cloud".to_string(),
                base_url: Some("https://example.invalid/v1".to_string()),
                api_key_env: Some("TEST_REAL_API_KEY".to_string()),
                models: vec![ModelConfig {
                    model_id: ModelId::new("cloud-model"),
                    kind: ProviderKind::OpenAiCompatible,
                    class: ProviderClass::FreeCloud,
                    supports_tools: false,
                    tags: vec![],
                    limits: LimitConfig::default(),
                    metadata: HashMap::new(),
                }],
                limits: LimitConfig::default(),
                privacy_tags: vec![],
                enabled: true,
                user_configurable: true,
                free_first: true,
                requires_api_key: true,
                safe_for_alpha_probe: true,
                probe_model: Some("cloud-model".to_string()),
                metadata: HashMap::new(),
            },
            ProviderConfig {
                provider_id: ProviderId::new("ollama"),
                kind: ProviderKind::LocalOllama,
                class: ProviderClass::Local,
                display_name: "ollama".to_string(),
                base_url: Some("http://127.0.0.1:11434".to_string()),
                api_key_env: None,
                models: vec![ModelConfig {
                    model_id: ModelId::new("qwen3.5:4b"),
                    kind: ProviderKind::LocalOllama,
                    class: ProviderClass::Local,
                    supports_tools: false,
                    tags: vec![],
                    limits: LimitConfig::default(),
                    metadata: HashMap::new(),
                }],
                limits: LimitConfig::default(),
                privacy_tags: vec![],
                enabled: true,
                user_configurable: true,
                free_first: false,
                requires_api_key: false,
                safe_for_alpha_probe: false,
                probe_model: Some("qwen3.5:4b".to_string()),
                metadata: HashMap::new(),
            },
        ]);

        let policy = ProviderExecutionPolicy {
            mode: ProviderExecutionMode::RealOnly,
            enable_real_cloud: true,
            enable_local: false,
            allow_mock_fallback: false,
        };

        let registry = AdapterRegistry::from_provider_registry(&providers, &policy).unwrap();
        assert!(
            registry
                .list()
                .contains(&("cloud".to_string(), "cloud-model".to_string()))
        );
        assert!(
            !registry
                .list()
                .contains(&("ollama".to_string(), "qwen3.5:4b".to_string()))
        );
    }
}
