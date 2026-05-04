#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::{
    cli_engine_registry::CliEngineRegistry,
    types::ProviderConfig,
};
use cortex_storage::{db::CliEngineValidationStore, db::Database};
use serde::Serialize;

const DEFAULT_PROVIDER_CONFIG: &str = "config/default-providers.json";
const DEFAULT_CLI_ENGINE_CONFIG: &str = "config/default-cli-engines.json";
const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

#[derive(Debug, Serialize)]
struct SystemStatus {
    os: String,
    arch: String,
    data_dir: String,
    db_path: String,
    db_exists: bool,
    provider_config_path: String,
    cli_engine_config_path: String,
    cortex_binary_path: Option<String>,
    cortex_mcp_binary_path: Option<String>,
}

#[derive(Debug, Serialize)]
struct ConfigStatus {
    provider_config_exists: bool,
    provider_config_valid: bool,
    provider_count: usize,
    cli_engine_config_exists: bool,
    cli_engine_config_valid: bool,
    cli_engine_count: usize,
    cli_engine_warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
struct ProviderSummary {
    provider_id: String,
    display_name: String,
    kind: String,
    class: String,
    enabled: bool,
    model_count: usize,
    api_key_env: Option<String>,
    api_key_present: bool,
}

#[derive(Debug, Serialize)]
struct CliEngineSummary {
    engine_id: String,
    kind: String,
    display_name: String,
    enabled: bool,
    executable: String,
    mutation_guard: bool,
    allow_mutation: bool,
}

#[derive(Debug, Serialize)]
struct CliEngineProbeSummary {
    engine_id: String,
    available: bool,
    version: Option<String>,
    path: Option<String>,
    safety_status: String,
    warnings: Vec<String>,
    reason: Option<String>,
    latency_ms: u64,
}

#[derive(Debug, Serialize)]
struct CliEngineValidationSummary {
    validation_id: String,
    engine_id: String,
    validation_level: String,
    executable_available: bool,
    version: Option<String>,
    probe_status: String,
    prompt_status: String,
    mutation_guard_status: String,
    latency_ms: i64,
    created_at: String,
}

#[derive(Debug, Serialize)]
struct McpConfigSnippet {
    client: String,
    snippet_json: String,
    command_path: String,
}

fn data_dir() -> PathBuf {
    std::env::var("CORTEX_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".cortex")
        })
}

fn provider_config_path() -> PathBuf {
    std::env::var("CORTEX_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_PROVIDER_CONFIG))
}

fn cli_engine_config_path() -> PathBuf {
    std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_CLI_ENGINE_CONFIG))
}

fn resolve_executable(name: &str) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    for entry in std::env::split_paths(&path_var) {
        let candidate = entry.join(name);
        if candidate.exists() {
            return Some(candidate.to_string_lossy().to_string());
        }
    }
    None
}

fn detect_cortex_mcp_path() -> Option<String> {
    if let Ok(value) = std::env::var("CORTEX_MCP_BINARY_PATH")
        && !value.trim().is_empty()
    {
        return Some(value);
    }
    if let Some(path) = resolve_executable("cortex-mcp") {
        return Some(path);
    }
    let release_candidate = Path::new("target/release/cortex-mcp");
    if release_candidate.exists() {
        return Some(release_candidate.to_string_lossy().to_string());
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

fn system_status_impl() -> SystemStatus {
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

fn config_status_impl() -> Result<ConfigStatus, String> {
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
        cli_engine_warnings: cli_registry.warnings().to_vec(),
    })
}

fn list_providers_impl() -> Result<Vec<ProviderSummary>, String> {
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

fn list_cli_engines_impl() -> Result<Vec<CliEngineSummary>, String> {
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

fn cli_engine_validations_impl(limit: usize) -> Result<Vec<CliEngineValidationSummary>, String> {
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

fn probe_cli_engines_impl() -> Result<Vec<CliEngineProbeSummary>, String> {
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
                warnings: probe
                    .warnings
                    .into_iter()
                    .map(|warning| {
                        warning
                            .chars()
                            .take(160)
                            .collect::<String>()
                            .replace(SECRET_LITERAL, "[REDACTED_SECRET]")
                    })
                    .collect(),
                reason: probe.reason.map(|reason| {
                    reason
                        .chars()
                        .take(160)
                        .collect::<String>()
                        .replace(SECRET_LITERAL, "[REDACTED_SECRET]")
                }),
                latency_ms: probe.latency_ms,
            }
        })
        .collect())
}

fn mcp_resources_impl() -> Result<Vec<String>, String> {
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

fn mcp_snippet_impl(client: Option<String>, mcp_path: Option<String>) -> Result<McpConfigSnippet, String> {
    let client = client
        .unwrap_or_else(|| "claude_desktop".to_string())
        .trim()
        .to_ascii_lowercase();
    let command_path = mcp_path
        .or_else(detect_cortex_mcp_path)
        .unwrap_or_else(|| "<path-to-cortex-mcp>".to_string());

    let payload = if client == "generic_stdio" {
        serde_json::json!({
            "server": {
                "name": "cortex-partner",
                "command": command_path,
                "args": []
            }
        })
    } else {
        serde_json::json!({
            "mcpServers": {
                "cortex-partner": {
                    "command": command_path,
                    "args": []
                }
            }
        })
    };

    let snippet_json = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    if snippet_json.contains(SECRET_LITERAL) {
        return Err("generated snippet contained secret literal".to_string());
    }

    Ok(McpConfigSnippet {
        client,
        snippet_json,
        command_path: payload
            .pointer("/mcpServers/cortex-partner/command")
            .or_else(|| payload.pointer("/server/command"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("<path-to-cortex-mcp>")
            .to_string(),
    })
}

#[tauri::command]
fn get_system_status() -> Result<SystemStatus, String> {
    Ok(system_status_impl())
}

#[tauri::command]
fn get_config_status() -> Result<ConfigStatus, String> {
    config_status_impl()
}

#[tauri::command]
fn list_providers() -> Result<Vec<ProviderSummary>, String> {
    list_providers_impl()
}

#[tauri::command]
fn list_cli_engines() -> Result<Vec<CliEngineSummary>, String> {
    list_cli_engines_impl()
}

#[tauri::command]
fn get_cli_engine_validations(limit: Option<usize>) -> Result<Vec<CliEngineValidationSummary>, String> {
    cli_engine_validations_impl(limit.unwrap_or(25))
}

#[tauri::command]
fn list_mcp_resources() -> Result<Vec<String>, String> {
    mcp_resources_impl()
}

#[tauri::command]
fn generate_mcp_config_snippet(
    client: Option<String>,
    mcp_path: Option<String>,
) -> Result<McpConfigSnippet, String> {
    mcp_snippet_impl(client, mcp_path)
}

#[tauri::command]
fn validate_config() -> Result<ConfigStatus, String> {
    config_status_impl()
}

#[tauri::command]
fn probe_cli_engines() -> Result<Vec<CliEngineProbeSummary>, String> {
    probe_cli_engines_impl()
}

#[tauri::command]
fn refresh_validation_report(limit: Option<usize>) -> Result<Vec<CliEngineValidationSummary>, String> {
    cli_engine_validations_impl(limit.unwrap_or(25))
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_system_status,
            get_config_status,
            list_providers,
            list_cli_engines,
            get_cli_engine_validations,
            list_mcp_resources,
            generate_mcp_config_snippet,
            validate_config,
            probe_cli_engines,
            refresh_validation_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running cortex desktop wizard");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_mcp_snippet_is_valid_json_and_placeholder_safe() {
        let snippet = mcp_snippet_impl(Some("claude_desktop".to_string()), None).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&snippet.snippet_json).unwrap();
        assert!(parsed.get("mcpServers").is_some());
        assert!(!snippet.snippet_json.contains(SECRET_LITERAL));
    }

    #[test]
    fn test_mcp_snippet_generic_stdio_shape() {
        let snippet = mcp_snippet_impl(
            Some("generic_stdio".to_string()),
            Some("<path-to-cortex-mcp>".to_string()),
        )
        .unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&snippet.snippet_json).unwrap();
        assert!(parsed.get("server").is_some());
        assert_eq!(parsed["server"]["name"], "cortex-partner");
        assert_eq!(snippet.command_path, "<path-to-cortex-mcp>");
        assert!(!snippet.snippet_json.contains(SECRET_LITERAL));
    }

    #[test]
    fn test_mcp_snippet_placeholder_path_round_trip() {
        let snippet = mcp_snippet_impl(
            Some("claude_desktop".to_string()),
            Some("<path-to-cortex-mcp>".to_string()),
        )
        .unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&snippet.snippet_json).unwrap();
        assert_eq!(
            parsed["mcpServers"]["cortex-partner"]["command"],
            "<path-to-cortex-mcp>"
        );
    }

    #[test]
    fn test_list_cli_engines_returns_configured_engines() {
        let dir = tempdir().unwrap();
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
        .unwrap();

        let registry = load_cli_registry(&config_path).unwrap();
        assert_eq!(registry.list().len(), 1);
        assert_eq!(registry.list()[0].engine_id, "wizard_test_cli");
    }

    #[test]
    fn test_provider_summary_never_leaks_secret_literal() {
        let dir = tempdir().unwrap();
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
        .unwrap();

        let providers = load_provider_configs(&config_path).unwrap();
        let rendered = serde_json::to_string(&providers).unwrap();
        assert!(!rendered.contains(SECRET_LITERAL));
    }
}
