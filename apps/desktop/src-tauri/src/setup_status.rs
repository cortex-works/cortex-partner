use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::{
    cli_engine_registry::CliEngineRegistry,
    types::{CliEngineConfig, ProviderConfig},
};
use cortex_storage::{
    config_store::{
        BUILTIN_PROVIDER_ORIGIN,
        clear_hydrated_provider_env,
        delete_custom_dynamic_tool_definition as shared_delete_custom_dynamic_tool_definition,
        delete_custom_provider_definition as shared_delete_custom_provider_definition,
        load_custom_dynamic_tool_definitions,
        load_managed_provider_configs,
        provider_api_key_state as shared_provider_api_key_state,
        provider_management_origin,
        CUSTOM_PROVIDER_ORIGIN,
        hydrate_provider_env_from_vault as shared_hydrate_provider_env_from_vault,
        encrypt_secret_value as shared_encrypt_secret_value,
        upsert_custom_dynamic_tool_definition as shared_upsert_custom_dynamic_tool_definition,
        ManagedDynamicToolDefinition,
        upsert_custom_provider_definition as shared_upsert_custom_provider_definition,
        ManagedProviderDefinition,
    },
    db::CliEngineValidationStore,
    db::Database,
};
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
    pub base_url: Option<String>,
    pub management_origin: String,
    pub enabled: bool,
    pub model_count: usize,
    pub api_key_env: Option<String>,
    pub api_key_present: bool,
    pub api_key_source: String,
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

#[derive(Debug, Serialize)]
pub struct SetupProvidersSummary {
    pub providers_ready: usize,
    pub providers_missing: usize,
    pub actions_required: usize,
}

#[derive(Debug, Serialize)]
pub struct SetupProviderRecord {
    pub provider_id: String,
    pub display_name: String,
    pub kind: String,
    pub base_url: Option<String>,
    pub management_origin: String,
    pub enabled: bool,
    pub model_count: usize,
    pub api_key_env: Option<String>,
    pub api_key_present: bool,
    pub api_key_source: String,
    pub status: String,
    pub setup_hint: String,
    pub export_command_template: Option<String>,
    pub docs_url: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderSecretMutation {
    pub provider_id: String,
    pub stored: bool,
}

#[derive(Debug, Serialize)]
pub struct ProviderDefinitionMutation {
    pub provider_id: String,
    pub deleted: bool,
}

#[derive(Debug, Serialize)]
pub struct McpResourceSetting {
    pub resource_uri: String,
    pub label: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct McpResourceMutation {
    pub resource_uri: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct DynamicToolRecord {
    pub tool_id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub safety_level: String,
    pub enabled_by_default: bool,
    pub enabled: bool,
    pub mcp_exposed: bool,
    pub management_origin: String,
    pub delegate_tool_id: String,
}

#[derive(Debug, Serialize)]
pub struct DynamicToolMutation {
    pub tool_id: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct DynamicToolDefinitionMutation {
    pub tool_id: String,
    pub deleted: bool,
}

#[derive(Debug, Serialize)]
pub struct SetupProvidersSnapshot {
    pub providers: Vec<SetupProviderRecord>,
    pub summary: SetupProvidersSummary,
}

#[derive(Debug, Serialize)]
pub struct SetupCliEnginesSummary {
    pub engines_ready: usize,
    pub engines_missing: usize,
    pub actions_required: usize,
}

#[derive(Debug, Serialize)]
pub struct SetupCliEngineRecord {
    pub engine_id: String,
    pub display_name: String,
    pub kind: String,
    pub enabled: bool,
    pub executable: String,
    pub executable_available: Option<bool>,
    pub validation_level: Option<String>,
    pub version: Option<String>,
    pub status: String,
    pub probe_command_template: String,
    pub validation_command_template: String,
    pub prompt_validation_command_template: String,
    pub setup_hint: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderEnabledMutation {
    pub provider_id: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct CliEngineEnabledMutation {
    pub engine_id: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct SetupCliEnginesSnapshot {
    pub engines: Vec<SetupCliEngineRecord>,
    pub summary: SetupCliEnginesSummary,
}

#[derive(Debug, Serialize)]
pub struct ProviderModelOption {
    pub model_id: String,
    pub supports_tools: bool,
    pub class_name: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderModelRecord {
    pub provider_id: String,
    pub display_name: String,
    pub key_present: bool,
    pub models: Vec<ProviderModelOption>,
    pub selected_model: Option<String>,
    pub auto_model_enabled: bool,
    pub recommended_model: Option<String>,
    pub recommendation_reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderModelsSnapshot {
    pub providers: Vec<ProviderModelRecord>,
}

#[derive(Debug, Serialize)]
pub struct ProviderModelMutation {
    pub provider_id: String,
    pub selected_model: Option<String>,
    pub auto_model_enabled: Option<bool>,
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
    resolve_default_config_path("CORTEX_CONFIG_PATH", DEFAULT_PROVIDER_CONFIG)
}

pub fn cli_engine_config_path() -> PathBuf {
    resolve_default_config_path(
        "CORTEX_CLI_ENGINE_CONFIG_PATH",
        DEFAULT_CLI_ENGINE_CONFIG,
    )
}

fn push_unique_root(roots: &mut Vec<PathBuf>, candidate: PathBuf) {
    if !roots.iter().any(|existing| existing == &candidate) {
        roots.push(candidate);
    }
}

fn push_with_ancestors(roots: &mut Vec<PathBuf>, path: &Path) {
    for ancestor in path.ancestors() {
        push_unique_root(roots, ancestor.to_path_buf());
        push_unique_root(roots, ancestor.join("Resources"));
    }
}

fn config_search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Ok(current_dir) = std::env::current_dir() {
        push_with_ancestors(&mut roots, &current_dir);
    }

    push_with_ancestors(&mut roots, Path::new(env!("CARGO_MANIFEST_DIR")));

    if let Ok(executable) = std::env::current_exe() {
        if let Some(parent) = executable.parent() {
            push_with_ancestors(&mut roots, parent);
        }
    }

    roots
}

fn resolve_relative_path_from_roots(relative_path: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    roots.iter()
        .map(|root| root.join(relative_path))
        .find(|candidate| candidate.exists())
}

fn resolve_default_config_path(env_var: &str, default_relative: &str) -> PathBuf {
    if let Ok(value) = std::env::var(env_var) {
        return PathBuf::from(value);
    }

    let direct = PathBuf::from(default_relative);
    if direct.exists() {
        return direct;
    }

    resolve_relative_path_from_roots(default_relative, &config_search_roots())
        .unwrap_or(direct)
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
    let db = open_db().ok();
    load_managed_provider_configs(path, db.as_ref())
}

fn load_cli_registry(path: &Path) -> Result<CliEngineRegistry, String> {
    if !path.exists() {
        return Ok(CliEngineRegistry::new());
    }
    CliEngineRegistry::load_from_path(path).map_err(|e| e.to_string())
}

fn provider_secret_setting_key(provider_id: &str) -> String {
    format!("secret.provider.{provider_id}.api_key")
}

fn provider_enabled_setting_key(provider_id: &str) -> String {
    format!("provider.{provider_id}.enabled")
}

fn cli_engine_enabled_setting_key(engine_id: &str) -> String {
    format!("cli_engine.{engine_id}.enabled")
}

fn dynamic_tool_enabled_setting_key(tool_id: &str) -> String {
    format!("dynamic_tool.{tool_id}.enabled")
}

fn builtin_dynamic_tool(
    tool_id: &str,
    display_name: &str,
    description: &str,
    category: &str,
    safety_level: &str,
    enabled_by_default: bool,
) -> DynamicToolRecord {
    DynamicToolRecord {
        tool_id: tool_id.to_string(),
        display_name: display_name.to_string(),
        description: description.to_string(),
        category: category.to_string(),
        safety_level: safety_level.to_string(),
        enabled_by_default,
        enabled: enabled_by_default,
        mcp_exposed: enabled_by_default && safety_level == "readonly",
        management_origin: BUILTIN_PROVIDER_ORIGIN.to_string(),
        delegate_tool_id: tool_id.to_string(),
    }
}

fn mcp_resource_setting_key(resource_uri: &str) -> String {
    let normalized = resource_uri
        .chars()
        .map(|char| {
            if char.is_ascii_alphanumeric() {
                char
            } else {
                '_'
            }
        })
        .collect::<String>();
    format!("mcp.resource.{normalized}.enabled")
}

fn default_dynamic_tool_catalog() -> Vec<DynamicToolRecord> {
    vec![
        builtin_dynamic_tool(
            "project.files.list",
            "List Project Files",
            "List capped directory entries under the project root",
            "project_readonly",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.files.read",
            "Read Project File",
            "Return a capped preview for a project file; denies .env and key material",
            "project_readonly",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.search_text",
            "Search Project Text",
            "Return capped text search hits under the project root",
            "project_readonly",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.todo.scan",
            "Scan TODO Markers",
            "Scan capped TODO, FIXME, XXX, and HACK markers under the project root",
            "project_processing",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.git.status",
            "Git Status",
            "Return a concise git status summary",
            "git_readonly",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.git.diff_summary",
            "Git Diff Summary",
            "Return a concise git diffstat summary",
            "git_readonly",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "cortex.provider.health",
            "Provider Health",
            "Return configured provider health metadata without secrets",
            "cortex_status",
            "readonly",
            true,
        ),
        builtin_dynamic_tool(
            "project.files.write_plan",
            "Write Plan Preview",
            "Build a dry-run single-file write plan preview with diff preview and safety findings",
            "project_write_preview",
            "write_preview",
            true,
        ),
        builtin_dynamic_tool(
            "project.files.fixture_apply",
            "Fixture Apply",
            "Apply a dry-run write plan only inside an explicit or auto-created temp fixture root",
            "project_fixture_write",
            "fixture_write",
            true,
        ),
        builtin_dynamic_tool(
            "project.files.fixture_rollback",
            "Fixture Rollback",
            "Rollback a prior fixture-only write execution inside the recorded temp fixture root",
            "project_fixture_write",
            "fixture_write",
            true,
        ),
    ]
}

fn dynamic_tool_catalog(db: &Database) -> Result<Vec<DynamicToolRecord>, String> {
    let builtin = default_dynamic_tool_catalog();
    let custom = load_custom_dynamic_tool_definitions(db)?
        .into_iter()
        .filter_map(|definition| dynamic_tool_from_definition(&builtin, definition))
        .collect::<Vec<_>>();
    let mut catalog = builtin;
    catalog.extend(custom);
    Ok(catalog)
}

fn dynamic_tool_from_definition(
    builtin_catalog: &[DynamicToolRecord],
    definition: ManagedDynamicToolDefinition,
) -> Option<DynamicToolRecord> {
    if builtin_catalog
        .iter()
        .any(|tool| tool.tool_id == definition.tool_id)
    {
        return None;
    }

    let delegate = builtin_catalog
        .iter()
        .find(|tool| tool.tool_id == definition.delegate_tool_id)?;

    Some(DynamicToolRecord {
        tool_id: definition.tool_id,
        display_name: definition.display_name,
        description: definition.description,
        category: definition.category,
        safety_level: delegate.safety_level.clone(),
        enabled_by_default: definition.enabled_by_default,
        enabled: definition.enabled_by_default,
        mcp_exposed: definition.enabled_by_default && delegate.safety_level == "readonly",
        management_origin: CUSTOM_PROVIDER_ORIGIN.to_string(),
        delegate_tool_id: delegate.tool_id.clone(),
    })
}

fn encrypt_secret_value(plaintext: &str) -> Result<String, String> {
    shared_encrypt_secret_value(&data_dir(), plaintext)
}

fn provider_enabled_state(provider: &ProviderConfig, db: &Database) -> Result<bool, String> {
    let key = provider_enabled_setting_key(&provider.provider_id.to_string());
    match browser_setting_value(db, &key)? {
        Some(value) => Ok(value.parse::<bool>().unwrap_or(provider.enabled)),
        None => Ok(provider.enabled),
    }
}

fn cli_engine_enabled_state(engine_id: &str, default_enabled: bool, db: &Database) -> Result<bool, String> {
    let key = cli_engine_enabled_setting_key(engine_id);
    match browser_setting_value(db, &key)? {
        Some(value) => Ok(value.parse::<bool>().unwrap_or(default_enabled)),
        None => Ok(default_enabled),
    }
}

fn dynamic_tool_enabled_from_db(db: &Database, tool_id: &str, default_enabled: bool) -> Result<bool, String> {
    let key = dynamic_tool_enabled_setting_key(tool_id);
    match browser_setting_value(db, &key)? {
        Some(value) => Ok(value.parse::<bool>().unwrap_or(default_enabled)),
        None => Ok(default_enabled),
    }
}

fn provider_api_key_state(
    provider: &ProviderConfig,
    db: Option<&Database>,
) -> Result<(bool, String), String> {
    shared_provider_api_key_state(provider, db, &data_dir())
}

fn hydrate_provider_env_from_vault(provider: &ProviderConfig, db: &Database) -> Result<(), String> {
    shared_hydrate_provider_env_from_vault(&data_dir(), provider, db)
}

fn provider_status(
    kind: &cortex_core::types::ProviderKind,
    api_key_present: bool,
    enabled: bool,
) -> &'static str {
    if !enabled {
        return "disabled";
    }

    match kind {
        cortex_core::types::ProviderKind::Mock => "ready",
        cortex_core::types::ProviderKind::LocalOllama
        | cortex_core::types::ProviderKind::LocalLmStudio
        | cortex_core::types::ProviderKind::LocalLlamaCpp
        | cortex_core::types::ProviderKind::LocalVllm => "local_only",
        _ => {
            if api_key_present {
                "ready"
            } else {
                "missing_api_key"
            }
        }
    }
}

fn provider_setup_hint(status: &str, api_key_env: Option<&str>) -> String {
    match status {
        "ready" => "Provider is ready.".to_string(),
        "missing_api_key" => api_key_env
            .map(|env| format!("Set the env var: export {env}=<your_key>"))
            .unwrap_or_else(|| "Set the required API key env var.".to_string()),
        "local_only" => "Start the local server and ensure it is reachable.".to_string(),
        "disabled" => "Enable this provider in config to use it.".to_string(),
        _ => "Check provider configuration.".to_string(),
    }
}

fn provider_export_template(api_key_env: Option<&str>) -> Option<String> {
    api_key_env.map(|env| format!("export {env}=<your_key>"))
}

fn provider_docs_url(provider_id: &str) -> Option<&'static str> {
    match provider_id {
        "openrouter" => Some("https://openrouter.ai/docs"),
        "openai" => Some("https://platform.openai.com/api-keys"),
        "anthropic" => Some("https://docs.anthropic.com/en/api"),
        "ollama" => Some("https://ollama.com/"),
        _ => None,
    }
}

fn cli_engine_status(
    enabled: bool,
    validation_level: Option<&str>,
    probe_status: Option<&str>,
    executable_available: Option<bool>,
) -> &'static str {
    if !enabled {
        return "disabled";
    }

    match validation_level {
        None => "probe_required",
        Some(level) => {
            let available = executable_available.unwrap_or(false);
            let probe_ok = probe_status.map(|status| status == "ok").unwrap_or(false);
            if !available || !probe_ok {
                "missing_executable"
            } else if level == "mutation_guard" {
                "ready"
            } else {
                "prompt_validation_optional"
            }
        }
    }
}

fn cli_engine_setup_hint(status: &str, executable: &str) -> String {
    match status {
        "ready" => "CLI engine is ready.".to_string(),
        "missing_executable" => {
            format!("Install or verify the executable '{executable}' is on PATH.")
        }
        "probe_required" => {
            "Run a probe to verify the executable before prompt validation.".to_string()
        }
        "prompt_validation_optional" => {
            "Probe passed. Prompt validation is optional and must be run manually.".to_string()
        }
        "disabled" => "Enable this engine in config to use it.".to_string(),
        _ => "Check CLI engine configuration.".to_string(),
    }
}

fn recommended_provider_model(provider: &ProviderConfig) -> (Option<String>, Option<String>) {
    if let Some(model) = provider.probe_model.as_ref() {
        return (
            Some(model.clone()),
            Some("Uses the configured probe model for stable setup checks.".to_string()),
        );
    }

    if let Some(model) = provider.models.iter().find(|model| model.supports_tools) {
        return (
            Some(model.model_id.to_string()),
            Some("Prefers the first configured tool-capable model.".to_string()),
        );
    }

    provider.models.first().map_or((None, None), |model| {
        (
            Some(model.model_id.to_string()),
            Some("Falls back to the first configured provider model.".to_string()),
        )
    })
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
    let provider_valid = provider_exists;

    let cli_path = cli_engine_config_path();
    let cli_exists = cli_path.exists();
    let cli_registry = load_cli_registry(&cli_path)?;

    Ok(ConfigStatus {
        provider_config_exists: provider_exists,
        provider_config_valid: provider_valid,
        provider_count: provider_configs.len(),
        cli_engine_config_exists: cli_exists,
        cli_engine_config_valid: cli_exists,
        cli_engine_count: cli_registry.list().len(),
        cli_engine_warnings: sanitize_warnings(cli_registry.warnings().to_vec()),
    })
}

pub fn list_providers_impl() -> Result<Vec<ProviderSummary>, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let db = open_db()?;
    let mut rows = Vec::new();
    for provider in configs {
        hydrate_provider_env_from_vault(&provider, &db)?;
        let enabled = provider_enabled_state(&provider, &db)?;
        let (api_key_present, api_key_source) = provider_api_key_state(&provider, Some(&db))?;
        let management_origin = provider_management_origin(&provider);

        rows.push(ProviderSummary {
            provider_id: provider.provider_id.to_string(),
            display_name: provider.display_name,
            kind: format!("{:?}", provider.kind),
            class: format!("{:?}", provider.class),
            base_url: provider.base_url,
            management_origin,
            enabled,
            model_count: provider.models.len(),
            api_key_env: provider.api_key_env,
            api_key_present,
            api_key_source,
        });
    }
    Ok(rows)
}

pub fn list_setup_providers_impl() -> Result<SetupProvidersSnapshot, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let db = open_db()?;
    let mut providers_ready = 0;
    let mut providers_missing = 0;
    let mut rows = Vec::new();

    for provider in configs {
        hydrate_provider_env_from_vault(&provider, &db)?;
        let (api_key_present, api_key_source) = provider_api_key_state(&provider, Some(&db))?;
        let api_key_env = provider.api_key_env.clone();
        let enabled = provider_enabled_state(&provider, &db)?;
        let management_origin = provider_management_origin(&provider);
        let status = provider_status(&provider.kind, api_key_present, enabled).to_string();
        if status == "ready" || status == "local_only" {
            providers_ready += 1;
        } else if status == "missing_api_key" {
            providers_missing += 1;
        }

        rows.push(SetupProviderRecord {
            provider_id: provider.provider_id.to_string(),
            display_name: provider.display_name,
            kind: format!("{:?}", provider.kind).to_ascii_lowercase(),
            base_url: provider.base_url,
            management_origin,
            enabled,
            model_count: provider.models.len(),
            api_key_env: api_key_env.clone(),
            api_key_present,
            api_key_source,
            status: status.clone(),
            setup_hint: provider_setup_hint(&status, api_key_env.as_deref()),
            export_command_template: provider_export_template(api_key_env.as_deref()),
            docs_url: provider_docs_url(&provider.provider_id.0).map(str::to_string),
            warnings: Vec::new(),
        });
    }

    Ok(SetupProvidersSnapshot {
        providers: rows,
        summary: SetupProvidersSummary {
            providers_ready,
            providers_missing,
            actions_required: providers_missing,
        },
    })
}

pub fn list_cli_engines_impl() -> Result<Vec<CliEngineSummary>, String> {
    let registry = load_cli_registry(&cli_engine_config_path())?;
    let db = open_db()?;
    Ok(registry
        .list()
        .iter()
        .map(|engine| CliEngineSummary {
            engine_id: engine.engine_id.clone(),
            kind: format!("{:?}", engine.kind),
            display_name: engine.display_name.clone(),
            enabled: cli_engine_enabled_state(&engine.engine_id, engine.enabled, &db).unwrap_or(engine.enabled),
            executable: engine.executable.clone(),
            mutation_guard: engine.mutation_guard,
            allow_mutation: engine.allow_mutation,
        })
        .collect())
}

pub fn list_setup_cli_engines_impl() -> Result<SetupCliEnginesSnapshot, String> {
    let registry = load_cli_registry(&cli_engine_config_path())?;
    let db = open_db()?;
    let validation_store = CliEngineValidationStore::new(db.conn());
    let mut engines_ready = 0;
    let mut engines_missing = 0;
    let mut rows = Vec::new();

    for engine in registry.list() {
        let latest = validation_store
            .latest_cli_engine_validation(&engine.engine_id)
            .map_err(|e| e.to_string())?;

        let (validation_level, version, probe_status, executable_available) = if let Some(row) = &latest {
            (
                Some(row.validation_level.clone()),
                row.version.clone(),
                Some(row.probe_status.as_str()),
                Some(row.executable_available),
            )
        } else {
            (None, None, None, None)
        };

        let status = cli_engine_status(
            cli_engine_enabled_state(&engine.engine_id, engine.enabled, &db)?,
            validation_level.as_deref(),
            probe_status,
            executable_available,
        )
        .to_string();

        if status == "ready" {
            engines_ready += 1;
        } else if status == "missing_executable" {
            engines_missing += 1;
        }

        rows.push(SetupCliEngineRecord {
            engine_id: engine.engine_id.clone(),
            display_name: engine.display_name.clone(),
            kind: format!("{:?}", engine.kind).to_ascii_lowercase(),
            enabled: cli_engine_enabled_state(&engine.engine_id, engine.enabled, &db)?,
            executable: engine.executable.clone(),
            executable_available,
            validation_level,
            version,
            status: status.clone(),
            probe_command_template: format!("{} --version", engine.executable),
            validation_command_template: format!("{} --version (probe_only validation)", engine.executable),
            prompt_validation_command_template: format!(
                "Run a prompt validation manually for {} after probe passes.",
                engine.engine_id
            ),
            setup_hint: cli_engine_setup_hint(&status, &engine.executable),
            warnings: sanitize_warnings(registry.warnings().to_vec()),
        });
    }

    Ok(SetupCliEnginesSnapshot {
        engines: rows,
        summary: SetupCliEnginesSummary {
            engines_ready,
            engines_missing,
            actions_required: engines_missing,
        },
    })
}

fn open_db() -> Result<Database, String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("cortex.db");
    let db = Database::open(&path).map_err(|e| e.to_string())?;
    db.migrate().map_err(|e| e.to_string())?;
    Ok(db)
}

fn browser_setting(db: &Database, key: &str, value: Option<&str>) -> Result<(), String> {
    if let Some(current) = value {
        let updated_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string());
        db.conn()
            .execute(
                "INSERT OR REPLACE INTO browser_settings(key,value,updated_at) VALUES(?,?,?)",
                [key, current, updated_at.as_str()],
            )
            .map_err(|e| e.to_string())?;
    } else {
        db.conn()
            .execute("DELETE FROM browser_settings WHERE key=?", [key])
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn browser_setting_value(db: &Database, key: &str) -> Result<Option<String>, String> {
    let mut statement = db
        .conn()
        .prepare("SELECT value FROM browser_settings WHERE key=?")
        .map_err(|e| e.to_string())?;
    let mut rows = statement.query([key]).map_err(|e| e.to_string())?;

    match rows.next().map_err(|e| e.to_string())? {
        Some(row) => row.get::<_, String>(0).map(Some).map_err(|e| e.to_string()),
        None => Ok(None),
    }
}

pub fn list_provider_models_impl() -> Result<ProviderModelsSnapshot, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let db = open_db()?;
    let mut providers = Vec::new();

    for provider in configs {
        hydrate_provider_env_from_vault(&provider, &db)?;
        let provider_id = provider.provider_id.to_string();
        let (key_present, _) = provider_api_key_state(&provider, Some(&db))?;
        let selected_model = browser_setting_value(&db, &format!("model.{}.selected", provider_id))?;
        let auto_model_enabled = browser_setting_value(&db, &format!("model.{}.auto", provider_id))?
            .map(|value| value.parse::<bool>().unwrap_or(true))
            .unwrap_or(true);
        let (recommended_model, recommendation_reason) = recommended_provider_model(&provider);

        providers.push(ProviderModelRecord {
            provider_id: provider_id.clone(),
            display_name: provider.display_name,
            key_present,
            models: provider
                .models
                .into_iter()
                .map(|model| ProviderModelOption {
                    model_id: model.model_id.to_string(),
                    supports_tools: model.supports_tools,
                    class_name: format!("{:?}", model.class),
                    tags: model.tags,
                })
                .collect(),
            selected_model,
            auto_model_enabled,
            recommended_model,
            recommendation_reason,
        });
    }

    Ok(ProviderModelsSnapshot { providers })
}

pub fn set_provider_selected_model_impl(
    provider_id: String,
    model_id: Option<String>,
) -> Result<ProviderModelMutation, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let provider = configs
        .iter()
        .find(|provider| provider.provider_id.to_string() == provider_id)
        .ok_or_else(|| format!("unknown provider_id: {provider_id}"))?;

    if let Some(model) = model_id.as_deref() {
        let exists = provider
            .models
            .iter()
            .any(|candidate| candidate.model_id.to_string() == model);
        if !exists {
            return Err(format!("unknown model_id '{model}' for provider {provider_id}"));
        }
    }

    let db = open_db()?;
    browser_setting(
        &db,
        &format!("model.{}.selected", provider_id),
        model_id.as_deref(),
    )?;

    Ok(ProviderModelMutation {
        provider_id,
        selected_model: model_id,
        auto_model_enabled: None,
    })
}

pub fn set_provider_auto_model_impl(
    provider_id: String,
    enabled: bool,
) -> Result<ProviderModelMutation, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    if !configs
        .iter()
        .any(|provider| provider.provider_id.to_string() == provider_id)
    {
        return Err(format!("unknown provider_id: {provider_id}"));
    }

    let db = open_db()?;
    browser_setting(
        &db,
        &format!("model.{}.auto", provider_id),
        Some(&enabled.to_string()),
    )?;

    Ok(ProviderModelMutation {
        provider_id,
        selected_model: None,
        auto_model_enabled: Some(enabled),
    })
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

pub fn set_provider_api_key_impl(
    provider_id: String,
    api_key: String,
) -> Result<ProviderSecretMutation, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let provider = configs
        .iter()
        .find(|provider| provider.provider_id.to_string() == provider_id)
        .ok_or_else(|| format!("unknown provider_id: {provider_id}"))?;

    if provider.api_key_env.is_none() {
        return Err(format!("provider {provider_id} does not require an API key"));
    }

    let normalized = api_key.trim();
    if normalized.is_empty() {
        return Err("api_key cannot be empty".to_string());
    }

    let encrypted = encrypt_secret_value(normalized)?;
    let db = open_db()?;
    browser_setting(
        &db,
        &provider_secret_setting_key(&provider_id),
        Some(&encrypted),
    )?;
    hydrate_provider_env_from_vault(provider, &db)?;

    Ok(ProviderSecretMutation {
        provider_id,
        stored: true,
    })
}

pub fn delete_provider_api_key_impl(provider_id: String) -> Result<ProviderSecretMutation, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    let provider = configs
        .iter()
        .find(|provider| provider.provider_id.to_string() == provider_id)
        .ok_or_else(|| format!("unknown provider_id: {provider_id}"))?;

    let db = open_db()?;
    browser_setting(&db, &provider_secret_setting_key(&provider_id), None)?;
    clear_hydrated_provider_env(provider);

    Ok(ProviderSecretMutation {
        provider_id,
        stored: false,
    })
}

pub fn upsert_provider_definition_impl(
    definition: ManagedProviderDefinition,
) -> Result<ProviderDefinitionMutation, String> {
    let db = open_db()?;
    let provider = shared_upsert_custom_provider_definition(&db, &provider_config_path(), definition)?;
    Ok(ProviderDefinitionMutation {
        provider_id: provider.provider_id.to_string(),
        deleted: false,
    })
}

pub fn delete_provider_definition_impl(
    provider_id: String,
) -> Result<ProviderDefinitionMutation, String> {
    let db = open_db()?;
    let removed = shared_delete_custom_provider_definition(&db, &provider_id)?
        .ok_or_else(|| format!("unknown custom provider_id: {provider_id}"))?;
    clear_hydrated_provider_env(&removed);
    Ok(ProviderDefinitionMutation {
        provider_id,
        deleted: true,
    })
}

pub fn set_provider_enabled_impl(
    provider_id: String,
    enabled: bool,
) -> Result<ProviderEnabledMutation, String> {
    let configs = load_provider_configs(&provider_config_path())?;
    if !configs
        .iter()
        .any(|provider| provider.provider_id.to_string() == provider_id)
    {
        return Err(format!("unknown provider_id: {provider_id}"));
    }

    let db = open_db()?;
    browser_setting(
        &db,
        &provider_enabled_setting_key(&provider_id),
        Some(&enabled.to_string()),
    )?;

    Ok(ProviderEnabledMutation { provider_id, enabled })
}

pub fn set_cli_engine_enabled_impl(
    engine_id: String,
    enabled: bool,
) -> Result<CliEngineEnabledMutation, String> {
    let db = open_db()?;
    let config_path = cli_engine_config_path();
    let content = fs::read_to_string(&config_path).map_err(|error| error.to_string())?;
    let mut configs = serde_json::from_str::<Vec<CliEngineConfig>>(&content)
        .map_err(|error| error.to_string())?;

    for config in &mut configs {
        config.enabled = cli_engine_enabled_state(&config.engine_id, config.enabled, &db)?;
    }

    let target = configs
        .iter_mut()
        .find(|engine| engine.engine_id == engine_id)
        .ok_or_else(|| format!("unknown engine_id: {engine_id}"))?;
    target.enabled = enabled;

    let mut validation_registry = CliEngineRegistry::new();
    validation_registry
        .load_configs(configs)
        .map_err(|error| error.to_string())?;

    browser_setting(
        &db,
        &cli_engine_enabled_setting_key(&engine_id),
        Some(&enabled.to_string()),
    )?;

    Ok(CliEngineEnabledMutation { engine_id, enabled })
}

pub fn list_dynamic_tools_impl() -> Result<Vec<DynamicToolRecord>, String> {
    let db = open_db()?;
    let tools = dynamic_tool_catalog(&db)?
        .into_iter()
        .map(|tool| {
            let enabled = dynamic_tool_enabled_from_db(&db, &tool.tool_id, tool.enabled_by_default)?;
            let mcp_exposed = enabled && tool.safety_level == "readonly";
            Ok(DynamicToolRecord {
                tool_id: tool.tool_id,
                display_name: tool.display_name,
                description: tool.description,
                category: tool.category,
                safety_level: tool.safety_level,
                enabled_by_default: tool.enabled_by_default,
                enabled,
                mcp_exposed,
                management_origin: tool.management_origin,
                delegate_tool_id: tool.delegate_tool_id,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(tools)
}

pub fn set_dynamic_tool_enabled_impl(
    tool_id: String,
    enabled: bool,
) -> Result<DynamicToolMutation, String> {
    let db = open_db()?;
    let exists = dynamic_tool_catalog(&db)?.iter().any(|tool| tool.tool_id == tool_id);
    if !exists {
        return Err(format!("unknown tool_id: {tool_id}"));
    }
    browser_setting(
        &db,
        &dynamic_tool_enabled_setting_key(&tool_id),
        Some(&enabled.to_string()),
    )?;

    Ok(DynamicToolMutation { tool_id, enabled })
}

pub fn upsert_dynamic_tool_definition_impl(
    definition: ManagedDynamicToolDefinition,
) -> Result<DynamicToolDefinitionMutation, String> {
    let builtin = default_dynamic_tool_catalog();
    if builtin.iter().any(|tool| tool.tool_id == definition.tool_id) {
        return Err("tool_id conflicts with a built-in dynamic tool".to_string());
    }
    if !builtin
        .iter()
        .any(|tool| tool.tool_id == definition.delegate_tool_id)
    {
        return Err("unknown delegate_tool_id".to_string());
    }

    let db = open_db()?;
    let saved = shared_upsert_custom_dynamic_tool_definition(&db, definition)?;
    Ok(DynamicToolDefinitionMutation {
        tool_id: saved.tool_id,
        deleted: false,
    })
}

pub fn delete_dynamic_tool_definition_impl(
    tool_id: String,
) -> Result<DynamicToolDefinitionMutation, String> {
    let db = open_db()?;
    shared_delete_custom_dynamic_tool_definition(&db, &tool_id)?
        .ok_or_else(|| format!("unknown custom tool_id: {tool_id}"))?;
    Ok(DynamicToolDefinitionMutation {
        tool_id,
        deleted: true,
    })
}

fn default_mcp_resource_entries(registry: &CliEngineRegistry) -> Vec<McpResourceSetting> {
    let mut resources = vec![
        McpResourceSetting {
            resource_uri: "cortex://capabilities/local-readonly-tools".to_string(),
            label: "Local readonly tools".to_string(),
            enabled: true,
        },
        McpResourceSetting {
            resource_uri: "cortex://tools/capabilities".to_string(),
            label: "Tool capabilities".to_string(),
            enabled: true,
        },
        McpResourceSetting {
            resource_uri: "cortex://tools/audit/recent".to_string(),
            label: "Tool audit recent".to_string(),
            enabled: true,
        },
        McpResourceSetting {
            resource_uri: "cortex://cli-engines/configured".to_string(),
            label: "Configured CLI engines".to_string(),
            enabled: true,
        },
        McpResourceSetting {
            resource_uri: "cortex://cli-engines/audit/recent".to_string(),
            label: "CLI engine audit recent".to_string(),
            enabled: true,
        },
        McpResourceSetting {
            resource_uri: "cortex://cli-engines/validation/recent".to_string(),
            label: "CLI engine validation recent".to_string(),
            enabled: true,
        },
    ];

    for engine in registry.list() {
        resources.push(McpResourceSetting {
            resource_uri: format!("cortex://cli-engines/audit/{}", engine.engine_id),
            label: format!("Audit {}", engine.display_name),
            enabled: true,
        });
        resources.push(McpResourceSetting {
            resource_uri: format!("cortex://cli-engines/validation/{}", engine.engine_id),
            label: format!("Validation {}", engine.display_name),
            enabled: true,
        });
    }

    resources.sort_by(|left, right| left.resource_uri.cmp(&right.resource_uri));
    resources.dedup_by(|left, right| left.resource_uri == right.resource_uri);
    resources
}

pub fn list_mcp_resource_settings_impl() -> Result<Vec<McpResourceSetting>, String> {
    let db = open_db()?;
    let registry = load_cli_registry(&cli_engine_config_path())?;
    let mut resources = default_mcp_resource_entries(&registry);
    for resource in &mut resources {
        let key = mcp_resource_setting_key(&resource.resource_uri);
        let override_value = browser_setting_value(&db, &key)?;
        if let Some(raw) = override_value {
            resource.enabled = raw.parse::<bool>().unwrap_or(true);
        }
    }
    Ok(resources)
}

pub fn set_mcp_resource_enabled_impl(
    resource_uri: String,
    enabled: bool,
) -> Result<McpResourceMutation, String> {
    let resources = list_mcp_resource_settings_impl()?;
    if !resources.iter().any(|resource| resource.resource_uri == resource_uri) {
        return Err(format!("unknown MCP resource: {resource_uri}"));
    }

    let db = open_db()?;
    browser_setting(
        &db,
        &mcp_resource_setting_key(&resource_uri),
        Some(&enabled.to_string()),
    )?;

    Ok(McpResourceMutation {
        resource_uri,
        enabled,
    })
}

pub fn mcp_resources_impl() -> Result<Vec<String>, String> {
    Ok(list_mcp_resource_settings_impl()?
        .into_iter()
        .filter(|resource| resource.enabled)
        .map(|resource| resource.resource_uri)
        .collect())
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
    use std::{collections::HashMap, path::Path, sync::{Mutex, OnceLock}};

    use cortex_core::types::{LimitConfig, ModelConfig, ModelId, ProviderClass, ProviderKind};
    use serde_json::Value;
    use tempfile::tempdir;

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn write_test_provider_config(path: &Path) {
        fs::write(
            path,
            serde_json::json!([
                {
                    "provider_id": "test_provider",
                    "kind": "open_ai_compatible",
                    "class": "free_cloud",
                    "display_name": "Test Provider",
                    "base_url": "https://example.invalid/v1",
                    "api_key_env": "TEST_PROVIDER_KEY",
                    "models": [
                        {
                            "model_id": "test-model-tools",
                            "kind": "open_ai_compatible",
                            "class": "free_cloud",
                            "supports_tools": true,
                            "tags": ["test"],
                            "limits": {},
                            "metadata": {}
                        },
                        {
                            "model_id": "test-model-text",
                            "kind": "open_ai_compatible",
                            "class": "free_cloud",
                            "supports_tools": false,
                            "tags": ["test"],
                            "limits": {},
                            "metadata": {}
                        }
                    ],
                    "limits": {},
                    "privacy_tags": [],
                    "enabled": true,
                    "user_configurable": true,
                    "free_first": true,
                    "requires_api_key": true,
                    "safe_for_alpha_probe": true,
                    "probe_model": "test-model-tools",
                    "metadata": {}
                }
            ])
            .to_string(),
        )
        .expect("write provider config");
    }

    fn write_test_cli_engine_config(path: &Path) {
        fs::write(
            path,
            serde_json::json!([
                {
                    "engine_id": "test_cli_engine",
                    "kind": "custom",
                    "display_name": "Test CLI Engine",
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
        .expect("write cli engine config");
    }

    fn with_test_management_env<T>(run: impl FnOnce() -> T) -> T {
        let _guard = env_lock().lock().expect("env lock");
        let dir = tempdir().expect("tempdir");
        let provider_path = dir.path().join("providers.json");
        let cli_path = dir.path().join("cli-engines.json");
        let data_dir = dir.path().join("data");
        write_test_provider_config(&provider_path);
        write_test_cli_engine_config(&cli_path);

        let prev_data_dir = std::env::var_os("CORTEX_DATA_DIR");
        let prev_provider_path = std::env::var_os("CORTEX_CONFIG_PATH");
        let prev_cli_path = std::env::var_os("CORTEX_CLI_ENGINE_CONFIG_PATH");
        let prev_provider_key = std::env::var_os("TEST_PROVIDER_KEY");

        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", &data_dir);
            std::env::set_var("CORTEX_CONFIG_PATH", &provider_path);
            std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", &cli_path);
            std::env::remove_var("TEST_PROVIDER_KEY");
        }

        let result = run();

        unsafe {
            if let Some(value) = prev_data_dir {
                std::env::set_var("CORTEX_DATA_DIR", value);
            } else {
                std::env::remove_var("CORTEX_DATA_DIR");
            }

            if let Some(value) = prev_provider_path {
                std::env::set_var("CORTEX_CONFIG_PATH", value);
            } else {
                std::env::remove_var("CORTEX_CONFIG_PATH");
            }

            if let Some(value) = prev_cli_path {
                std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", value);
            } else {
                std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH");
            }

            if let Some(value) = prev_provider_key {
                std::env::set_var("TEST_PROVIDER_KEY", value);
            } else {
                std::env::remove_var("TEST_PROVIDER_KEY");
            }
        }

        result
    }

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
    fn test_resolve_relative_path_from_roots_finds_repo_style_config() {
        let dir = tempdir().expect("tempdir");
        let config_dir = dir.path().join("config");
        fs::create_dir_all(&config_dir).expect("mkdir config");

        let providers = config_dir.join("default-providers.json");
        fs::write(&providers, "[]").expect("write providers");

        let resolved = resolve_relative_path_from_roots(
            "config/default-providers.json",
            &[dir.path().to_path_buf()],
        )
        .expect("resolved repo config path");

        assert_eq!(resolved, providers);
    }

    #[test]
    fn test_recommended_provider_model_prefers_probe_model_then_tool_model() {
        let provider_with_probe = ProviderConfig {
            probe_model: Some("probe-model".to_string()),
            models: vec![],
            ..ProviderConfig::default()
        };
        let provider_with_tools = ProviderConfig {
            models: vec![
                ModelConfig {
                    model_id: ModelId::new("text-only"),
                    kind: ProviderKind::Mock,
                    class: ProviderClass::default(),
                    limits: LimitConfig::default(),
                    supports_tools: false,
                    tags: vec![],
                    metadata: HashMap::new(),
                },
                ModelConfig {
                    model_id: ModelId::new("tool-ready"),
                    kind: ProviderKind::Mock,
                    class: ProviderClass::default(),
                    limits: LimitConfig::default(),
                    supports_tools: true,
                    tags: vec![],
                    metadata: HashMap::new(),
                },
            ],
            ..ProviderConfig::default()
        };

        let (probe_model, _) = recommended_provider_model(&provider_with_probe);
        let (tool_model, _) = recommended_provider_model(&provider_with_tools);

        assert_eq!(probe_model.as_deref(), Some("probe-model"));
        assert_eq!(tool_model.as_deref(), Some("tool-ready"));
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

    #[test]
    fn test_management_mutations_survive_snapshot_reload() {
        with_test_management_env(|| {
            set_provider_api_key_impl("test_provider".to_string(), "sk-test-123".to_string())
                .expect("save provider key");
            set_provider_selected_model_impl(
                "test_provider".to_string(),
                Some("test-model-text".to_string()),
            )
            .expect("set selected model");
            set_provider_auto_model_impl("test_provider".to_string(), false)
                .expect("disable auto model");
            set_provider_enabled_impl("test_provider".to_string(), false)
                .expect("disable provider");
            set_cli_engine_enabled_impl("test_cli_engine".to_string(), true)
                .expect("enable cli engine");
            set_dynamic_tool_enabled_impl("project.files.read".to_string(), false)
                .expect("disable dynamic tool");
            set_mcp_resource_enabled_impl(
                "cortex://cli-engines/configured".to_string(),
                false,
            )
            .expect("disable mcp resource");

            let providers = list_providers_impl().expect("list providers after mutation");
            let provider = providers
                .iter()
                .find(|row| row.provider_id == "test_provider")
                .expect("provider row");
            assert!(!provider.enabled);
            assert!(provider.api_key_present);

            let setup = list_setup_providers_impl().expect("list setup providers after mutation");
            let setup_provider = setup
                .providers
                .iter()
                .find(|row| row.provider_id == "test_provider")
                .expect("setup provider row");
            assert_eq!(setup_provider.api_key_source.as_str(), "vault");

            let models = list_provider_models_impl().expect("list provider models after mutation");
            let model_provider = models
                .providers
                .iter()
                .find(|row| row.provider_id == "test_provider")
                .expect("model provider row");
            assert_eq!(model_provider.selected_model.as_deref(), Some("test-model-text"));
            assert!(!model_provider.auto_model_enabled);

            let engines = list_cli_engines_impl().expect("list cli engines after mutation");
            let engine = engines
                .iter()
                .find(|row| row.engine_id == "test_cli_engine")
                .expect("engine row");
            assert!(engine.enabled);

            let tools = list_dynamic_tools_impl().expect("list dynamic tools after mutation");
            let tool = tools
                .iter()
                .find(|row| row.tool_id == "project.files.read")
                .expect("dynamic tool row");
            assert!(!tool.enabled);

            let resources = list_mcp_resource_settings_impl()
                .expect("list mcp resource settings after mutation");
            let resource = resources
                .iter()
                .find(|row| row.resource_uri == "cortex://cli-engines/configured")
                .expect("mcp resource row");
            assert!(!resource.enabled);

            export_setup_diagnostics_impl(25).expect("export diagnostics after mutation");

            delete_provider_api_key_impl("test_provider".to_string())
                .expect("delete provider key");
            let setup_after_delete =
                list_setup_providers_impl().expect("list setup providers after delete");
            let provider_after_delete = setup_after_delete
                .providers
                .iter()
                .find(|row| row.provider_id == "test_provider")
                .expect("setup provider row after delete");
            assert!(!provider_after_delete.api_key_present);
        });
    }

    #[test]
    fn test_dynamic_tool_definition_mutations_survive_snapshot_reload() {
        with_test_management_env(|| {
            let tool_id = "custom.read.alias".to_string();

            upsert_dynamic_tool_definition_impl(ManagedDynamicToolDefinition {
                tool_id: tool_id.clone(),
                display_name: "Custom Read Alias".to_string(),
                description: "Alias around the read tool".to_string(),
                category: "custom_readonly".to_string(),
                delegate_tool_id: "project.files.read".to_string(),
                enabled_by_default: false,
            })
            .expect("create custom tool");

            let created_tools = list_dynamic_tools_impl().expect("list tools after create");
            let created_tool = created_tools
                .iter()
                .find(|row| row.tool_id == tool_id)
                .expect("custom tool row after create");
            assert_eq!(created_tool.management_origin, CUSTOM_PROVIDER_ORIGIN);
            assert_eq!(created_tool.delegate_tool_id, "project.files.read");
            assert!(!created_tool.enabled);

            set_dynamic_tool_enabled_impl(tool_id.clone(), true).expect("enable custom tool");

            let enabled_tools = list_dynamic_tools_impl().expect("list tools after enable");
            let enabled_tool = enabled_tools
                .iter()
                .find(|row| row.tool_id == tool_id)
                .expect("custom tool row after enable");
            assert!(enabled_tool.enabled);
            assert!(enabled_tool.mcp_exposed);

            upsert_dynamic_tool_definition_impl(ManagedDynamicToolDefinition {
                tool_id: tool_id.clone(),
                display_name: "Custom Search Alias".to_string(),
                description: "Alias around the search tool".to_string(),
                category: "custom_search".to_string(),
                delegate_tool_id: "project.search_text".to_string(),
                enabled_by_default: true,
            })
            .expect("update custom tool");

            let updated_tools = list_dynamic_tools_impl().expect("list tools after update");
            let updated_tool = updated_tools
                .iter()
                .find(|row| row.tool_id == tool_id)
                .expect("custom tool row after update");
            assert_eq!(updated_tool.display_name, "Custom Search Alias");
            assert_eq!(updated_tool.delegate_tool_id, "project.search_text");

            delete_dynamic_tool_definition_impl(tool_id.clone()).expect("delete custom tool");

            let deleted_tools = list_dynamic_tools_impl().expect("list tools after delete");
            assert!(deleted_tools.iter().all(|row| row.tool_id != tool_id));
        });
    }
}
