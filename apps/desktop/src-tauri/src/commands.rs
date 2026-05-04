use crate::{
    setup_status::{
        cli_engine_validations_impl,
        config_status_impl,
        list_cli_engines_impl,
        list_providers_impl,
        mcp_resources_impl,
        probe_cli_engines_impl,
        system_status_impl,
        export_setup_diagnostics_impl,
        CliEngineProbeSummary,
        CliEngineSummary,
        CliEngineValidationSummary,
        ConfigStatus,
        ProviderSummary,
        SystemStatus,
    },
    snippets::{mcp_snippet_impl, McpConfigSnippet},
};

#[tauri::command]
pub fn get_system_status() -> Result<SystemStatus, String> {
    Ok(system_status_impl())
}

#[tauri::command]
pub fn get_config_status() -> Result<ConfigStatus, String> {
    config_status_impl()
}

#[tauri::command]
pub fn list_providers() -> Result<Vec<ProviderSummary>, String> {
    list_providers_impl()
}

#[tauri::command]
pub fn list_cli_engines() -> Result<Vec<CliEngineSummary>, String> {
    list_cli_engines_impl()
}

#[tauri::command]
pub fn get_cli_engine_validations(limit: Option<usize>) -> Result<Vec<CliEngineValidationSummary>, String> {
    cli_engine_validations_impl(limit.unwrap_or(25))
}

#[tauri::command]
pub fn list_mcp_resources() -> Result<Vec<String>, String> {
    mcp_resources_impl()
}

#[tauri::command]
pub fn generate_mcp_config_snippet(
    client: Option<String>,
    mcp_path: Option<String>,
) -> Result<McpConfigSnippet, String> {
    mcp_snippet_impl(client, mcp_path)
}

#[tauri::command]
pub fn validate_config() -> Result<ConfigStatus, String> {
    config_status_impl()
}

#[tauri::command]
pub fn probe_cli_engines() -> Result<Vec<CliEngineProbeSummary>, String> {
    probe_cli_engines_impl()
}

#[tauri::command]
pub fn refresh_validation_report(limit: Option<usize>) -> Result<Vec<CliEngineValidationSummary>, String> {
    cli_engine_validations_impl(limit.unwrap_or(25))
}

#[tauri::command]
pub fn export_setup_diagnostics(limit: Option<usize>) -> Result<serde_json::Value, String> {
    export_setup_diagnostics_impl(limit.unwrap_or(25))
}
