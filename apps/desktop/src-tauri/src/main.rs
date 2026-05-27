#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod security;
mod setup_status;
mod snippets;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_system_status,
            commands::get_config_status,
            commands::list_providers,
            commands::list_cli_engines,
            commands::list_setup_providers,
            commands::list_setup_cli_engines,
            commands::list_provider_models,
            commands::set_provider_selected_model,
            commands::set_provider_auto_model,
            commands::get_cli_engine_validations,
            commands::list_mcp_resources,
            commands::list_mcp_resource_settings,
            commands::set_mcp_resource_enabled,
            commands::set_provider_api_key,
            commands::upsert_provider_definition,
            commands::delete_provider_definition,
            commands::delete_provider_api_key,
            commands::set_provider_enabled,
            commands::set_cli_engine_enabled,
            commands::list_dynamic_tools,
            commands::set_dynamic_tool_enabled,
            commands::upsert_dynamic_tool_definition,
            commands::delete_dynamic_tool_definition,
            commands::generate_mcp_config_snippet,
            commands::validate_config,
            commands::probe_cli_engines,
            commands::refresh_validation_report,
            commands::export_setup_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running cortex desktop wizard");
}
