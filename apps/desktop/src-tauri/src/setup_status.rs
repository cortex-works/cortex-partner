use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::{
    cli_engine_registry::CliEngineRegistry,
    types::ProviderConfig,
};
use cortex_storage::{db::CliEngineValidationStore, db::Database};
use serde::Serialize;

use crate::{
    security::{
        sanitize_json_value,
        sanitize_reason,
        sanitize_warnings,
        MAX_DIAGNOSTIC_ARRAY_ITEMS,
        MAX_DIAGNOSTIC_CHARS,
    },
    snippets::mcp_snippet_impl,
};

const DEFAULT_PROVIDER_CONFIG: &str = "config/default-providers.json";
const DEFAULT_CLI_ENGINE_CONFIG: &str = "config/default-cli-engines.json";

#[derive(Debug, Serialize)]
pub struct SystemStatus {
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub db_path: String,
    pub db_exists: bool,
    pub provider_config_path: String,
    pub cli_engine_config_path: String,
    pub cortex_binary_path: Option<String>,
    pub cortex_mcp_binary_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ConfigStatus {
    pub provider_config_exists: bool,
    pub provider_config_valid: bool,
    pub provider_count: usize,
    pub cli_engine_config_exists: bool,
    pub cli_engine_config_valid: bool,
    pub cli_engine_count: usize,
    pub cli_engine_warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderSummary {
    pub provider_id: String,
    pub display_name: String,
    pub kind: String,
    pub class: String,
    pub enabled: bool,
    pub model_count: usize,
    pub api_key_env: Option<String>,
    pub api_key_present: bool,
}

#[derive(Debug, Serialize)]
pub struct CliEngineSummary {
    pub engine_id: String,
    pub kind: String,
    pub display_name: String,
    pub enabled: bool,
    pub executable: String,
    pub mutation_guard: bool,
    pub allow_mutation: bool,
}

#[derive(Debug, Serialize)]
pub struct CliEngineProbeSummary {
    pub engine_id: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub safety_status: String,
    pub warnings: Vec<String>,
    pub reason: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct CliEngineValidationSummary {
    pub validation_id: String,
    pub engine_id: String,
    pub validation_level: String,
    pub executable_available: bool,
    pub version: Option<String>,
    pub probe_status: String,
    pub prompt_status: String,
    pub mutation_guard_status: String,
    pub latency_ms: i64,
    pub created_at: String,
}

pub fn data_dir() -> PathBuf {
    std::env::var("CORTEX_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".cortex")
        })
}

pub fn provider_config_path() -> PathBuf {
    std::env::var("CORTEX_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_PROVIDER_CONFIG))
}

pub fn cli_engine_config_path() -> PathBuf {
    std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_CLI_ENGINE_CONFIG))
}

fn canonicalized_or_display(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

#[cfg(unix)]
fn is_executable_path(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    metadata.is_file() && (metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(windows)]
fn windows_exec_extensions() -> Vec<String> {
    std::env::var("PATHEXT")
        .ok()
        .map(|value| {
            value
                .split(';')
                .map(|ext| ext.trim().to_ascii_lowercase())
                .filter(|ext| !ext.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|exts| !exts.is_empty())
        .unwrap_or_else(|| {
            vec![
                ".com".to_string(),
                ".exe".to_string(),
                ".bat".to_string(),
                ".cmd".to_string(),
            ]
        })
}

#[cfg(windows)]
fn is_executable_path(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    let ext = path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy().to_ascii_lowercase()));
    ext.map(|value| windows_exec_extensions().iter().any(|candidate| candidate == &value))
        .unwrap_or(false)
}

pub fn resolve_executable(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }

    let direct_path = Path::new(trimmed);
    if direct_path.is_absolute() || trimmed.contains('/') || trimmed.contains('\\') {
        if is_executable_path(direct_path) {
            return Some(canonicalized_or_display(direct_path));
        }
        return None;
    }

    let path_var = std::env::var_os("PATH")?;
    for entry in std::env::split_paths(&path_var) {
        #[cfg(windows)]
        {
            let candidate = entry.join(trimmed);
            if is_executable_path(&candidate) {
                return Some(canonicalized_or_display(&candidate));
            }
            for ext in windows_exec_extensions() {
                let candidate = entry.join(format!("{trimmed}{ext}"));
                if is_executable_path(&candidate) {
                    return Some(canonicalized_or_display(&candidate));
                }
            }
        }

        #[cfg(not(windows))]
        {
            let candidate = entry.join(trimmed);
            if is_executable_path(&candidate) {
                return Some(canonicalized_or_display(&candidate));
            }
        }
    }
    None
}

pub fn detect_cortex_mcp_path() -> Option<String> {
    if let Ok(value) = std::env::var("CORTEX_MCP_BINARY_PATH") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            let configured = Path::new(trimmed);
            if is_executable_path(configured) {
                return Some(canonicalized_or_display(configured));
            }
        }
    }

    if let Some(path) = resolve_executable("cortex-mcp") {
        return Some(path);
    }

    #[cfg(windows)]
    let release_candidate = Path::new("target/release/cortex-mcp.exe");
    #[cfg(not(windows))]
    let release_candidate = Path::new("target/release/cortex-mcp");

    if is_executable_path(release_candidate) {
        return Some(canonicalized_or_display(release_candidate));
    }

    None
}

fn load_provider_configs(path: &Path) -> Result<Vec<ProviderConfig>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str::<Vec<ProviderConfig>>(&content).map_err(|e| e.to_string())
}

fn load_cli_registry(path: &Path) -> Result<CliEngineRegistry, String> {
    if !path.exists() {
        return Ok(CliEngineRegistry::new());
    }
    CliEngineRegistry::load_from_path(path).map_err(|e| e.to_string())
}

pub fn system_status_impl() -> SystemStatus {
    let data_dir = data_dir();
    let db_path = data_dir.join("cortex.db");
    SystemStatus {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: data_dir.to_string_lossy().to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        db_exists: db_path.exists(),
        provider_config_path: provider_config_path().to_string_lossy().to_string(),
        cli_engine_config_path: cli_engine_config_path().to_string_lossy().to_string(),
        cortex_binary_path: resolve_executable("cortex"),
        cortex_mcp_binary_path: detect_cortex_mcp_path(),
    }
}

pub fn config_status_impl() -> Result<ConfigStatus, String> {
    let provider_path = provider_config_path();
    let provider_exists = provider_path.exists();
    let provider_configs = load_provider_configs(&provider_path)?;
    let provider_valid = provider_exists || provider_configs.is_empty();

    let cli_path = cli_engine_config_path();
    let cli_exists = cli_path.exists();
    let cli_registry = load_cli_registry(&cli_path)?;

    Ok(ConfigStatus {
        provider_config_exists: provider_exists,
        provider_config_valid: provider_valid,
        provider_count: provider_configs.len(),
        cli_engine_config_exists: cli_exists,
        cli_engine_config_valid: cli_exists || cli_registry.list().is_empty(),
        cli_engine_count: cli_registry.list().len(),
        cli_engine_warnings: sanitize_warnings(cli_registry.warnings().to_vec()),
    })
}

pub fn list_providers_impl() -> Result<Vec<ProviderSummary>, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let mut rows = Vec::new();
    for provider in configs {
        let api_key_present = provider
            .api_key_env
            .as_deref()
            .map(|name| {
                std::env::var(name)
                    .ok()
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
            })
            .unwrap_or(false);

        rows.push(ProviderSummary {
            provider_id: provider.provider_id.to_string(),
            display_name: provider.display_name,
            kind: format!("{:?}", provider.kind),
            class: format!("{:?}", provider.class),
            enabled: provider.enabled,
            model_count: provider.models.len(),
            api_key_env: provider.api_key_env,
            api_key_present,
        });
    }
    Ok(rows)
}

pub fn list_cli_engines_impl() -> Result<Vec<CliEngineSummary>, String> {
    let registry = load_cli_registry(&cli_engine_config_path())?;
    Ok(registry
        .list()
        .iter()
        .map(|engine| CliEngineSummary {
            engine_id: engine.engine_id.clone(),
            kind: format!("{:?}", engine.kind),
            display_name: engine.display_name.clone(),
            enabled: engine.enabled,
            executable: engine.executable.clone(),
            mutation_guard: engine.mutation_guard,
            allow_mutation: engine.allow_mutation,
        })
        .collect())
}

fn open_db() -> Result<Database, String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("cortex.db");
    let db = Database::open(&path).map_err(|e| e.to_string())?;
    db.migrate().map_err(|e| e.to_string())?;
    Ok(db)
}

pub fn cli_engine_validations_impl(limit: usize) -> Result<Vec<CliEngineValidationSummary>, String> {
    let db = open_db()?;
    let rows = CliEngineValidationStore::new(db.conn())
        .list_cli_engine_validations(limit as i64)
        .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|row| CliEngineValidationSummary {
            validation_id: row.validation_id,
            engine_id: row.engine_id,
            validation_level: row.validation_level,
            executable_available: row.executable_available,
            version: row.version,
            probe_status: row.probe_status,
            prompt_status: row.prompt_status,
            mutation_guard_status: row.mutation_guard_status,
            latency_ms: row.latency_ms,
            created_at: row.created_at,
        })
        .collect())
}

pub fn probe_cli_engines_impl() -> Result<Vec<CliEngineProbeSummary>, String> {
    let registry = load_cli_registry(&cli_engine_config_path())?;
    Ok(registry
        .list()
        .iter()
        .map(|engine| {
            let probe = CliProcessRunner::probe(engine);
            CliEngineProbeSummary {
                engine_id: probe.engine_id,
                available: probe.available,
                version: probe.version,
                path: probe.path,
                safety_status: probe.safety_status,
                warnings: sanitize_warnings(probe.warnings),
                reason: sanitize_reason(probe.reason),
                latency_ms: probe.latency_ms,
            }
        })
        .collect())
}

pub fn mcp_resources_impl() -> Result<Vec<String>, String> {
    let mut resources = vec![
        "cortex://capabilities/local-readonly-tools".to_string(),
        "cortex://tools/capabilities".to_string(),
        "cortex://tools/audit/recent".to_string(),
        "cortex://cli-engines/configured".to_string(),
        "cortex://cli-engines/audit/recent".to_string(),
        "cortex://cli-engines/validation/recent".to_string(),
    ];

    let registry = load_cli_registry(&cli_engine_config_path())?;
    for engine in registry.list() {
        resources.push(format!("cortex://cli-engines/audit/{}", engine.engine_id));
        resources.push(format!(
            "cortex://cli-engines/validation/{}",
            engine.engine_id
        ));
    }

    resources.sort();
    resources.dedup();
    Ok(resources)
}

pub fn export_setup_diagnostics_impl(limit: usize) -> Result<serde_json::Value, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();

    let system_status = system_status_impl();
    let config_status = config_status_impl()?;
    let providers = list_providers_impl()?;
    let cli_engines = list_cli_engines_impl()?;
    let validations = cli_engine_validations_impl(limit.min(100))?;
    let mcp_resources = mcp_resources_impl()?;
    let mcp_snippet = mcp_snippet_impl(Some("claude_desktop".to_string()), None)?;

    let snippet_value: serde_json::Value =
        serde_json::from_str(&mcp_snippet.snippet_json).map_err(|e| e.to_string())?;
    let snippet_keys = snippet_value
        .as_object()
        .map(|object| object.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();

    let diagnostics = serde_json::json!({
        "timestamp_unix": now,
        "app_version": env!("CARGO_PKG_VERSION"),
        "system_status": system_status,
        "config_status": config_status,
        "providers": providers,
        "cli_engines": cli_engines,
        "validation_summary": validations,
        "mcp_resources": mcp_resources,
        "mcp_snippet_shape": {
            "client": mcp_snippet.client,
            "command_path": mcp_snippet.command_path,
            "top_level_keys": snippet_keys,
            "has_mcp_servers": snippet_value.get("mcpServers").is_some(),
            "has_server": snippet_value.get("server").is_some()
        }
    });

    Ok(sanitize_json_value(
        diagnostics,
        MAX_DIAGNOSTIC_CHARS,
        MAX_DIAGNOSTIC_ARRAY_ITEMS,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use tempfile::tempdir;

    #[test]
    fn test_list_cli_engines_returns_configured_engines() {
        let dir = tempdir().expect("tempdir");
        let config_path = dir.path().join("cli-engines.json");
        fs::write(
            &config_path,
            serde_json::json!([
                {
                    "engine_id": "wizard_test_cli",
                    "kind": "custom",
                    "display_name": "Wizard Test CLI",
                    "executable": "echo",
                    "args_template": ["--version"],
                    "env_var_names": ["PATH"],
                    "working_dir_policy": "safe_current_dir",
                    "timeout_ms": 5000,
                    "max_input_chars": 1024,
                    "max_output_chars": 256,
                    "supports_stdin": false,
                    "supports_json_output": false,
                    "enabled": false,
                    "metadata_json": {}
                }
            ])
            .to_string(),
        )
        .expect("write cli config");

        let registry = load_cli_registry(&config_path).expect("load registry");
        assert_eq!(registry.list().len(), 1);
        assert_eq!(registry.list()[0].engine_id, "wizard_test_cli");
    }

    #[test]
    fn test_provider_summary_never_leaks_secret_literal() {
        let dir = tempdir().expect("tempdir");
        let config_path = dir.path().join("providers.json");
        fs::write(
            &config_path,
            serde_json::json!([
                {
                    "provider_id": "test_provider",
                    "kind": "mock",
                    "class": "local",
                    "display_name": "Test Provider",
                    "base_url": null,
                    "api_key_env": "TEST_PROVIDER_KEY",
                    "models": [],
                    "limits": {},
                    "privacy_tags": [],
                    "enabled": true,
                    "user_configurable": true,
                    "metadata": {"note": "safe"}
                }
            ])
            .to_string(),
        )
        .expect("write provider config");

        let providers = load_provider_configs(&config_path).expect("load providers");
        let rendered = serde_json::to_string(&providers).expect("serialize providers");
        assert!(!rendered.contains(crate::security::SECRET_LITERAL));
    }

    #[cfg(unix)]
    #[test]
    fn test_executable_detection_rejects_directory_and_non_exec_file() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().expect("tempdir");
        let nested = dir.path().join("nested");
        fs::create_dir_all(&nested).expect("mkdir nested");
        assert!(!is_executable_path(&nested));

        let file = dir.path().join("tool");
        fs::write(&file, "#!/bin/sh\necho ok\n").expect("write file");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).expect("set mode");
        assert!(!is_executable_path(&file));

        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("set mode");
        assert!(is_executable_path(&file));
    }

    #[cfg(windows)]
    #[test]
    fn test_executable_detection_windows_extension_semantics() {
        let dir = tempdir().expect("tempdir");

        let folder = dir.path().join("tool.exe");
        fs::create_dir_all(&folder).expect("mkdir folder");
        assert!(!is_executable_path(&folder));

        let txt = dir.path().join("tool.txt");
        fs::write(&txt, "echo hi").expect("write txt");
        assert!(!is_executable_path(&txt));

        let exe = dir.path().join("tool.exe");
        fs::write(&exe, "binary").expect("write exe");
        assert!(is_executable_path(&exe));
    }

    #[test]
    fn test_export_setup_diagnostics_has_expected_sections() {
        let diagnostics = export_setup_diagnostics_impl(10).expect("export diagnostics");
        let object = diagnostics
            .as_object()
            .expect("diagnostics should be object");

        assert!(object.contains_key("timestamp_unix"));
        assert!(object.contains_key("app_version"));
        assert!(object.contains_key("system_status"));
        assert!(object.contains_key("config_status"));
        assert!(object.contains_key("providers"));
        assert!(object.contains_key("cli_engines"));
        assert!(object.contains_key("validation_summary"));
        assert!(object.contains_key("mcp_resources"));
        assert!(object.contains_key("mcp_snippet_shape"));
    }

    #[test]
    fn test_export_setup_diagnostics_is_secret_safe_and_provider_value_free() {
        let diagnostics = export_setup_diagnostics_impl(10).expect("export diagnostics");
        let serialized = serde_json::to_string(&diagnostics).expect("serialize diagnostics");
        assert!(!serialized.contains(crate::security::SECRET_LITERAL));

        if let Some(providers) = diagnostics.get("providers").and_then(Value::as_array) {
            for provider in providers {
                let obj = provider.as_object().expect("provider row object");
                assert!(obj.contains_key("api_key_env"));
                assert!(obj.contains_key("api_key_present"));
                assert!(!obj.contains_key("api_key_value"));
                assert!(!obj.contains_key("api_key"));
            }
        }
    }

    #[test]
    fn test_export_setup_diagnostics_caps_text_fields() {
        let diagnostics = export_setup_diagnostics_impl(200).expect("export diagnostics");

        fn walk(value: &Value) {
            match value {
                Value::String(text) => {
                    assert!(text.chars().count() <= crate::security::MAX_DIAGNOSTIC_CHARS);
                }
                Value::Array(values) => {
                    assert!(
                        values.len() <= crate::security::MAX_DIAGNOSTIC_ARRAY_ITEMS
                    );
                    for item in values {
                        walk(item);
                    }
                }
                Value::Object(map) => {
                    for item in map.values() {
                        walk(item);
                    }
                }
                _ => {}
            }
        }

        walk(&diagnostics);
    }
}
