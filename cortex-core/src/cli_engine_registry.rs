use std::{collections::HashMap, fs, path::Path};

use anyhow::{Context, Result, bail};

use crate::types::CliEngineConfig;

pub struct CliEngineRegistry {
    engines: HashMap<String, CliEngineConfig>,
}

impl Default for CliEngineRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CliEngineRegistry {
    pub fn new() -> Self {
        Self {
            engines: HashMap::new(),
        }
    }

    pub fn load_configs(&mut self, configs: Vec<CliEngineConfig>) -> Result<()> {
        validate_cli_engine_configs(&configs)?;
        self.engines.clear();
        for config in configs {
            let config = config.with_safe_defaults();
            self.engines.insert(config.engine_id.clone(), config);
        }
        Ok(())
    }

    pub fn from_json_str(content: &str) -> Result<Self> {
        let configs: Vec<CliEngineConfig> =
            serde_json::from_str(content).context("failed to parse CLI engine config JSON")?;
        let mut registry = Self::new();
        registry.load_configs(configs)?;
        Ok(registry)
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("failed to read CLI engine config: {}", path.display()))?;
        Self::from_json_str(&content)
    }

    pub fn list(&self) -> Vec<&CliEngineConfig> {
        let mut configs = self.engines.values().collect::<Vec<_>>();
        configs.sort_by(|left, right| left.engine_id.cmp(&right.engine_id));
        configs
    }

    pub fn list_enabled(&self) -> Vec<&CliEngineConfig> {
        self.list()
            .into_iter()
            .filter(|config| config.enabled)
            .collect()
    }
}

pub fn validate_cli_engine_configs(configs: &[CliEngineConfig]) -> Result<()> {
    let mut seen = HashMap::new();
    for config in configs {
        let engine_id = config.engine_id.trim();
        if engine_id.is_empty() {
            bail!("cli engine config has empty engine_id");
        }
        if config.executable.trim().is_empty() {
            bail!("cli engine '{}' has empty executable", config.engine_id);
        }
        if config.timeout_ms < CliEngineConfig::MIN_TIMEOUT_MS {
            bail!(
                "cli engine '{}' has invalid timeout_ms {}",
                config.engine_id,
                config.timeout_ms
            );
        }
        if seen.insert(engine_id.to_string(), ()).is_some() {
            bail!("duplicate cli engine_id '{}'", config.engine_id);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::types::{CliEngineConfig, CliEngineKind, CliWorkingDirPolicy};

    fn make_engine(engine_id: &str, enabled: bool) -> CliEngineConfig {
        CliEngineConfig {
            engine_id: engine_id.to_string(),
            kind: CliEngineKind::Custom,
            display_name: engine_id.to_string(),
            executable: "custom-cli".to_string(),
            args_template: vec!["--json".to_string()],
            env_var_names: vec![],
            working_dir_policy: CliWorkingDirPolicy::ProjectRootOnly,
            timeout_ms: CliEngineConfig::DEFAULT_TIMEOUT_MS,
            max_input_chars: 0,
            max_output_chars: 0,
            supports_stdin: true,
            supports_json_output: false,
            enabled,
            metadata_json: HashMap::new(),
        }
    }

    #[test]
    fn test_validate_cli_engine_configs_rejects_duplicate_engine_id() {
        let first = make_engine("gemini_cli", false);
        let second = make_engine("gemini_cli", true);
        let err = validate_cli_engine_configs(&[first, second]).unwrap_err();
        assert!(
            err.to_string().contains("duplicate cli engine_id"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_registry_list_enabled_omits_disabled() {
        let mut registry = CliEngineRegistry::new();
        registry
            .load_configs(vec![
                make_engine("aider_cli", false),
                make_engine("gemini_cli", true),
            ])
            .unwrap();

        let listed = registry.list();
        assert_eq!(listed.len(), 2);
        let enabled = registry.list_enabled();
        assert_eq!(enabled.len(), 1);
        assert_eq!(enabled[0].engine_id, "gemini_cli");
    }

    #[test]
    fn test_registry_applies_safe_defaults() {
        let mut registry = CliEngineRegistry::new();
        registry
            .load_configs(vec![make_engine("opencode_cli", false)])
            .unwrap();

        let config = registry.list().pop().unwrap();
        assert_eq!(config.timeout_ms, CliEngineConfig::DEFAULT_TIMEOUT_MS);
        assert_eq!(
            config.max_input_chars,
            CliEngineConfig::DEFAULT_MAX_INPUT_CHARS
        );
        assert_eq!(
            config.max_output_chars,
            CliEngineConfig::DEFAULT_MAX_OUTPUT_CHARS
        );
    }

    #[test]
    fn test_default_config_parses_and_is_disabled_by_default() {
        let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        path.push("..");
        path.push("config");
        path.push("default-cli-engines.json");
        let registry = CliEngineRegistry::load_from_path(&path).unwrap();

        let listed = registry.list();
        assert_eq!(listed.len(), 3);
        assert_eq!(registry.list_enabled().len(), 0);
    }

    #[test]
    fn test_invalid_timeout_is_rejected() {
        let mut config = make_engine("gemini_cli", false);
        config.timeout_ms = 10;
        let err = validate_cli_engine_configs(&[config]).unwrap_err();
        assert!(err.to_string().contains("invalid timeout_ms"));
    }

    #[test]
    fn test_missing_executable_still_loads_config() {
        let config = CliEngineConfig {
            executable: "definitely-not-installed-cli".to_string(),
            ..make_engine("custom_missing_cli", false)
        };
        let mut registry = CliEngineRegistry::new();
        let result = registry.load_configs(vec![config]);
        assert!(result.is_ok());
    }
}
