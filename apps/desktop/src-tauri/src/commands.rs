use crate::{
    setup_status::{
        delete_provider_api_key_impl,
        delete_dynamic_tool_definition_impl,
        delete_provider_definition_impl,
        cli_engine_validations_impl,
        config_status_impl,
        export_setup_diagnostics_impl,
        list_cli_engines_impl,
        list_dynamic_tools_impl,
        list_mcp_resource_settings_impl,
        list_provider_models_impl,
        list_providers_impl,
        list_setup_cli_engines_impl,
        list_setup_providers_impl,
        mcp_resources_impl,
        probe_cli_engines_impl,
        set_cli_engine_enabled_impl,
        set_dynamic_tool_enabled_impl,
        set_mcp_resource_enabled_impl,
        set_provider_api_key_impl,
        set_provider_auto_model_impl,
        set_provider_enabled_impl,
        set_provider_selected_model_impl,
        system_status_impl,
        upsert_dynamic_tool_definition_impl,
        upsert_provider_definition_impl,
        CliEngineEnabledMutation,
        CliEngineProbeSummary,
        CliEngineSummary,
        CliEngineValidationSummary,
        ConfigStatus,
        DynamicToolDefinitionMutation,
        DynamicToolRecord,
        DynamicToolMutation,
        McpResourceMutation,
        McpResourceSetting,
        ProviderDefinitionMutation,
        ProviderEnabledMutation,
        ProviderModelMutation,
        ProviderModelsSnapshot,
        ProviderSecretMutation,
        ProviderSummary,
        SetupCliEnginesSnapshot,
        SetupProvidersSnapshot,
        SystemStatus,
    },
    snippets::{mcp_snippet_impl, McpConfigSnippet},
};
use cortex_storage::config_store::{ManagedDynamicToolDefinition, ManagedProviderDefinition};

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
pub fn list_setup_providers() -> Result<SetupProvidersSnapshot, String> {
    list_setup_providers_impl()
}

#[tauri::command]
pub fn list_setup_cli_engines() -> Result<SetupCliEnginesSnapshot, String> {
    list_setup_cli_engines_impl()
}

#[tauri::command]
pub fn list_provider_models() -> Result<ProviderModelsSnapshot, String> {
    list_provider_models_impl()
}

#[tauri::command]
pub fn set_provider_selected_model(
    provider_id: String,
    model_id: Option<String>,
) -> Result<ProviderModelMutation, String> {
    set_provider_selected_model_impl(provider_id, model_id)
}

#[tauri::command]
pub fn set_provider_auto_model(
    provider_id: String,
    enabled: bool,
) -> Result<ProviderModelMutation, String> {
    set_provider_auto_model_impl(provider_id, enabled)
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
pub fn list_mcp_resource_settings() -> Result<Vec<McpResourceSetting>, String> {
    list_mcp_resource_settings_impl()
}

#[tauri::command]
pub fn set_mcp_resource_enabled(resource_uri: String, enabled: bool) -> Result<McpResourceMutation, String> {
    set_mcp_resource_enabled_impl(resource_uri, enabled)
}

#[tauri::command]
pub fn set_provider_api_key(provider_id: String, api_key: String) -> Result<ProviderSecretMutation, String> {
    set_provider_api_key_impl(provider_id, api_key)
}

#[tauri::command]
pub fn upsert_provider_definition(
    definition: ManagedProviderDefinition,
) -> Result<ProviderDefinitionMutation, String> {
    upsert_provider_definition_impl(definition)
}

#[tauri::command]
pub fn delete_provider_definition(
    provider_id: String,
) -> Result<ProviderDefinitionMutation, String> {
    delete_provider_definition_impl(provider_id)
}

#[tauri::command]
pub fn delete_provider_api_key(provider_id: String) -> Result<ProviderSecretMutation, String> {
    delete_provider_api_key_impl(provider_id)
}

#[tauri::command]
pub fn set_provider_enabled(provider_id: String, enabled: bool) -> Result<ProviderEnabledMutation, String> {
    set_provider_enabled_impl(provider_id, enabled)
}

#[tauri::command]
pub fn set_cli_engine_enabled(engine_id: String, enabled: bool) -> Result<CliEngineEnabledMutation, String> {
    set_cli_engine_enabled_impl(engine_id, enabled)
}

#[tauri::command]
pub fn list_dynamic_tools() -> Result<Vec<DynamicToolRecord>, String> {
    list_dynamic_tools_impl()
}

#[tauri::command]
pub fn set_dynamic_tool_enabled(tool_id: String, enabled: bool) -> Result<DynamicToolMutation, String> {
    set_dynamic_tool_enabled_impl(tool_id, enabled)
}

#[tauri::command]
pub fn upsert_dynamic_tool_definition(
    definition: ManagedDynamicToolDefinition,
) -> Result<DynamicToolDefinitionMutation, String> {
    upsert_dynamic_tool_definition_impl(definition)
}

#[tauri::command]
pub fn delete_dynamic_tool_definition(
    tool_id: String,
) -> Result<DynamicToolDefinitionMutation, String> {
    delete_dynamic_tool_definition_impl(tool_id)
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
