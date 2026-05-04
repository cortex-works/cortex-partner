use std::{collections::HashMap, fs, path::Path};

use anyhow::{Context, Result, bail};

use crate::types::{CliEngineCommandMode, CliEngineConfig, CliEngineKind, CliEngineSafetyPolicy};

pub struct CliEngineRegistry {
    engines: HashMap<String, CliEngineConfig>,
    warnings: Vec<String>,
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
            warnings: Vec::new(),
        }
    }

    pub fn load_configs(&mut self, configs: Vec<CliEngineConfig>) -> Result<()> {
        let allow_unsafe = unsafe_cli_args_override_enabled();
        let warnings = validate_cli_engine_configs_with_policy(&configs, allow_unsafe)?;
        self.engines.clear();
        self.warnings = warnings;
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

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

pub fn validate_cli_engine_configs(configs: &[CliEngineConfig]) -> Result<()> {
    validate_cli_engine_configs_with_policy(configs, false).map(|_| ())
}

pub fn validate_cli_engine_configs_with_policy(
    configs: &[CliEngineConfig],
    allow_unsafe_cli_args: bool,
) -> Result<Vec<String>> {
    let safety = CliEngineSafetyPolicy::default();
    let mut seen = HashMap::new();
    let mut warnings = Vec::new();

    for raw_config in configs {
        let engine_id = raw_config.engine_id.trim();
        if engine_id.is_empty() {
            bail!("cli engine config has empty engine_id");
        }
        if raw_config.executable.trim().is_empty() {
            bail!("cli engine '{}' has empty executable", raw_config.engine_id);
        }
        if raw_config.timeout_ms < CliEngineConfig::MIN_TIMEOUT_MS {
            bail!(
                "cli engine '{}' has invalid timeout_ms {}",
                raw_config.engine_id,
                raw_config.timeout_ms
            );
        }
        if seen.insert(engine_id.to_string(), ()).is_some() {
            bail!("duplicate cli engine_id '{}'", raw_config.engine_id);
        }

        let config = raw_config.clone().with_safe_defaults();
        validate_engine_safety(&config, &safety, allow_unsafe_cli_args, &mut warnings)?;
    }

    Ok(warnings)
}

fn validate_engine_safety(
    config: &CliEngineConfig,
    safety: &CliEngineSafetyPolicy,
    allow_unsafe_cli_args: bool,
    warnings: &mut Vec<String>,
) -> Result<()> {
    if safety.max_args > 0 && config.args_template.len() > safety.max_args {
        let message = format!(
            "cli engine '{}' has too many args ({} > {})",
            config.engine_id,
            config.args_template.len(),
            safety.max_args
        );
        return fail_or_warn(config, allow_unsafe_cli_args, warnings, &message);
    }

    if safety.deny_shell_executable && is_shell_executable(&config.executable) {
        let message = format!(
            "cli engine '{}' uses blocked shell executable '{}'",
            config.engine_id, config.executable
        );
        return fail_or_warn(config, allow_unsafe_cli_args, warnings, &message);
    }

    if safety.deny_write_flags {
        for arg in &config.args_template {
            if is_denied_write_flag(arg) {
                let message = format!(
                    "cli engine '{}' uses denied write-capable flag '{}'",
                    config.engine_id, arg
                );
                fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
            }
        }
    }

    if safety.deny_interactive_without_stdin_policy
        && !config.supports_stdin
        && config
            .args_template
            .iter()
            .any(|arg| matches!(arg.as_str(), "--interactive" | "-i"))
    {
        let message = format!(
            "cli engine '{}' enables interactive mode without stdin support",
            config.engine_id
        );
        fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
    }

    if safety.require_readonly_mode
        && config.enabled
        && config.kind == CliEngineKind::AiderCli
        && !has_aider_readonly_arg(&config.args_template)
    {
        let message = format!(
            "cli engine '{}' (aider) must include read-only args when enabled",
            config.engine_id
        );
        fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
    }

    let mut has_complete_profile = false;
    for profile in &config.command_profiles {
        if profile.profile_id.trim().is_empty() {
            bail!(
                "cli engine '{}' has profile with empty profile_id",
                config.engine_id
            );
        }
        if profile.executable.trim().is_empty() {
            bail!(
                "cli engine '{}' profile '{}' has empty executable",
                config.engine_id,
                profile.profile_id
            );
        }
        if profile.timeout_ms < CliEngineConfig::MIN_TIMEOUT_MS {
            bail!(
                "cli engine '{}' profile '{}' has invalid timeout_ms {}",
                config.engine_id,
                profile.profile_id,
                profile.timeout_ms
            );
        }
        if profile.engine_kind != config.kind {
            bail!(
                "cli engine '{}' profile '{}' has mismatched engine_kind",
                config.engine_id,
                profile.profile_id
            );
        }
        if !profile.safe_mode_required {
            let message = format!(
                "cli engine '{}' profile '{}' must require safe mode",
                config.engine_id, profile.profile_id
            );
            fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
        }
        if profile.mode == CliEngineCommandMode::Complete {
            has_complete_profile = true;
            if !profile.safe_mode_required {
                let message = format!(
                    "cli engine '{}' complete profile '{}' must require safe mode",
                    config.engine_id, profile.profile_id
                );
                fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
            }
            for arg in &profile.args {
                if is_denied_write_flag(arg) {
                    let message = format!(
                        "cli engine '{}' profile '{}' uses denied write-capable flag '{}'",
                        config.engine_id, profile.profile_id, arg
                    );
                    fail_or_warn(config, allow_unsafe_cli_args, warnings, &message)?;
                }
            }
        }
    }

    if !has_complete_profile {
        bail!(
            "cli engine '{}' missing complete command profile",
            config.engine_id
        );
    }

    if !config.enabled {
        if config.kind == CliEngineKind::AiderCli {
            warnings.push(format!(
                "cli engine '{}' remains disabled by default (write-capable engine)",
                config.engine_id
            ));
        } else if matches!(
            config.kind,
            CliEngineKind::GeminiCli | CliEngineKind::OpencodeCli
        ) {
            warnings.push(format!(
                "cli engine '{}' remains disabled by default (explicit opt-in required)",
                config.engine_id
            ));
        }
    }

    Ok(())
}

fn fail_or_warn(
    config: &CliEngineConfig,
    allow_unsafe_cli_args: bool,
    warnings: &mut Vec<String>,
    message: &str,
) -> Result<()> {
    if config.enabled && !allow_unsafe_cli_args {
        bail!(message.to_string());
    }

    warnings.push(format!(
        "{message} (allowed by configuration state/override)"
    ));
    Ok(())
}

fn unsafe_cli_args_override_enabled() -> bool {
    std::env::var("CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            normalized == "1" || normalized == "true" || normalized == "yes"
        })
        .unwrap_or(false)
}

fn is_shell_executable(executable: &str) -> bool {
    let lowered = executable
        .rsplit('/')
        .next()
        .unwrap_or(executable)
        .to_ascii_lowercase();
    matches!(
        lowered.as_str(),
        "sh" | "bash" | "zsh" | "fish" | "cmd" | "pwsh" | "powershell"
    )
}

fn is_denied_write_flag(arg: &str) -> bool {
    matches!(
        arg,
        "--yes"
            | "--auto-commit"
            | "--commit"
            | "--apply"
            | "--write"
            | "--edit"
            | "--dangerously-skip-permissions"
            | "--no-confirm"
            | "--force"
    )
}

fn has_aider_readonly_arg(args: &[String]) -> bool {
    args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--read" | "--read-only" | "--no-auto-commits" | "--no-dirty-commits" | "--dry-run"
        )
    })
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        path::PathBuf,
        sync::{LazyLock, Mutex},
    };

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
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled,
            metadata_json: HashMap::new(),
        }
    }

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

    #[test]
    fn test_unsafe_args_rejected_when_enabled() {
        let mut config = make_engine("aider_cli", true);
        config.kind = CliEngineKind::AiderCli;
        config.args_template = vec!["--apply".to_string()];

        let err = validate_cli_engine_configs(&[config]).unwrap_err();
        assert!(err.to_string().contains("denied write-capable flag"));
    }

    #[test]
    fn test_disabled_unsafe_args_load_with_warning() {
        let mut config = make_engine("aider_cli", false);
        config.kind = CliEngineKind::AiderCli;
        config.args_template = vec!["--apply".to_string()];

        let mut registry = CliEngineRegistry::new();
        registry.load_configs(vec![config]).unwrap();
        assert!(!registry.warnings().is_empty());
    }

    #[test]
    fn test_safe_enabled_config_passes_validation() {
        let mut config = make_engine("aider_cli", true);
        config.kind = CliEngineKind::AiderCli;
        config.args_template = vec!["--read-only".to_string()];
        let result = validate_cli_engine_configs(&[config]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_override_env_allows_unsafe_enabled_args_with_warning() {
        let _guard = ENV_LOCK.lock().unwrap();
        let _env_guard = EnvGuard::set(&[("CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS", Some("true"))]);

        let mut config = make_engine("aider_cli", true);
        config.kind = CliEngineKind::AiderCli;
        config.args_template = vec!["--apply".to_string()];

        let mut registry = CliEngineRegistry::new();
        registry.load_configs(vec![config]).unwrap();
        assert!(
            registry
                .warnings()
                .iter()
                .any(|warning| warning.contains("allowed by configuration state/override"))
        );
    }

    #[test]
    fn test_profiles_serialize() {
        let config = make_engine("gemini_cli", false).with_safe_defaults();
        let encoded = serde_json::to_string(&config).unwrap();
        let decoded: CliEngineConfig = serde_json::from_str(&encoded).unwrap();
        assert!(!decoded.command_profiles.is_empty());
    }

    #[test]
    fn test_complete_profile_requires_safe_mode() {
        let mut config = make_engine("unsafe_profile", true).with_safe_defaults();
        for profile in &mut config.command_profiles {
            if profile.mode == CliEngineCommandMode::Complete {
                profile.safe_mode_required = false;
            }
        }
        let err = validate_cli_engine_configs(&[config]).unwrap_err();
        assert!(err.to_string().contains("must require safe mode"));
    }

    #[test]
    fn test_version_profile_allowed() {
        let mut config = make_engine("version_ok", true).with_safe_defaults();
        config.command_profiles.retain(|p| {
            p.mode == CliEngineCommandMode::Version || p.mode == CliEngineCommandMode::Complete
        });
        let result = validate_cli_engine_configs(&[config]);
        assert!(result.is_ok());
    }
}
