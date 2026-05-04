use crate::{
    cli_process_runner::CliProcessRunner,
    traits::{AdapterError, ModelAdapter},
};
use async_trait::async_trait;
use cortex_core::{
    types::{
        AdapterHealth, CliEngineConfig, CliEngineRequest, CliEngineResponseStatus, ModelId,
        ModelRequest, ModelResponse, ModelUsage, ProviderId,
    },
    valve::ContextFitter,
};

pub struct GenericCliAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    config: CliEngineConfig,
}

impl GenericCliAdapter {
    pub fn new(provider_id: &str, model_id: &str, config: CliEngineConfig) -> Self {
        Self {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            config,
        }
    }

    fn build_prompt(&self, request: &ModelRequest) -> String {
        let user_block = match request.system.as_deref() {
            Some(system) if !system.is_empty() => {
                format!("System:\n{}\n\nUser:\n{}", system, request.user)
            }
            _ => request.user.clone(),
        };

        let packet = self.build_engine_prompt_packet(&user_block);
        packet.chars().take(self.config.max_input_chars).collect()
    }

    fn build_engine_prompt_packet(&self, user_block: &str) -> String {
        let preamble = match self.config.kind {
            cortex_core::types::CliEngineKind::GeminiCli => {
                "Gemini CLI safe packet: non-interactive completion only."
            }
            cortex_core::types::CliEngineKind::OpencodeCli => {
                "opencode CLI safe packet: advisory/no-write mode only."
            }
            cortex_core::types::CliEngineKind::AiderCli => {
                "Aider CLI safe packet: read-only advisory behavior only."
            }
            cortex_core::types::CliEngineKind::Custom => {
                "Custom CLI safe packet: no-write/no-shell behavior required."
            }
        };

        format!(
            "{preamble}\n\
            Constraints:\n\
            - Do not write files.\n\
            - Do not run shell commands.\n\
            - Keep output compact.\n\
            - Maximum output chars: {max_chars}.\n\n\
            Output schema (JSON):\n\
            {{\"root\":\"...\",\"evidence\":[\"...\"],\"next\":[\"...\"],\"confidence\":0.0}}\n\n\
            Input:\n{user_block}",
            max_chars = self.config.max_output_chars
        )
    }

    fn extract_project_context(&self, request: &ModelRequest) -> (Option<String>, Vec<String>) {
        let Some(metadata) = request.metadata.as_ref() else {
            return (None, Vec::new());
        };
        let Some(metadata_obj) = metadata.as_object() else {
            return (None, Vec::new());
        };

        let project_root = metadata_obj
            .get("project_root")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);

        let context_files = metadata_obj
            .get("context_files")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        (project_root, context_files)
    }

    fn map_cli_response(
        &self,
        response: cortex_core::types::CliEngineResponse,
    ) -> Result<ModelResponse, AdapterError> {
        match response.status {
            CliEngineResponseStatus::Ok => {
                let text = response
                    .output_text
                    .clone()
                    .unwrap_or_else(|| response.output_preview.clone());
                let completion_tokens = ContextFitter::estimate_tokens(&text);
                Ok(ModelResponse {
                    text,
                    tool_calls: None,
                    usage: Some(ModelUsage {
                        prompt_tokens: None,
                        completion_tokens: Some(completion_tokens),
                        total_tokens: Some(completion_tokens),
                    }),
                    raw_headers: None,
                    finish_reason: Some("stop".to_string()),
                    latency_ms: response.latency_ms,
                })
            }
            CliEngineResponseStatus::Unavailable => Err(AdapterError::NotConnected),
            CliEngineResponseStatus::Timeout => Err(AdapterError::Timeout),
            CliEngineResponseStatus::Error => {
                let message = if response.stderr_preview.is_empty() {
                    "cli engine returned error".to_string()
                } else {
                    response.stderr_preview
                };
                Err(AdapterError::ProviderError(message))
            }
        }
    }
}

#[async_trait]
impl ModelAdapter for GenericCliAdapter {
    fn provider_id(&self) -> ProviderId {
        self.provider_id.clone()
    }

    fn model_id(&self) -> ModelId {
        self.model_id.clone()
    }

    async fn health_check(&self) -> AdapterHealth {
        let probe = CliProcessRunner::probe(&self.config);
        AdapterHealth {
            provider_id: self.provider_id.clone(),
            healthy: probe.available,
            message: probe.reason.unwrap_or_else(|| "ok".to_string()),
            latency_ms: probe.latency_ms,
        }
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        let (project_root, context_files) = self.extract_project_context(&request);
        let cli_request = CliEngineRequest {
            request_id: format!(
                "cli-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|duration| duration.as_nanos())
                    .unwrap_or_default()
            ),
            engine_id: self.config.engine_id.clone(),
            prompt: self.build_prompt(&request),
            project_root,
            context_files,
            max_output_chars: self.config.max_output_chars,
            timeout_ms: self.config.timeout_ms,
        };

        let cli_response = CliProcessRunner::run(&self.config, &cli_request)?;
        self.map_cli_response(cli_response)
    }
}

pub struct GeminiCliAdapter {
    inner: GenericCliAdapter,
}

impl GeminiCliAdapter {
    pub fn new(config: CliEngineConfig) -> Self {
        Self {
            inner: GenericCliAdapter::new("cli:gemini_cli", "cli-default", config),
        }
    }
}

#[async_trait]
impl ModelAdapter for GeminiCliAdapter {
    fn provider_id(&self) -> ProviderId {
        self.inner.provider_id()
    }

    fn model_id(&self) -> ModelId {
        self.inner.model_id()
    }

    async fn health_check(&self) -> AdapterHealth {
        self.inner.health_check().await
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        self.inner.complete(request).await
    }
}

pub struct OpencodeCliAdapter {
    inner: GenericCliAdapter,
}

impl OpencodeCliAdapter {
    pub fn new(config: CliEngineConfig) -> Self {
        Self {
            inner: GenericCliAdapter::new("cli:opencode_cli", "cli-default", config),
        }
    }
}

#[async_trait]
impl ModelAdapter for OpencodeCliAdapter {
    fn provider_id(&self) -> ProviderId {
        self.inner.provider_id()
    }

    fn model_id(&self) -> ModelId {
        self.inner.model_id()
    }

    async fn health_check(&self) -> AdapterHealth {
        self.inner.health_check().await
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        self.inner.complete(request).await
    }
}

pub struct AiderCliAdapter {
    inner: GenericCliAdapter,
}

impl AiderCliAdapter {
    pub fn new(config: CliEngineConfig) -> Self {
        Self {
            inner: GenericCliAdapter::new("cli:aider_cli", "cli-default", config),
        }
    }
}

#[async_trait]
impl ModelAdapter for AiderCliAdapter {
    fn provider_id(&self) -> ProviderId {
        self.inner.provider_id()
    }

    fn model_id(&self) -> ModelId {
        self.inner.model_id()
    }

    async fn health_check(&self) -> AdapterHealth {
        self.inner.health_check().await
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        self.inner.complete(request).await
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::*;
    use cortex_core::types::{CliEngineKind, CliWorkingDirPolicy};

    fn test_config(executable: &str) -> CliEngineConfig {
        CliEngineConfig {
            engine_id: "test_cli".to_string(),
            kind: CliEngineKind::Custom,
            display_name: "Test CLI".to_string(),
            executable: executable.to_string(),
            args_template: Vec::new(),
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 1_000,
            max_input_chars: 2_000,
            max_output_chars: 12,
            supports_stdin: true,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        }
    }

    #[tokio::test]
    async fn test_generic_adapter_with_fake_executable() {
        let mut config = test_config("/bin/cat");
        config.max_output_chars = 2_000;
        let adapter =
            GenericCliAdapter::new("cli:test", "cli-default", config.with_safe_defaults());

        let response = adapter
            .complete(ModelRequest {
                user: "hello from test".to_string(),
                ..Default::default()
            })
            .await
            .unwrap();

        assert!(response.text.contains("hello from"));
        assert!(response.usage.is_some());
    }

    #[tokio::test]
    async fn test_missing_executable_maps_unavailable() {
        let adapter = GenericCliAdapter::new(
            "cli:test",
            "cli-default",
            test_config("definitely-not-installed-cli"),
        );

        let result = adapter
            .complete(ModelRequest {
                user: "hello".to_string(),
                ..Default::default()
            })
            .await;
        assert!(matches!(result, Err(AdapterError::NotConnected)));
    }

    #[tokio::test]
    async fn test_timeout_maps_clean_error() {
        let mut config = test_config("/bin/sleep");
        config.args_template = vec!["2".to_string()];
        config.supports_stdin = false;
        config.timeout_ms = 50;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);

        let result = adapter
            .complete(ModelRequest {
                user: "hello".to_string(),
                ..Default::default()
            })
            .await;

        assert!(matches!(result, Err(AdapterError::Timeout)));
    }

    #[tokio::test]
    async fn test_output_preview_cap() {
        let mut config = test_config("/bin/echo");
        config.args_template = vec!["abcdefghijklmnopqrstuvwxyz".to_string()];
        config.supports_stdin = false;
        config.max_output_chars = 5;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);

        let response = adapter
            .complete(ModelRequest {
                user: "hello".to_string(),
                ..Default::default()
            })
            .await
            .unwrap();

        assert_eq!(response.text.len(), 5);
    }

    #[tokio::test]
    async fn test_no_api_keys_required() {
        let mut config = test_config("/bin/echo");
        config.args_template = vec!["ok".to_string()];
        config.supports_stdin = false;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);

        let health = adapter.health_check().await;
        assert!(health.healthy);
    }

    #[test]
    fn test_packet_contains_no_write_and_compact_instructions() {
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", test_config("/bin/cat"));
        let packet = adapter.build_engine_prompt_packet("hello");
        assert!(packet.contains("Do not write files"));
        assert!(packet.contains("Keep output compact"));
    }

    #[test]
    fn test_packet_size_capped_to_max_input_chars() {
        let mut config = test_config("/bin/cat");
        config.max_input_chars = 64;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);
        let prompt = adapter.build_prompt(&ModelRequest {
            user: "x".repeat(500),
            ..Default::default()
        });
        assert!(prompt.chars().count() <= 64);
    }

    #[test]
    fn test_engine_preambles_differ() {
        let gemini = GenericCliAdapter::new(
            "cli:test",
            "cli-default",
            CliEngineConfig {
                kind: CliEngineKind::GeminiCli,
                ..test_config("/bin/cat")
            },
        );
        let aider = GenericCliAdapter::new(
            "cli:test",
            "cli-default",
            CliEngineConfig {
                kind: CliEngineKind::AiderCli,
                ..test_config("/bin/cat")
            },
        );
        assert_ne!(
            gemini.build_engine_prompt_packet("hello"),
            aider.build_engine_prompt_packet("hello")
        );
    }

    #[tokio::test]
    async fn test_project_root_metadata_is_forwarded() {
        let mut config = test_config("/bin/pwd");
        config.supports_stdin = false;
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;
        config.max_output_chars = 512;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);

        let mut dir = std::env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        dir.push(format!("cortex-cli-adapter-root-{ts}"));
        fs::create_dir_all(&dir).unwrap();

        let response = adapter
            .complete(ModelRequest {
                user: "ignored".to_string(),
                metadata: Some(serde_json::json!({
                    "project_root": dir.to_string_lossy().to_string(),
                    "context_files": ["README.md"]
                })),
                ..Default::default()
            })
            .await
            .unwrap();

        assert!(response.text.contains(&dir.to_string_lossy().to_string()));
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_project_root_only_without_metadata_fails_cleanly() {
        let mut config = test_config("/bin/echo");
        config.supports_stdin = false;
        config.working_dir_policy = CliWorkingDirPolicy::ProjectRootOnly;
        let adapter = GenericCliAdapter::new("cli:test", "cli-default", config);

        let result = adapter
            .complete(ModelRequest {
                user: "hello".to_string(),
                ..Default::default()
            })
            .await;

        match result {
            Err(AdapterError::ProviderError(message)) => {
                assert!(message.contains("project_root is required"));
            }
            other => panic!("expected provider error, got {other:?}"),
        }
    }
}
