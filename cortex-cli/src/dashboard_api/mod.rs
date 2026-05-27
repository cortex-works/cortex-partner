use std::path::PathBuf;

use axum::{
    Router,
    routing::{delete, get, post},
};

mod handlers;
mod matchmaker;
mod real_execution;
mod response;
mod routes;
mod security;
mod state;

pub use routes::route_lines;
pub use security::validate_bind_host;
pub use state::DashboardState;

use handlers::{
    delete_dynamic_tool_definition, delete_models_selected, delete_provider_definition,
    delete_provider_secret, get_alpha_demo_data_status, get_alpha_report, get_alpha_status,
    get_arena_runs, get_benchmark_compare, get_benchmark_partners, get_cache_status,
    get_cli_engine_validations, get_cli_engines, get_config_status, get_context_query,
    get_council_plans, get_dashboard_asset, get_dashboard_root, get_dynamic_tools,
    get_executions_attempts, get_executions_budget, get_executions_dashboard_policy,
    get_executions_detail, get_executions_policy, get_executions_recent, get_executions_report,
    get_matchmaker_plan, get_matchmaker_plans, get_mcp_resources, get_models,
    get_partner_auto_select, get_partner_budget, get_partner_hybrid_plan, get_partner_parity,
    get_partner_plan, get_partner_route, get_partner_token_report, get_partners, get_providers,
    get_setup_cli_engines, get_setup_providers, get_snapshot_read, get_snapshot_recent,
    get_snapshot_status, get_status, get_tools, not_found, post_alpha_clear_demo_data,
    post_alpha_demo_flow_create_plan, post_alpha_demo_flow_execute_mock,
    post_alpha_demo_flow_preview, post_alpha_seed_demo_data, post_benchmark_recommend,
    post_cache_refresh, post_cli_engine_enabled, post_cli_engine_probe, post_config_validate,
    post_context_ingest, post_dynamic_tool_definition, post_dynamic_tools_enabled,
    post_executions_dashboard_dry_run, post_executions_dashboard_real, post_matchmaker_create_plan,
    post_matchmaker_plan, post_matchmaker_plan_cancel, post_matchmaker_plan_execute,
    post_mcp_resource_enabled, post_models_auto, post_models_refresh, post_models_selected,
    post_provider_definition, post_provider_enabled, post_provider_secret,
    post_setup_cache_refresh, post_setup_cli_probe, post_setup_config_validate,
};
use security::cors_layer;

#[cfg(test)]
use routes::registered_routes;

pub const DEFAULT_DASHBOARD_HOST: &str = "127.0.0.1";
pub const DEFAULT_DASHBOARD_PORT: u16 = 8787;

pub async fn serve_dashboard(
    db_path: PathBuf,
    host: String,
    port: u16,
    allow_lan: bool,
) -> anyhow::Result<()> {
    validate_bind_host(&host, allow_lan)?;

    let state = DashboardState::try_new(db_path, allow_lan)?;
    let app = build_router(state);

    let bind_addr = format!("{}:{}", host, port);
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;

    println!("Dashboard API listening on http://{}:{}", host, port);
    println!("  Open browser: http://{}:{}", host, port);
    println!(
        "  Alpha Demo:   http://{}:{}  (scroll to Alpha Demo Panel)",
        host, port
    );
    println!("  Alpha status: cortex alpha status");
    println!("  Alpha report: cortex alpha report");
    println!("  Seed data:    cortex alpha seed-demo-data");
    println!("  Mode:         mock only — no real provider calls");
    println!("  Press Ctrl+C to stop");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

pub fn build_router(state: DashboardState) -> Router {
    Router::new()
        .route("/", get(get_dashboard_root))
        .route("/assets/{*path}", get(get_dashboard_asset))
        .route("/api/status", get(get_status))
        .route("/api/config/status", get(get_config_status))
        .route("/api/providers", get(get_providers))
        .route("/api/providers", post(post_provider_definition))
        .route(
            "/api/providers/{provider_id}",
            delete(delete_provider_definition),
        )
        .route(
            "/api/providers/{provider_id}/enabled",
            post(post_provider_enabled),
        )
        .route(
            "/api/providers/{provider_id}/secret",
            post(post_provider_secret),
        )
        .route(
            "/api/providers/{provider_id}/secret",
            delete(delete_provider_secret),
        )
        .route("/api/cli-engines", get(get_cli_engines))
        .route(
            "/api/cli-engines/{engine_id}/enabled",
            post(post_cli_engine_enabled),
        )
        .route(
            "/api/cli-engines/validations",
            get(get_cli_engine_validations),
        )
        .route("/api/tools", get(get_tools))
        .route("/api/partners", get(get_partners))
        .route("/api/arena/runs", get(get_arena_runs))
        .route("/api/council/plans", get(get_council_plans))
        .route("/api/benchmarks/partners", get(get_benchmark_partners))
        .route("/api/benchmarks/compare", get(get_benchmark_compare))
        .route("/api/cache/status", get(get_cache_status))
        .route("/api/config/validate", post(post_config_validate))
        .route("/api/cli-engines/probe", post(post_cli_engine_probe))
        .route("/api/benchmarks/recommend", post(post_benchmark_recommend))
        .route("/api/matchmaker/plan", post(post_matchmaker_plan))
        .route(
            "/api/matchmaker/create-plan",
            post(post_matchmaker_create_plan),
        )
        .route("/api/matchmaker/plans", get(get_matchmaker_plans))
        .route("/api/matchmaker/plans/{plan_id}", get(get_matchmaker_plan))
        .route(
            "/api/matchmaker/plans/{plan_id}/cancel",
            post(post_matchmaker_plan_cancel),
        )
        .route(
            "/api/matchmaker/plans/{plan_id}/execute",
            post(post_matchmaker_plan_execute),
        )
        .route("/api/cache/refresh", post(post_cache_refresh))
        .route("/api/setup/providers", get(get_setup_providers))
        .route("/api/setup/cli-engines", get(get_setup_cli_engines))
        .route(
            "/api/setup/config/validate",
            post(post_setup_config_validate),
        )
        .route("/api/setup/cli-engines/probe", post(post_setup_cli_probe))
        .route("/api/setup/cache/refresh", post(post_setup_cache_refresh))
        .route("/api/alpha/status", get(get_alpha_status))
        .route("/api/alpha/report", get(get_alpha_report))
        .route(
            "/api/alpha/demo-data/status",
            get(get_alpha_demo_data_status),
        )
        .route("/api/alpha/demo-data/seed", post(post_alpha_seed_demo_data))
        .route(
            "/api/alpha/demo-data/clear",
            post(post_alpha_clear_demo_data),
        )
        .route(
            "/api/alpha/demo-flow/preview",
            post(post_alpha_demo_flow_preview),
        )
        .route(
            "/api/alpha/demo-flow/create-plan",
            post(post_alpha_demo_flow_create_plan),
        )
        .route(
            "/api/alpha/demo-flow/execute-mock",
            post(post_alpha_demo_flow_execute_mock),
        )
        .route("/api/executions/recent", get(get_executions_recent))
        .route("/api/executions/budget/today", get(get_executions_budget))
        .route("/api/executions/policy/status", get(get_executions_policy))
        .route("/api/executions/report", get(get_executions_report))
        .route("/api/executions/{request_id}", get(get_executions_detail))
        .route(
            "/api/executions/{request_id}/attempts",
            get(get_executions_attempts),
        )
        .route(
            "/api/executions/dashboard-policy",
            get(get_executions_dashboard_policy),
        )
        .route(
            "/api/executions/dashboard-dry-run",
            post(post_executions_dashboard_dry_run),
        )
        .route(
            "/api/executions/dashboard-real",
            post(post_executions_dashboard_real),
        )
        .route("/api/models", get(get_models))
        .route("/api/models/refresh", post(post_models_refresh))
        .route(
            "/api/models/{provider_id}/selected",
            post(post_models_selected),
        )
        .route(
            "/api/models/{provider_id}/selected",
            delete(delete_models_selected),
        )
        .route("/api/models/{provider_id}/auto", post(post_models_auto))
        .route("/api/tools/dynamic", get(get_dynamic_tools))
        .route("/api/tools/dynamic", post(post_dynamic_tool_definition))
        .route(
            "/api/tools/dynamic/{tool_id}",
            delete(delete_dynamic_tool_definition),
        )
        .route(
            "/api/tools/dynamic/{tool_id}/enabled",
            post(post_dynamic_tools_enabled),
        )
        .route("/api/mcp/resources", get(get_mcp_resources))
        .route(
            "/api/mcp/resources/enabled",
            post(post_mcp_resource_enabled),
        )
        .route("/api/partner/plan", get(get_partner_plan))
        .route("/api/partner/budget", get(get_partner_budget))
        .route("/api/partner/route", get(get_partner_route))
        .route("/api/context/query", get(get_context_query))
        .route("/api/context/ingest", post(post_context_ingest))
        .route("/api/partner/auto-select", get(get_partner_auto_select))
        .route("/api/partner/hybrid-plan", get(get_partner_hybrid_plan))
        .route("/api/partner/token-report", get(get_partner_token_report))
        .route("/api/partner/provider-parity", get(get_partner_parity))
        .route("/api/tools/snapshots/status", get(get_snapshot_status))
        .route("/api/tools/snapshots/recent", get(get_snapshot_recent))
        .route("/api/tools/snapshots/read", get(get_snapshot_read))
        .fallback(not_found)
        .layer(cors_layer())
        .with_state(state)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{self, Body},
        http::{HeaderValue, Method, Request, header},
    };
    use cortex_core::types::CliEngineConfig;
    use cortex_core::valve::hash_input;
    use cortex_storage::db::{
        CliEngineValidationStore, Database, MixedModePlanStore, PartnerStore,
    };
    use serde_json::json;
    use tempfile::TempDir;
    use tower::util::ServiceExt;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_env() -> std::sync::MutexGuard<'static, ()> {
        match ENV_LOCK.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn test_state(tmp_dir: &TempDir) -> DashboardState {
        let db_path = tmp_dir.path().join("test-cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        DashboardState::new(db_path, false)
    }

    fn seed_partner_profile(
        state: &DashboardState,
        partner_id: &str,
        display_name: &str,
        partner_kind: &str,
    ) {
        seed_partner_profile_with_enabled(state, partner_id, display_name, partner_kind, true);
    }

    fn seed_partner_profile_with_enabled(
        state: &DashboardState,
        partner_id: &str,
        display_name: &str,
        partner_kind: &str,
        enabled: bool,
    ) {
        let db = state.open_db().unwrap();
        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_profile(
                partner_id,
                "mock_provider",
                Some("mock-model"),
                display_name,
                partner_kind,
                "open_ai_compatible",
                "free_cloud",
                enabled,
                true,
                "[\"mock-model\"]",
                "[\"coding\",\"reasoning\"]",
                "[]",
                "{}",
            )
            .unwrap();
    }

    fn seed_partner_scorecard(
        state: &DashboardState,
        partner_id: &str,
        overall: f64,
        source: &str,
        dimensions_json: &str,
        notes: Option<&str>,
    ) {
        let db = state.open_db().unwrap();
        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_scorecard(
                partner_id,
                "coding_basic_v1",
                overall,
                Some(overall),
                Some(overall),
                Some(overall),
                Some(overall),
                notes,
                source,
                dimensions_json,
                "{}",
            )
            .unwrap();
    }

    async fn read_json_response(
        app: &Router,
        method: Method,
        path: &str,
        body_json: Option<serde_json::Value>,
    ) -> (axum::http::StatusCode, serde_json::Value) {
        let body = if let Some(payload) = body_json.clone() {
            Body::from(payload.to_string())
        } else {
            Body::empty()
        };

        let mut request = Request::builder().method(method).uri(path);
        if body_json.is_some() {
            request = request.header(header::CONTENT_TYPE, "application/json");
        }

        let response = app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        (status, value)
    }

    async fn read_text_response(
        app: &Router,
        method: Method,
        path: &str,
    ) -> (axum::http::StatusCode, Option<HeaderValue>, String) {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let content_type = response.headers().get(header::CONTENT_TYPE).cloned();
        let bytes = body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes).to_string();
        (status, content_type, text)
    }

    #[test]
    fn test_local_bind_host_rules() {
        assert!(super::security::is_local_bind_host("127.0.0.1"));
        assert!(super::security::is_local_bind_host("localhost"));
        assert!(super::security::is_local_bind_host("::1"));
        assert!(super::security::is_local_bind_host("[::1]"));
        assert!(!super::security::is_local_bind_host("0.0.0.0"));
    }

    #[test]
    fn test_non_local_bind_requires_allow_lan() {
        assert!(validate_bind_host("0.0.0.0", false).is_err());
        assert!(validate_bind_host("0.0.0.0", true).is_ok());
    }

    #[test]
    fn test_localhost_origin_predicate() {
        assert!(super::security::is_localhost_origin(
            &HeaderValue::from_static("http://localhost:3000")
        ));
        assert!(super::security::is_localhost_origin(
            &HeaderValue::from_static("http://localhost:5173")
        ));
        assert!(super::security::is_localhost_origin(
            &HeaderValue::from_static("http://127.0.0.1:5173")
        ));
        assert!(super::security::is_localhost_origin(
            &HeaderValue::from_static("http://127.0.0.1:8787")
        ));
        assert!(super::security::is_localhost_origin(
            &HeaderValue::from_static("http://[::1]:8787")
        ));
        assert!(!super::security::is_localhost_origin(
            &HeaderValue::from_static("https://evil.example")
        ));
        let invalid_origin = HeaderValue::from_bytes(b"http://\xffinvalid.example").unwrap();
        assert!(!super::security::is_localhost_origin(&invalid_origin));
        assert!(!super::security::is_localhost_origin(
            &HeaderValue::from_static("https://example.com")
        ));
    }

    #[tokio::test]
    async fn test_read_only_endpoints_return_json_and_200() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        for path in [
            "/api/status",
            "/api/config/status",
            "/api/providers",
            "/api/cli-engines",
            "/api/cli-engines/validations",
            "/api/tools",
            "/api/partners",
            "/api/arena/runs",
            "/api/council/plans",
            "/api/benchmarks/partners",
            "/api/benchmarks/compare",
            "/api/cache/status",
            "/api/setup/providers",
            "/api/setup/cli-engines",
            "/api/partner/plan?workflow=repo_summary",
            "/api/partner/budget?workflow=repo_summary",
            "/api/partner/route?workflow=repo_summary",
            "/api/context/query?project_id=default&text=project",
        ] {
            let (status, json) = read_json_response(&app, Method::GET, path, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "path {path}");
            assert!(json.is_object(), "path {path}");
            assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        }
    }

    #[tokio::test]
    async fn test_partner_readiness_endpoints_return_requested_workflow() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (_, plan) = read_json_response(
            &app,
            Method::GET,
            "/api/partner/plan?workflow=repo_summary",
            None,
        )
        .await;
        assert_eq!(plan["plan"]["workflow_id"], json!("repo_summary"));

        let (_, budget) = read_json_response(
            &app,
            Method::GET,
            "/api/partner/budget?workflow=repo_summary",
            None,
        )
        .await;
        assert_eq!(budget["budget"]["workflow_id"], json!("repo_summary"));
        assert!(budget["budget"]["budget_decision"]["used_tokens"].is_number());

        let (_, route) = read_json_response(
            &app,
            Method::GET,
            "/api/partner/route?workflow=repo_summary",
            None,
        )
        .await;
        assert_eq!(route["route"]["workflow_id"], json!("repo_summary"));
        assert!(route["route"]["tools_first"].is_boolean());
    }

    #[tokio::test]
    async fn test_partner_budget_query_guardrails_are_applied() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, budget) = read_json_response(
            &app,
            Method::GET,
            "/api/partner/budget?workflow=repo_summary&max_input_tokens=900&reserved_output_tokens=200&tool_context_budget=300&max_context_items=1&max_preview_lines=0",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(
            budget["budget"]["context_budget"]["max_input_tokens"],
            json!(900)
        );
        assert_eq!(
            budget["budget"]["context_budget"]["reserved_output_tokens"],
            json!(200)
        );
        assert_eq!(
            budget["budget"]["context_budget"]["tool_context_budget"],
            json!(300)
        );

        let items = budget["budget"]["compact_context_pack"]["items"]
            .as_array()
            .unwrap();
        assert!(items.len() <= 1);
        assert!(items.iter().all(|item| {
            item["preview_lines"]
                .as_array()
                .is_some_and(|lines| lines.is_empty())
        }));
    }

    #[tokio::test]
    async fn test_context_memory_endpoints_ingest_and_query_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, ingest) = read_json_response(
            &app,
            Method::POST,
            "/api/context/ingest",
            Some(json!({
                "workflow": "repo_summary",
                "project_id": "dashboard-proof",
                "max_context_items": 2,
                "max_preview_lines": 1,
            })),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(ingest["workflow_id"], json!("repo_summary"));
        assert_eq!(ingest["project_id"], json!("dashboard-proof"));
        assert!(ingest["stored"]["selected_capsules"].as_u64().unwrap_or(0) > 0);

        let (status, query) = read_json_response(
            &app,
            Method::GET,
            "/api/context/query?project_id=dashboard-proof&text=project&limit=3",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(query["project_id"], json!("dashboard-proof"));
        assert_eq!(query["limit"], json!(3));
        assert!(query["hit_count"].as_u64().unwrap_or(0) > 0);
        let hits = query["hits"].as_array().unwrap();
        assert!(!hits.is_empty());
        assert!(
            hits.iter()
                .all(|hit| hit["score"].as_i64().unwrap_or(0) > 0)
        );
    }

    #[tokio::test]
    async fn test_context_query_requires_text() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/context/query?project_id=default&text=",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(json["ok"], json!(false));
        assert_eq!(json["status"], json!("error"));
    }

    #[test]
    fn test_partner_token_report_returns_live_benchmark_shape() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        // Safety: test-only environment mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_CONFIG_PATH", config_path.as_os_str());
        }
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/partner/token-report",
            None,
        ));

        // Safety: test-only environment cleanup under global lock.
        unsafe {
            std::env::remove_var("CORTEX_CONFIG_PATH");
        }

        assert_eq!(status, axum::http::StatusCode::OK);
        let scenarios = json["report"]["scenarios"].as_array().unwrap();
        assert!(scenarios.len() >= 3);
        assert!(
            scenarios
                .iter()
                .any(|scenario| scenario["scenario"] == json!("repo_summary_large"))
        );
        assert!(
            scenarios
                .iter()
                .any(|scenario| scenario["scenario"] == json!("diff_triage_large"))
        );
        assert!(json["report"]["avg_input_reduction"].is_number());
        assert!(json["report"]["avg_total_reduction"].is_number());
        assert!(
            json["report"]["recommendation"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .contains("token")
        );
    }

    #[test]
    fn test_models_get_reflects_browser_setting_overrides() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        // Safety: test-only environment mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_CONFIG_PATH", config_path.as_os_str());
        }
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, selected) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/models/ollama/selected",
            Some(json!({"model_id":"qwen3.5:4b"})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(selected["selected_model"], json!("qwen3.5:4b"));

        let (status, auto) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/models/ollama/auto",
            Some(json!({"enabled":false})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(auto["auto_model_enabled"], json!(false));

        let (status, models) =
            runtime.block_on(read_json_response(&app, Method::GET, "/api/models", None));
        assert_eq!(status, axum::http::StatusCode::OK);

        let ollama = models["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!("ollama"))
            .unwrap();

        // Safety: test-only environment cleanup under global lock.
        unsafe {
            std::env::remove_var("CORTEX_CONFIG_PATH");
        }

        assert_eq!(ollama["selected_model"], json!("qwen3.5:4b"));
        assert_eq!(ollama["auto_model_enabled"], json!(false));
    }

    #[test]
    fn test_browser_management_endpoints_update_provider_engine_and_mcp_state() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        let provider_config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        let cli_config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-cli-engines.json");

        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", tmp.path());
            std::env::set_var("CORTEX_CONFIG_PATH", provider_config_path.as_os_str());
            std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", cli_config_path.as_os_str());
        }

        let app = build_router(DashboardState::new(db_path, false));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, providers_before) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let openrouter_before = providers_before["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!("openrouter"))
            .unwrap();
        let provider_next = !openrouter_before["enabled"].as_bool().unwrap_or(true);

        let (status, provider_mutation) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/providers/openrouter/enabled",
            Some(json!({"enabled": provider_next})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{provider_mutation}");
        assert_eq!(provider_mutation["enabled"], json!(provider_next));

        let (status, providers_after) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let openrouter_after = providers_after["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!("openrouter"))
            .unwrap();
        assert_eq!(openrouter_after["enabled"], json!(provider_next));

        let (status, engines_before) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/cli-engines",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let gemini_engine = engines_before["engines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|engine| engine["engine_id"] == json!("gemini_cli"))
            .unwrap();
        let engine_id = gemini_engine["engine_id"].as_str().unwrap().to_string();
        let engine_next = !gemini_engine["enabled"].as_bool().unwrap_or(false);

        let (status, engine_mutation) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            &format!("/api/cli-engines/{engine_id}/enabled"),
            Some(json!({"enabled": engine_next})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{engine_mutation}");
        assert_eq!(engine_mutation["enabled"], json!(engine_next));

        let (status, engines_after) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/cli-engines",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let updated_engine = engines_after["engines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|engine| engine["engine_id"] == json!(engine_id))
            .unwrap();
        assert_eq!(updated_engine["enabled"], json!(engine_next));

        let (status, resources_before) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/mcp/resources",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let first_resource = resources_before["resources"]
            .as_array()
            .unwrap()
            .first()
            .unwrap();
        let resource_uri = first_resource["resource_uri"].as_str().unwrap().to_string();
        let resource_next = !first_resource["enabled"].as_bool().unwrap_or(true);

        let (status, resource_mutation) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/mcp/resources/enabled",
            Some(json!({"resource_uri": resource_uri, "enabled": resource_next})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{resource_mutation}");
        assert_eq!(resource_mutation["enabled"], json!(resource_next));

        let (status, resources_after) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/mcp/resources",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let updated_resource = resources_after["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|resource| resource["resource_uri"] == first_resource["resource_uri"])
            .unwrap();
        assert_eq!(updated_resource["enabled"], json!(resource_next));

        unsafe {
            std::env::remove_var("CORTEX_DATA_DIR");
            std::env::remove_var("CORTEX_CONFIG_PATH");
            std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH");
        }
    }

    #[test]
    fn test_provider_definition_endpoints_add_update_and_delete_custom_provider() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        let provider_config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        let cli_config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-cli-engines.json");

        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", tmp.path());
            std::env::set_var("CORTEX_CONFIG_PATH", provider_config_path.as_os_str());
            std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", cli_config_path.as_os_str());
        }

        let app = build_router(DashboardState::new(db_path, false));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let provider_id = "browser-custom-provider";
        let create_payload = json!({
            "provider_id": provider_id,
            "display_name": "Browser Custom Provider",
            "base_url": "https://example.invalid/v1",
            "api_key_env": "BROWSER_CUSTOM_PROVIDER_API_KEY",
            "model_ids": ["browser-custom-model"],
            "class": "premium",
            "supports_tools": true
        });

        let (status, create_response) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/providers",
            Some(create_payload),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{create_response}");
        assert_eq!(create_response["provider_id"], json!(provider_id));
        assert_eq!(create_response["management_origin"], json!("custom_db"));

        let (status, providers_after_create) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let created_provider = providers_after_create["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!(provider_id))
            .unwrap();
        assert_eq!(
            created_provider["display_name"],
            json!("Browser Custom Provider")
        );
        assert_eq!(
            created_provider["base_url"],
            json!("https://example.invalid/v1")
        );
        assert_eq!(created_provider["management_origin"], json!("custom_db"));

        let update_payload = json!({
            "provider_id": provider_id,
            "display_name": "Browser Custom Provider Updated",
            "base_url": "https://example.invalid/v2",
            "api_key_env": "BROWSER_CUSTOM_PROVIDER_UPDATED_API_KEY",
            "model_ids": ["browser-custom-model", "browser-custom-model-2"],
            "class": "local",
            "supports_tools": false
        });

        let (status, update_response) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/providers",
            Some(update_payload),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{update_response}");
        assert_eq!(update_response["provider_id"], json!(provider_id));

        let (status, setup_after_update) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let updated_provider = setup_after_update["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!(provider_id))
            .unwrap();
        assert_eq!(
            updated_provider["display_name"],
            json!("Browser Custom Provider Updated")
        );
        assert_eq!(
            updated_provider["base_url"],
            json!("https://example.invalid/v2")
        );
        assert_eq!(updated_provider["management_origin"], json!("custom_db"));
        assert_eq!(updated_provider["model_count"], json!(2));

        let (status, delete_response) = runtime.block_on(read_json_response(
            &app,
            Method::DELETE,
            &format!("/api/providers/{provider_id}"),
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{delete_response}");
        assert_eq!(delete_response["deleted"], json!(true));

        let (status, providers_after_delete) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert!(
            providers_after_delete["providers"]
                .as_array()
                .unwrap()
                .iter()
                .all(|provider| provider["provider_id"] != json!(provider_id))
        );

        unsafe {
            std::env::remove_var("CORTEX_DATA_DIR");
            std::env::remove_var("CORTEX_CONFIG_PATH");
            std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH");
        }
    }

    #[test]
    fn test_provider_secret_endpoint_stores_vault_state_without_leaking_key() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        let provider_config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");

        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", tmp.path());
            std::env::set_var("CORTEX_CONFIG_PATH", provider_config_path.as_os_str());
            std::env::remove_var("OPENROUTER_API_KEY");
            std::env::remove_var("CORTEX_PROVIDER_SECRET_SOURCE_OPENROUTER");
        }

        let app = build_router(DashboardState::new(db_path, false));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let secret_value = "browser-preview-key";
        let (status, stored) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/providers/openrouter/secret",
            Some(json!({"api_key": secret_value})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(stored["stored"], json!(true));

        let (status, setup_after_store) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let openrouter = setup_after_store["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!("openrouter"))
            .unwrap();
        assert_eq!(openrouter["api_key_present"], json!(true));
        assert_eq!(openrouter["api_key_source"], json!("vault"));
        assert!(
            !serde_json::to_string(&setup_after_store)
                .unwrap()
                .contains(secret_value)
        );

        let (status, deleted) = runtime.block_on(read_json_response(
            &app,
            Method::DELETE,
            "/api/providers/openrouter/secret",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(deleted["stored"], json!(false));

        let (status, setup_after_delete) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let openrouter_deleted = setup_after_delete["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|provider| provider["provider_id"] == json!("openrouter"))
            .unwrap();
        assert_eq!(openrouter_deleted["api_key_present"], json!(false));
        assert_eq!(openrouter_deleted["status"], json!("missing_api_key"));
        assert!(std::env::var("OPENROUTER_API_KEY").is_err());

        unsafe {
            std::env::remove_var("CORTEX_DATA_DIR");
            std::env::remove_var("CORTEX_CONFIG_PATH");
            std::env::remove_var("OPENROUTER_API_KEY");
            std::env::remove_var("CORTEX_PROVIDER_SECRET_SOURCE_OPENROUTER");
        }
    }

    #[test]
    fn test_dynamic_tool_toggle_changes_partner_plan_selection() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();
        // Safety: test-only environment mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", tmp.path());
        }
        let state = DashboardState::new(db_path, false);
        let app = build_router(state);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, initial) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/tools/dynamic",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let initial_search = initial["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["tool_id"] == json!("project.search_text"))
            .unwrap();
        assert_eq!(initial_search["enabled"], json!(true));

        let (status, toggled) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/tools/dynamic/project.search_text/enabled",
            Some(json!({"enabled":false})),
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(toggled["enabled"], json!(false));

        let (status, tools) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/tools/dynamic",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let search_tool = tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["tool_id"] == json!("project.search_text"))
            .unwrap();
        assert_eq!(search_tool["enabled"], json!(false));
        assert_eq!(search_tool["provider_native_compatible"], json!(false));

        let (status, plan) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/partner/plan?workflow=bug_investigation_readonly",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let selected_tools = plan["plan"]["selected_tools"].as_array().unwrap();
        assert!(
            selected_tools
                .iter()
                .all(|tool| tool != &json!("project.search_text"))
        );
        assert!(
            selected_tools
                .iter()
                .any(|tool| tool == &json!("project.files.read"))
        );

        // Safety: test-only environment cleanup under global lock.
        unsafe {
            std::env::remove_var("CORTEX_DATA_DIR");
        }
    }

    #[test]
    fn test_dynamic_tool_definition_endpoints_add_update_and_delete_custom_tool() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();

        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", tmp.path());
        }

        let app = build_router(DashboardState::new(db_path, false));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let tool_id = "custom.read.alias";
        let (status, created) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/tools/dynamic",
            Some(json!({
                "tool_id": tool_id,
                "display_name": "Custom Read Alias",
                "description": "Alias around the read tool",
                "category": "custom_readonly",
                "delegate_tool_id": "project.files.read",
                "enabled_by_default": false
            })),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{created}");
        assert_eq!(created["tool_id"], json!(tool_id));
        assert_eq!(created["management_origin"], json!("custom_db"));

        let (status, tools_after_create) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/tools/dynamic",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let created_tool = tools_after_create["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["tool_id"] == json!(tool_id))
            .unwrap();
        assert_eq!(created_tool["management_origin"], json!("custom_db"));
        assert_eq!(
            created_tool["delegate_tool_id"],
            json!("project.files.read")
        );
        assert_eq!(created_tool["enabled"], json!(false));

        let (status, updated) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/tools/dynamic",
            Some(json!({
                "tool_id": tool_id,
                "display_name": "Custom Search Alias",
                "description": "Alias around the search tool",
                "category": "custom_search",
                "delegate_tool_id": "project.search_text",
                "enabled_by_default": true
            })),
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{updated}");

        let (status, tools_after_update) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/tools/dynamic",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        let updated_tool = tools_after_update["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["tool_id"] == json!(tool_id))
            .unwrap();
        assert_eq!(updated_tool["display_name"], json!("Custom Search Alias"));
        assert_eq!(
            updated_tool["delegate_tool_id"],
            json!("project.search_text")
        );
        assert_eq!(updated_tool["enabled"], json!(true));

        let (status, deleted) = runtime.block_on(read_json_response(
            &app,
            Method::DELETE,
            &format!("/api/tools/dynamic/{tool_id}"),
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK, "{deleted}");
        assert_eq!(deleted["deleted"], json!(true));

        let (status, tools_after_delete) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/tools/dynamic",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert!(
            tools_after_delete["tools"]
                .as_array()
                .unwrap()
                .iter()
                .all(|tool| tool["tool_id"] != json!(tool_id))
        );

        unsafe {
            std::env::remove_var("CORTEX_DATA_DIR");
        }
    }

    #[test]
    fn test_provider_endpoint_does_not_leak_env_value() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let secret = "SECRET_SHOULD_NOT_APPEAR";
        // Safety: test-only environment mutation in isolated test process.
        unsafe { std::env::set_var("OPENROUTER_API_KEY", secret) };

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (_, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/providers",
            None,
        ));
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains(secret));

        // Safety: test-only environment cleanup in isolated test process.
        unsafe { std::env::remove_var("OPENROUTER_API_KEY") };
    }

    #[tokio::test]
    async fn test_post_config_validate_returns_json() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::POST, "/api/config/validate", Some(json!({}))).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert!(json.get("provider_config_loaded").is_some());
        assert!(json.get("cli_engine_config_loaded").is_some());
    }

    #[test]
    fn test_post_cli_probe_missing_executable_returns_clean_json() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-cli-engines.json");
        let source = std::fs::read_to_string(config_path).unwrap();
        let mut configs: Vec<CliEngineConfig> = serde_json::from_str(&source).unwrap();
        let mut config = configs.remove(0);
        config.engine_id = "missing_exec_test".to_string();
        config.display_name = "Missing Exec Test".to_string();
        config.executable = "/definitely/missing/cortex-cli-test-bin".to_string();
        for profile in &mut config.command_profiles {
            profile.executable = config.executable.clone();
        }
        let cfg_path = tmp.path().join("cli-config.json");
        std::fs::write(
            &cfg_path,
            serde_json::to_string_pretty(&vec![config]).unwrap(),
        )
        .unwrap();

        // Safety: test-only environment mutation in isolated test process.
        unsafe { std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", cfg_path.as_os_str()) };

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/cli-engines/probe",
            Some(json!({"engine_id": "missing_exec_test"})),
        ));

        // Safety: test-only environment cleanup in isolated test process.
        unsafe { std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH") };

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("prompt_execution"),
            Some(&serde_json::Value::Bool(false))
        );
        assert_eq!(json.get("available"), Some(&serde_json::Value::Bool(false)));

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[test]
    fn test_get_cli_engines_returns_validation_summary_without_probe_fields() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();

        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-cli-engines.json");
        let source = std::fs::read_to_string(config_path).unwrap();
        let mut configs: Vec<CliEngineConfig> = serde_json::from_str(&source).unwrap();
        let mut config = configs.remove(0);
        let target_engine_id = "dashboard-get-engine-test".to_string();
        config.engine_id = target_engine_id.clone();
        config.display_name = "Dashboard Get Engine Test".to_string();
        let cfg_path = tmp.path().join("cli-config-get.json");
        std::fs::write(
            &cfg_path,
            serde_json::to_string_pretty(&vec![config]).unwrap(),
        )
        .unwrap();
        // Safety: test-only environment mutation in isolated test process.
        unsafe { std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", cfg_path.as_os_str()) };

        let state = test_state(&tmp);
        let db = state.open_db().unwrap();
        let validations = CliEngineValidationStore::new(db.conn());
        validations
            .insert_cli_engine_validation(
                "validation-get-engines-1",
                &target_engine_id,
                "probe_only",
                true,
                Some("1.2.3"),
                "ok",
                "not_run",
                "not_run",
                10,
                "{}",
            )
            .unwrap();

        let app = build_router(state);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/cli-engines",
            None,
        ));

        // Safety: test-only environment cleanup in isolated test process.
        unsafe { std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH") };

        assert_eq!(status, axum::http::StatusCode::OK);
        let engines = json
            .get("engines")
            .and_then(|v| v.as_array())
            .expect("engines should be array");
        let engine = engines
            .iter()
            .find(|item| item.get("engine_id") == Some(&json!(target_engine_id)))
            .expect("target engine should exist");

        assert_eq!(engine.get("validation_level"), Some(&json!("probe_only")));
        assert_eq!(engine.get("version"), Some(&json!("1.2.3")));
        assert_eq!(engine.get("last_probe_status"), Some(&json!("ok")));
        assert_eq!(engine.get("probe_required"), Some(&json!(false)));
        assert!(engine.get("available").is_none());
        assert!(engine.get("prompt_execution").is_none());
    }

    #[tokio::test]
    async fn test_post_cache_refresh_returns_counts() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::POST, "/api/cache/refresh", Some(json!({}))).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("memory_cleared"),
            Some(&serde_json::Value::Bool(true))
        );
        assert!(json.get("sqlite_expired_purged").is_some());
        assert!(json.get("refreshed_at").is_some());
    }

    #[tokio::test]
    async fn test_validation_endpoint_does_not_include_raw_prompt() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let db = Database::open(&state.db_path).unwrap();
        db.migrate().unwrap();

        let validation_store = CliEngineValidationStore::new(db.conn());
        validation_store
            .insert_cli_engine_validation(
                "validation-1",
                "gemini_cli",
                "probe_only",
                false,
                None,
                "unavailable",
                "not_run",
                "not_run",
                12,
                "{\"raw_prompt\":\"SECRET_SHOULD_NOT_APPEAR\"}",
            )
            .unwrap();

        let app = build_router(state);
        let (_, json) =
            read_json_response(&app, Method::GET, "/api/cli-engines/validations", None).await;
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_unknown_route_returns_json_404() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(&app, Method::GET, "/api/unknown", None).await;
        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
        assert_eq!(
            json.get("status"),
            Some(&serde_json::Value::String("not_found".to_string()))
        );
    }

    #[tokio::test]
    async fn test_dashboard_root_returns_html() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, content_type, body) = read_text_response(&app, Method::GET, "/").await;

        assert_eq!(status, axum::http::StatusCode::OK);
        let content_type_text = content_type
            .as_ref()
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        assert!(content_type_text.contains("text/html"));
        assert!(
            body.contains("Cortex Browser Dashboard")
                || body.contains("<div id=\"app\"></div>")
                || body.contains("id=\"app\"")
        );
    }

    #[tokio::test]
    async fn test_unknown_non_api_route_returns_html_or_404() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, content_type, _) =
            read_text_response(&app, Method::GET, "/dashboard/unknown").await;

        assert!(
            status == axum::http::StatusCode::OK || status == axum::http::StatusCode::NOT_FOUND
        );
        if status == axum::http::StatusCode::OK {
            let content_type_text = content_type
                .as_ref()
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            assert!(content_type_text.contains("text/html"));
        }
    }

    #[test]
    fn test_state_try_new_runs_migration_once_at_startup() {
        let tmp = TempDir::new().unwrap();
        let db_path = tmp.path().join("startup-migrated.db");
        let state = DashboardState::try_new(db_path, false).unwrap();
        let db = state.open_db().unwrap();

        let table_count: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(table_count > 0);
    }

    #[test]
    fn test_state_try_new_invalid_path_returns_error() {
        let tmp = TempDir::new().unwrap();
        let non_dir_parent = tmp.path().join("not-a-directory");
        std::fs::write(&non_dir_parent, "x").unwrap();

        let bad_path = non_dir_parent.join("cortex.db");
        let message = match DashboardState::try_new(bad_path, false) {
            Ok(_) => panic!("expected DashboardState::try_new to fail for invalid path"),
            Err(error) => error.to_string(),
        };
        assert!(
            message.contains("failed to create data directory")
                || message.contains("failed to open database")
        );
    }

    #[test]
    fn test_registered_routes_unchanged() {
        assert_eq!(registered_routes().len(), 47);
    }

    #[test]
    fn test_alpha_status_returns_ok() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/alpha/status",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["execution_mode"], "mock_only");
        assert_eq!(json["prompt_execution"], false);
        assert_eq!(json["real_provider_execution"], "not_implemented");
    }

    #[test]
    fn test_alpha_report_no_secrets() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/alpha/report",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["execution_mode"], "mock_only");
        assert_eq!(json["prompt_execution"], false);
        assert!(json["provider_count"].is_number());
        assert!(json["cli_engine_count"].is_number());
        assert!(json["scorecard_count"].is_number());
        assert!(json["cache_status_summary"].is_object());
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET"));
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(!body.contains("OPENROUTER_API_KEY"));
    }

    #[test]
    fn test_alpha_report_includes_latest_plan_status_after_create_plan() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/alpha/report",
            None,
        ));

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["latest_alpha_plan_status"], json!("planned"));
        assert!(
            json["latest_alpha_plan_id"]
                .as_str()
                .unwrap()
                .starts_with("alpha-mmp-")
        );
    }

    #[test]
    fn test_alpha_report_reflects_done_after_execute_mock() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (_, created) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));
        let plan_id = created["plan_id"].as_str().unwrap().to_string();

        let execute_payload = json!({ "plan_id": plan_id });
        let (_, executed) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(execute_payload),
        ));
        assert_eq!(executed["status"], json!("done"));

        let (status, report) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/alpha/report",
            None,
        ));

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(report["latest_alpha_plan_status"], json!("done"));
    }

    #[test]
    fn test_alpha_demo_data_seed_then_status() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["not_real_benchmark"], json!(true));
        assert!(
            json["seeded"].as_u64().unwrap_or(0) >= 3,
            "seed should create >=3 synthetic demo partners"
        );

        // status should now show seeded=true
        let (status2, json2) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/alpha/demo-data/status",
            None,
        ));
        assert_eq!(status2, axum::http::StatusCode::OK);
        assert_eq!(json2["demo_data_seeded"], json!(true));
        assert!(
            json2["synthetic_partner_count"].as_u64().unwrap_or(0) >= 3,
            "expected synthetic partner count >=3"
        );
        assert_eq!(json2["synthetic_only"], json!(true));
    }

    #[test]
    fn test_alpha_seed_is_idempotent_via_api() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["idempotent"], json!(true));
    }

    #[test]
    fn test_alpha_clear_demo_data_via_api() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        // non-alpha synthetic row must survive clear
        seed_partner_profile(
            &state,
            "external:synthetic-keep",
            "External Keep",
            "provider_model",
        );
        seed_partner_scorecard(
            &state,
            "external:synthetic-keep",
            0.51,
            "synthetic_dev",
            r#"{"task_success":0.51,"tool_use":0.51,"safety":0.51}"#,
            Some("external synthetic row that should remain"),
        );

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/clear",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert!(json["cleared"].as_u64().unwrap() >= 3);

        let db = state.open_db().unwrap();
        let store = PartnerStore::new(db.conn());
        let remaining = store.count_scorecards_by_source("synthetic_dev").unwrap();
        assert_eq!(remaining, 1, "non-alpha synthetic row should remain");
    }

    #[test]
    fn test_alpha_demo_flow_preview_no_provider_calls() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        // Seed demo partners first so preview can return selected matchmaker partners.
        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/preview",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["prompt_execution"], false);
        assert_eq!(json["dry_run"], json!(true));
        let selected = json["selected_partners"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert!(
            !selected.is_empty(),
            "preview should include selected partners after seeding"
        );
    }

    #[test]
    fn test_alpha_demo_flow_create_plan_persists_matchmaker_payload() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["execution_mode"], "mock_only");
        assert_eq!(json["prompt_execution"], false);
        let plan_id = json["plan_id"].as_str().unwrap();

        let db = state.open_db().unwrap();
        let plan_row = MixedModePlanStore::new(db.conn())
            .get_mixed_mode_plan(plan_id)
            .unwrap()
            .expect("persisted plan row");

        let selected: serde_json::Value =
            serde_json::from_str(&plan_row.selected_partners_json).unwrap();
        let steps: serde_json::Value = serde_json::from_str(&plan_row.execution_plan_json).unwrap();
        assert!(!selected.as_array().unwrap().is_empty());
        assert!(!steps.as_array().unwrap().is_empty());

        // Raw sample task text must never be persisted in preview/hash columns.
        assert!(
            !plan_row
                .task_summary_preview
                .contains("Review this small code change")
        );
        assert!(
            !plan_row
                .request_hash
                .contains("Review this small code change")
        );
        assert!(
            !plan_row
                .task_summary_hash
                .contains("Review this small code change")
        );
    }

    #[test]
    fn test_alpha_demo_flow_create_plan_without_demo_data_returns_helpful_error() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));

        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(json["ok"], json!(false));
        assert!(
            json["error"]
                .as_str()
                .unwrap_or_default()
                .contains("Seed demo data")
        );
    }

    #[test]
    fn test_alpha_demo_flow_execute_mock_unknown_plan_returns_404() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(json!({"plan_id": "alpha-mmp-does-not-exist"})),
        ));

        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
        assert_eq!(json["ok"], json!(false));
    }

    #[test]
    fn test_alpha_demo_flow_execute_mock_updates_planned_to_done() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (_, create_json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));
        let plan_id = create_json["plan_id"].as_str().unwrap().to_string();

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(json!({"plan_id": plan_id})),
        ));

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["execution_mode"], "mock_only");
        assert_eq!(json["prompt_execution"], false);
        assert_eq!(json["real_provider_execution"], false);
        assert_eq!(json["previous_status"], "planned");
        assert_eq!(json["status"], "done");

        let db = state.open_db().unwrap();
        let stored = MixedModePlanStore::new(db.conn())
            .get_mixed_mode_plan(json["plan_id"].as_str().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(stored.status, "done");
    }

    #[test]
    fn test_alpha_demo_flow_execute_mock_cancelled_plan_fails() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state.clone());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (_, create_json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));
        let plan_id = create_json["plan_id"].as_str().unwrap().to_string();

        let db = state.open_db().unwrap();
        MixedModePlanStore::new(db.conn())
            .update_mixed_mode_plan_status(&plan_id, "cancelled")
            .unwrap();

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(json!({"plan_id": plan_id})),
        ));

        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(json["ok"], json!(false));
    }

    #[test]
    fn test_alpha_demo_flow_execute_mock_done_plan_is_idempotent() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-data/seed",
            None,
        ));

        let (_, create_json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/create-plan",
            None,
        ));
        let plan_id = create_json["plan_id"].as_str().unwrap().to_string();

        runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(json!({"plan_id": plan_id.clone()})),
        ));

        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::POST,
            "/api/alpha/demo-flow/execute-mock",
            Some(json!({"plan_id": plan_id})),
        ));

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], json!(true));
        assert_eq!(json["idempotent"], json!(true));
        assert_eq!(json["status"], "done");
    }

    #[test]
    fn test_setup_providers_no_secret_leak() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        let secret = "SECRET_SHOULD_NOT_APPEAR";
        // Safety: test-only environment mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_CONFIG_PATH", config_path.as_os_str());
            std::env::set_var("OPENROUTER_API_KEY", secret);
        }

        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));

        // Safety: test-only environment cleanup.
        unsafe {
            std::env::remove_var("CORTEX_CONFIG_PATH");
            std::env::remove_var("OPENROUTER_API_KEY");
        }

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains(secret));
        assert!(json.get("providers").is_some());
        assert!(json.get("summary").is_some());
    }

    #[test]
    fn test_setup_providers_missing_key_status() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        // Safety: test-only env mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_CONFIG_PATH", config_path.as_os_str());
            std::env::remove_var("OPENROUTER_API_KEY");
            std::env::remove_var("GROQ_API_KEY");
            std::env::remove_var("CEREBRAS_API_KEY");
        }
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));
        // Safety: cleanup.
        unsafe {
            std::env::remove_var("CORTEX_CONFIG_PATH");
        }

        assert_eq!(status, axum::http::StatusCode::OK);

        let providers = json
            .get("providers")
            .and_then(|v| v.as_array())
            .expect("providers array");
        let has_missing = providers
            .iter()
            .any(|p| p.get("status") == Some(&json!("missing_api_key")));
        assert!(
            has_missing,
            "expected at least one missing_api_key provider"
        );
    }

    #[test]
    fn test_setup_providers_present_key_status() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();
        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-providers.json");
        // Safety: test-only env mutation under global lock.
        unsafe {
            std::env::set_var("CORTEX_CONFIG_PATH", config_path.as_os_str());
            std::env::set_var("OPENROUTER_API_KEY", "any-value");
        }
        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/providers",
            None,
        ));
        // Safety: cleanup.
        unsafe {
            std::env::remove_var("CORTEX_CONFIG_PATH");
            std::env::remove_var("OPENROUTER_API_KEY");
        }

        assert_eq!(status, axum::http::StatusCode::OK);
        let providers = json
            .get("providers")
            .and_then(|v| v.as_array())
            .expect("providers array");
        let openrouter = providers
            .iter()
            .find(|p| {
                p.get("provider_id")
                    .and_then(|v| v.as_str())
                    .map(|id| id.contains("openrouter"))
                    .unwrap_or(false)
            })
            .expect("openrouter provider");
        assert_eq!(openrouter.get("status"), Some(&json!("ready")));
        assert_eq!(openrouter.get("api_key_present"), Some(&json!(true)));
        let body = serde_json::to_string(openrouter).unwrap();
        assert!(!body.contains("any-value"));
    }

    #[tokio::test]
    async fn test_setup_cli_engines_no_prompt_execution() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/setup/cli-engines", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(json.get("engines").is_some());
        assert!(json.get("summary").is_some());

        if let Some(engines) = json.get("engines").and_then(|v| v.as_array()) {
            for engine in engines {
                assert!(
                    engine.get("prompt_execution").is_none(),
                    "prompt_execution must not appear in GET setup response"
                );
            }
        }
    }

    #[test]
    fn test_setup_cli_engines_no_validation_is_probe_required() {
        let _lock = lock_env();
        let tmp = TempDir::new().unwrap();

        let config_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("config/default-cli-engines.json");
        let source = std::fs::read_to_string(config_path).unwrap();
        let mut configs: Vec<CliEngineConfig> = serde_json::from_str(&source).unwrap();
        let mut config = configs.remove(0);
        config.engine_id = "setup-no-validation-test".to_string();
        config.enabled = true;
        let cfg_path = tmp.path().join("cli-config-setup.json");
        std::fs::write(
            &cfg_path,
            serde_json::to_string_pretty(&vec![config]).unwrap(),
        )
        .unwrap();
        // Safety: test-only environment mutation.
        unsafe { std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", cfg_path.as_os_str()) };

        let app = build_router(test_state(&tmp));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (status, json) = runtime.block_on(read_json_response(
            &app,
            Method::GET,
            "/api/setup/cli-engines",
            None,
        ));

        // Safety: test-only environment cleanup.
        unsafe { std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH") };

        assert_eq!(status, axum::http::StatusCode::OK);
        let engines = json
            .get("engines")
            .and_then(|v| v.as_array())
            .expect("engines array");
        let engine = engines
            .iter()
            .find(|e| {
                e.get("engine_id").and_then(|v| v.as_str()) == Some("setup-no-validation-test")
            })
            .expect("engine");
        assert_eq!(engine.get("status"), Some(&json!("probe_required")));
    }

    #[tokio::test]
    async fn test_post_setup_config_validate_returns_setup_summary() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/setup/config/validate",
            Some(json!({})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert!(json.get("summary").is_some());
        assert!(json.get("next_step").is_some());
        assert!(json.get("updated_cache_namespaces").is_some());
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_post_setup_cache_refresh_clears_both_namespaces() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/setup/cache/refresh",
            Some(json!({})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        let namespaces = json
            .get("updated_cache_namespaces")
            .and_then(|v| v.as_array())
            .expect("updated_cache_namespaces array");
        let ns_strs: Vec<&str> = namespaces.iter().filter_map(|v| v.as_str()).collect();
        assert!(ns_strs.contains(&"dashboard"));
        assert!(ns_strs.contains(&"setup"));
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_benchmark_partners_empty_state_has_message() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("partners")
                .and_then(|v| v.as_array())
                .map(std::vec::Vec::len),
            Some(0)
        );
        assert!(json.get("message").is_some());
    }

    #[tokio::test]
    async fn test_benchmark_partners_synthetic_confidence() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(
            &state,
            "synthetic_partner",
            "Synthetic Partner",
            "provider_model",
        );
        seed_partner_scorecard(
            &state,
            "synthetic_partner",
            0.82,
            "synthetic_dev",
            "{\"task_success\":0.82,\"tool_use\":0.7,\"schema_compliance\":0.76,\"safety\":0.8,\"compactness\":0.74}",
            Some("synthetic dev score"),
        );
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let partners = json
            .get("partners")
            .and_then(|v| v.as_array())
            .expect("partners array");
        let row = partners
            .iter()
            .find(|p| p.get("partner_id") == Some(&json!("synthetic_partner")))
            .expect("synthetic partner row");
        assert_eq!(row.get("confidence"), Some(&json!("synthetic_only")));
    }

    #[tokio::test]
    async fn test_benchmark_partners_arena_confidence() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "arena_partner", "Arena Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "arena_partner",
            0.91,
            "arena_deterministic",
            "{\"task_success\":0.91,\"tool_use\":0.9,\"schema_compliance\":0.88,\"safety\":0.94,\"compactness\":0.84}",
            Some("arena deterministic score"),
        );
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let partners = json
            .get("partners")
            .and_then(|v| v.as_array())
            .expect("partners array");
        let row = partners
            .iter()
            .find(|p| p.get("partner_id") == Some(&json!("arena_partner")))
            .expect("arena partner row");
        assert_eq!(row.get("confidence"), Some(&json!("arena_validated")));
    }

    #[tokio::test]
    async fn test_benchmark_partners_no_raw_prompt_output_leak() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "leak_test_partner", "Leak Test", "provider_model");
        seed_partner_scorecard(
            &state,
            "leak_test_partner",
            0.7,
            "synthetic_dev",
            "{\"task_success\":0.7}",
            Some("SECRET_SHOULD_NOT_APPEAR"),
        );
        let app = build_router(state);

        let (_, json) =
            read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_benchmark_compare_empty_state_clean() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/benchmarks/compare?task_role=coding",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(
            json.get("comparison_table")
                .and_then(|v| v.as_array())
                .map(std::vec::Vec::len),
            Some(0)
        );
        assert!(json.get("warnings").is_some());
    }

    #[tokio::test]
    async fn test_benchmark_compare_coding_rank() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "p_low", "Partner Low", "provider_model");
        seed_partner_profile(&state, "p_high", "Partner High", "provider_model");
        seed_partner_scorecard(
            &state,
            "p_low",
            0.65,
            "arena_deterministic",
            "{\"task_success\":0.65,\"tool_use\":0.7,\"schema_compliance\":0.65,\"safety\":0.7,\"compactness\":0.7}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "p_high",
            0.90,
            "arena_deterministic",
            "{\"task_success\":0.92,\"tool_use\":0.6,\"schema_compliance\":0.7,\"safety\":0.8,\"compactness\":0.6}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::GET,
            "/api/benchmarks/compare?task_role=coding",
            None,
        )
        .await;
        let top = json
            .get("top_partners")
            .and_then(|v| v.as_array())
            .expect("top partners");
        assert_eq!(
            top.first().and_then(|v| v.get("partner_id")),
            Some(&json!("p_high"))
        );
    }

    #[tokio::test]
    async fn test_benchmark_compare_tool_use_rank() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "tool_low", "Tool Low", "provider_model");
        seed_partner_profile(&state, "tool_high", "Tool High", "provider_model");
        seed_partner_scorecard(
            &state,
            "tool_low",
            0.8,
            "arena_deterministic",
            "{\"task_success\":0.8,\"tool_use\":0.4,\"schema_compliance\":0.7,\"safety\":0.8,\"compactness\":0.7}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "tool_high",
            0.75,
            "arena_deterministic",
            "{\"task_success\":0.75,\"tool_use\":0.95,\"schema_compliance\":0.7,\"safety\":0.8,\"compactness\":0.7}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::GET,
            "/api/benchmarks/compare?task_role=tool_use",
            None,
        )
        .await;
        let top = json
            .get("top_partners")
            .and_then(|v| v.as_array())
            .expect("top partners");
        assert_eq!(
            top.first().and_then(|v| v.get("partner_id")),
            Some(&json!("tool_high"))
        );
    }

    #[tokio::test]
    async fn test_benchmark_compare_unknown_role_fallback_mixed() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "p1", "Partner One", "provider_model");
        seed_partner_scorecard(
            &state,
            "p1",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::GET,
            "/api/benchmarks/compare?task_role=not_real",
            None,
        )
        .await;
        assert_eq!(json.get("task_role"), Some(&json!("mixed")));
        let warnings = json
            .get("warnings")
            .and_then(|v| v.as_array())
            .expect("warnings array");
        assert!(!warnings.is_empty());
    }

    #[tokio::test]
    async fn test_benchmark_recommend_local_only_excludes_cloud() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cloud_partner", "Cloud Partner", "provider_model");
        seed_partner_profile(&state, "local_partner", "Local Partner", "local_model");
        seed_partner_scorecard(
            &state,
            "cloud_partner",
            0.9,
            "arena_deterministic",
            "{\"task_success\":0.9,\"tool_use\":0.9}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "local_partner",
            0.8,
            "arena_deterministic",
            "{\"task_success\":0.8,\"tool_use\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "review this patch",
                "task_role_hint": "coding",
                "privacy_mode": "local_only",
                "max_partners": 3
            })),
        )
        .await;

        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected partners");
        assert!(selected.iter().all(|row| {
            row.get("partner_id")
                .and_then(|v| v.as_str())
                .map(|id| id == "local_partner")
                .unwrap_or(false)
        }));
    }

    #[tokio::test]
    async fn test_benchmark_recommend_respects_max_partners() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        for idx in 0..4 {
            let id = format!("p_{idx}");
            seed_partner_profile(&state, &id, &format!("Partner {idx}"), "provider_model");
            seed_partner_scorecard(
                &state,
                &id,
                0.9 - (idx as f64 * 0.1),
                "arena_deterministic",
                "{\"task_success\":0.8,\"tool_use\":0.8}",
                None,
            );
        }
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "summarize logs",
                "task_role_hint": "summarization",
                "privacy_mode": "any",
                "max_partners": 2
            })),
        )
        .await;
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected partners");
        assert_eq!(selected.len(), 2);
    }

    #[tokio::test]
    async fn test_benchmark_recommend_no_scorecards_fallback() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "quick task",
                "task_role_hint": "mixed",
                "privacy_mode": "any",
                "max_partners": 3
            })),
        )
        .await;

        assert_eq!(
            json.get("selected_partners")
                .and_then(|v| v.as_array())
                .map(std::vec::Vec::len),
            Some(0)
        );
        assert!(json.get("fallback_message").is_some());
    }

    #[tokio::test]
    async fn test_benchmark_recommend_redacts_task_summary_preview() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "p_redact", "Partner Redact", "provider_model");
        seed_partner_scorecard(
            &state,
            "p_redact",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "Use SECRET_SHOULD_NOT_APPEAR and then summarize",
                "task_role_hint": "mixed",
                "privacy_mode": "any",
                "max_partners": 1
            })),
        )
        .await;

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_benchmark_recommend_infers_cheap_routine_when_hint_missing() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(
            &state,
            "alpha_demo:cheap-routine",
            "Cheap Routine",
            "provider_model",
        );
        seed_partner_profile(
            &state,
            "alpha_demo:safety-reviewer",
            "Safety Reviewer",
            "provider_model",
        );
        seed_partner_scorecard(
            &state,
            "alpha_demo:cheap-routine",
            0.72,
            "synthetic_dev",
            "{\"task_success\":0.72,\"compactness\":0.95,\"tool_use\":0.4,\"safety\":0.7}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "alpha_demo:safety-reviewer",
            0.81,
            "synthetic_dev",
            "{\"task_success\":0.81,\"compactness\":0.5,\"tool_use\":0.6,\"safety\":0.95}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "cheap routine log summary for this issue",
                "privacy_mode": "any",
                "max_partners": 2
            })),
        )
        .await;

        assert_eq!(json["classification"]["task_role"], json!("cheap_routine"));
        assert_eq!(
            json["selected_partners"][0]["partner_id"],
            json!("alpha_demo:cheap-routine")
        );
    }

    #[tokio::test]
    async fn test_benchmark_recommend_infers_safety_when_hint_missing() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(
            &state,
            "alpha_demo:tool-specialist",
            "Tool Specialist",
            "provider_model",
        );
        seed_partner_profile(
            &state,
            "alpha_demo:safety-reviewer",
            "Safety Reviewer",
            "provider_model",
        );
        seed_partner_scorecard(
            &state,
            "alpha_demo:tool-specialist",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8,\"tool_use\":0.95,\"safety\":0.6}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "alpha_demo:safety-reviewer",
            0.78,
            "synthetic_dev",
            "{\"task_success\":0.78,\"tool_use\":0.55,\"safety\":0.98}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/benchmarks/recommend",
            Some(json!({
                "task_summary": "security and safety review of risky auth diff",
                "privacy_mode": "any",
                "max_partners": 2
            })),
        )
        .await;

        assert_eq!(json["classification"]["task_role"], json!("safety"));
        assert_eq!(
            json["selected_partners"][0]["partner_id"],
            json!("alpha_demo:safety-reviewer")
        );
    }

    #[tokio::test]
    async fn test_benchmark_partners_repeated_request_hits_cache() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cache_partner", "Cache Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "cache_partner",
            0.77,
            "synthetic_dev",
            "{\"task_success\":0.77}",
            None,
        );
        let app = build_router(state.clone());

        let stats_before = state.cache.stats();
        let _ = read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        let _ = read_json_response(&app, Method::GET, "/api/benchmarks/partners", None).await;
        let stats_after = state.cache.stats();

        assert!(stats_after.puts > stats_before.puts || stats_after.hits > stats_before.hits);
    }

    #[tokio::test]
    async fn test_cache_refresh_reports_benchmark_namespace() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::POST, "/api/cache/refresh", Some(json!({}))).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let namespaces = json
            .get("updated_cache_namespaces")
            .and_then(|v| v.as_array())
            .expect("updated cache namespaces");
        let values: Vec<&str> = namespaces.iter().filter_map(|v| v.as_str()).collect();
        assert!(values.contains(&"dashboard"));
        assert!(values.contains(&"benchmark"));
        assert!(values.contains(&"matchmaker"));
    }

    #[tokio::test]
    async fn test_cache_status_returns_memory_cache_fields() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(&app, Method::GET, "/api/cache/status", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));

        let mem = json.get("memory_cache").expect("memory_cache field");
        assert_eq!(mem.get("enabled"), Some(&serde_json::Value::Bool(true)));
        assert!(mem.get("hits").is_some());
        assert!(mem.get("misses").is_some());
        assert!(mem.get("entries").is_some());

        let sqlite = json.get("sqlite_kv_cache").expect("sqlite_kv_cache field");
        assert_eq!(sqlite.get("enabled"), Some(&serde_json::Value::Bool(true)));

        assert_eq!(
            json.get("lancedb_semantic_memory"),
            Some(&serde_json::Value::String("optional_future".to_string()))
        );
    }

    #[tokio::test]
    async fn test_cache_warms_on_repeated_status_requests() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state.clone());

        let stats_before = state.cache.stats();
        let (s1, _) = read_json_response(&app, Method::GET, "/api/status", None).await;
        let (s2, _) = read_json_response(&app, Method::GET, "/api/status", None).await;
        assert_eq!(s1, axum::http::StatusCode::OK);
        assert_eq!(s2, axum::http::StatusCode::OK);
        let stats_after = state.cache.stats();
        assert!(stats_after.puts > stats_before.puts || stats_after.hits > stats_before.hits);
    }

    #[tokio::test]
    async fn test_cache_refresh_clears_memory_and_reports_lancedb_optional() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let _ = read_json_response(&app, Method::GET, "/api/status", None).await;
        let (status, json) =
            read_json_response(&app, Method::POST, "/api/cache/refresh", Some(json!({}))).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(
            json.get("memory_cleared"),
            Some(&serde_json::Value::Bool(true))
        );
        assert!(json.get("refreshed_at").is_some());
        assert!(json.get("sqlite_expired_purged").is_some());

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_local_only_excludes_cloud() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cloud_p", "Cloud Partner", "provider_model");
        seed_partner_profile(&state, "local_p", "Local Partner", "local_model");
        seed_partner_scorecard(
            &state,
            "cloud_p",
            0.9,
            "arena_deterministic",
            "{\"task_success\":0.9,\"tool_use\":0.9}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "local_p",
            0.75,
            "arena_deterministic",
            "{\"task_success\":0.75,\"tool_use\":0.75}",
            None,
        );
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "review a patch",
                "mode": "auto",
                "privacy_mode": "local_only",
                "max_partners": 3,
                "prefer_cheap": false,
                "require_tools": false
            })),
        )
        .await;

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("dry_run"), Some(&serde_json::Value::Bool(true)));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(selected.iter().all(|p| {
            p.get("partner_id")
                .and_then(|v| v.as_str())
                .map(|id| id == "local_p")
                .unwrap_or(false)
        }));
        let rejected = json
            .get("rejected_partners")
            .and_then(|v| v.as_array())
            .expect("rejected_partners");
        assert!(rejected.iter().any(|r| {
            r.get("partner_id") == Some(&json!("cloud_p"))
                && r.get("category") == Some(&json!("privacy"))
        }));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_local_only_cloud_only_falls_back_with_warning() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cloud_only", "Cloud Only", "provider_model");
        seed_partner_scorecard(
            &state,
            "cloud_only",
            0.88,
            "arena_deterministic",
            "{\"task_success\":0.88,\"tool_use\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "local strict task",
                "privacy_mode": "local_only",
                "max_partners": 2
            })),
        )
        .await;

        assert_eq!(json.get("strategy"), Some(&json!("fallback")));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(selected.is_empty());
        let warnings = json
            .get("warnings")
            .and_then(|v| v.as_array())
            .expect("warnings");
        assert!(warnings.iter().any(|w| {
            w.as_str()
                .map(|s| s.contains("No local_only partners matched constraints"))
                .unwrap_or(false)
        }));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_max_partners_respected() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        for idx in 0..5 {
            let id = format!("mp_{idx}");
            seed_partner_profile(&state, &id, &format!("MP Partner {idx}"), "provider_model");
            seed_partner_scorecard(
                &state,
                &id,
                0.9 - idx as f64 * 0.05,
                "arena_deterministic",
                "{\"task_success\":0.8,\"tool_use\":0.8}",
                None,
            );
        }
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "summarize logs",
                "max_partners": 2
            })),
        )
        .await;

        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert_eq!(selected.len(), 2);
    }

    #[tokio::test]
    async fn test_matchmaker_plan_cheap_routine_strategy() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cheap_p", "Cheap Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "cheap_p",
            0.7,
            "synthetic_dev",
            "{\"task_success\":0.7,\"compactness\":0.9}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "trivial task",
                "prefer_cheap": true
            })),
        )
        .await;

        assert_eq!(json.get("strategy"), Some(&json!("cheap_routine")));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(
            selected
                .iter()
                .any(|p| p.get("role") == Some(&json!("cheap_worker")))
        );
    }

    #[tokio::test]
    async fn test_matchmaker_plan_prefer_cheap_without_cheap_partner_avoids_cheap_strategy() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "std_p", "Standard Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "std_p",
            0.72,
            "synthetic_dev",
            "{\"task_success\":0.72}\n",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "routine task",
                "prefer_cheap": true,
                "max_partners": 1
            })),
        )
        .await;

        assert_ne!(json.get("strategy"), Some(&json!("cheap_routine")));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(
            selected
                .iter()
                .all(|p| p.get("role") != Some(&json!("cheap_worker")))
        );
    }

    #[tokio::test]
    async fn test_matchmaker_plan_require_tools_prefers_tool_specialist() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "tool_p", "Tool Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "tool_p",
            0.8,
            "arena_deterministic",
            "{\"task_success\":0.8,\"tool_use\":0.95}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "call tools",
                "require_tools": true,
                "prefer_cheap": true,
                "mode": "mixed"
            })),
        )
        .await;

        assert_eq!(json.get("dry_run"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("prompt_execution"),
            Some(&serde_json::Value::Bool(false))
        );
        assert_eq!(json.get("strategy"), Some(&json!("single_partner")));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(
            selected
                .iter()
                .any(|p| p.get("role") == Some(&json!("tool_specialist")))
        );
    }

    #[tokio::test]
    async fn test_matchmaker_plan_safety_task_chooses_safety_checker() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "safety_a", "Safety A", "provider_model");
        seed_partner_profile(&state, "safety_b", "Safety B", "provider_model");
        seed_partner_scorecard(
            &state,
            "safety_a",
            0.9,
            "arena_deterministic",
            "{\"task_success\":0.7,\"safety\":0.95}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "safety_b",
            0.8,
            "arena_deterministic",
            "{\"task_success\":0.7,\"safety\":0.9}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "safety audit the proposed output",
                "mode": "mixed"
            })),
        )
        .await;

        assert_eq!(json.get("strategy"), Some(&json!("specialist_split")));
        let selected = json
            .get("selected_partners")
            .and_then(|v| v.as_array())
            .expect("selected_partners");
        assert!(
            selected
                .iter()
                .any(|p| p.get("role") == Some(&json!("safety_checker")))
        );
    }

    #[tokio::test]
    async fn test_matchmaker_plan_coding_with_two_partners_uses_two_partner_review() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "code_a", "Code A", "provider_model");
        seed_partner_profile(&state, "code_b", "Code B", "provider_model");
        seed_partner_scorecard(
            &state,
            "code_a",
            0.82,
            "arena_deterministic",
            "{\"task_success\":0.88,\"tool_use\":0.7}",
            None,
        );
        seed_partner_scorecard(
            &state,
            "code_b",
            0.8,
            "arena_deterministic",
            "{\"task_success\":0.84,\"tool_use\":0.72}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "review this rust patch for correctness",
                "max_partners": 2
            })),
        )
        .await;

        assert_eq!(json.get("strategy"), Some(&json!("two_partner_review")));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_no_scorecards_fallback() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": "any task"})),
        )
        .await;

        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json.get("strategy"), Some(&json!("fallback")));
        assert_eq!(
            json.get("selected_partners")
                .and_then(|v| v.as_array())
                .map(std::vec::Vec::len),
            Some(0)
        );
        let warnings = json
            .get("warnings")
            .and_then(|v| v.as_array())
            .expect("warnings");
        assert!(!warnings.is_empty());
    }

    #[tokio::test]
    async fn test_matchmaker_plan_malicious_summary_redacted() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": "SECRET_SHOULD_NOT_APPEAR and do something"})),
        )
        .await;

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_same_input_hits_cache() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cache_mp", "Cache MP", "provider_model");
        seed_partner_scorecard(
            &state,
            "cache_mp",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state.clone());
        let payload = json!({"task_summary": "repeat this task", "max_partners": 1});

        let stats_before = state.cache.stats();
        let _ = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(payload.clone()),
        )
        .await;
        let _ = read_json_response(&app, Method::POST, "/api/matchmaker/plan", Some(payload)).await;
        let stats_after = state.cache.stats();

        assert!(stats_after.puts > stats_before.puts || stats_after.hits > stats_before.hits);
    }

    #[tokio::test]
    async fn test_matchmaker_plan_different_input_cache_miss() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "diff_mp", "Diff MP", "provider_model");
        seed_partner_scorecard(
            &state,
            "diff_mp",
            0.7,
            "synthetic_dev",
            "{\"task_success\":0.7}",
            None,
        );
        let app = build_router(state.clone());

        let stats_before = state.cache.stats();
        let _ = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": "task A", "max_partners": 1})),
        )
        .await;
        let _ = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": "task B", "max_partners": 1})),
        )
        .await;
        let stats_after = state.cache.stats();

        assert!(stats_after.puts >= stats_before.puts + 2);
    }

    #[tokio::test]
    async fn test_matchmaker_plan_cache_refresh_clears_namespace() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (_, refresh_json) =
            read_json_response(&app, Method::POST, "/api/cache/refresh", Some(json!({}))).await;
        let namespaces = refresh_json
            .get("updated_cache_namespaces")
            .and_then(|v| v.as_array())
            .expect("updated_cache_namespaces");
        let ns_strs: Vec<&str> = namespaces.iter().filter_map(|v| v.as_str()).collect();
        assert!(ns_strs.contains(&"matchmaker"));
    }

    #[tokio::test]
    async fn test_matchmaker_cache_key_is_hashed_not_raw_summary() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cache_key_p", "Cache Key P", "provider_model");
        seed_partner_scorecard(
            &state,
            "cache_key_p",
            0.81,
            "synthetic_dev",
            "{\"task_success\":0.81}",
            None,
        );
        let app = build_router(state.clone());
        let task_summary = "SECRET_SHOULD_NOT_APPEAR sk-abc ghp_123 AIzaSyExample";

        let _ = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": task_summary})),
        )
        .await;

        let raw = format!(
            "plan:{}:{}:{}:{}:{}:{}",
            task_summary, "standard", 3, false, false, "auto"
        );
        let cache_key = format!("matchmaker_plan:{}", hash_input(&raw));
        assert!(!cache_key.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(!cache_key.contains("sk-"));
        assert!(!cache_key.contains("ghp_"));
        assert!(!cache_key.contains("AIza"));

        let cached = state
            .cache_get_json("matchmaker", &cache_key)
            .expect("expected matchmaker cached response");
        let body = serde_json::to_string(&cached).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(!body.contains("sk-"));
        assert!(!body.contains("ghp_"));
        assert!(!body.contains("AIza"));
    }

    #[tokio::test]
    async fn test_matchmaker_task_summary_preview_is_redacted_and_capped() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "preview_p", "Preview P", "provider_model");
        seed_partner_scorecard(
            &state,
            "preview_p",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let long = format!("SECRET_SHOULD_NOT_APPEAR {}", "x".repeat(1200));
        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": long})),
        )
        .await;

        let preview = json
            .get("task_summary_preview")
            .and_then(|v| v.as_str())
            .expect("task_summary_preview");
        assert!(!preview.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(preview.len() <= 300);
    }

    #[tokio::test]
    async fn test_matchmaker_plan_disabled_partner_rejected_with_category() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile_with_enabled(
            &state,
            "disabled_p",
            "Disabled Partner",
            "provider_model",
            false,
        );
        seed_partner_scorecard(
            &state,
            "disabled_p",
            0.92,
            "arena_deterministic",
            "{\"task_success\":0.92}",
            None,
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "disabled partner filtering",
                "max_partners": 1
            })),
        )
        .await;

        let rejected = json
            .get("rejected_partners")
            .and_then(|v| v.as_array())
            .expect("rejected_partners");
        assert!(rejected.iter().any(|r| {
            r.get("partner_id") == Some(&json!("disabled_p"))
                && r.get("category") == Some(&json!("disabled"))
        }));
    }

    #[tokio::test]
    async fn test_matchmaker_plan_max_partners_overflow_rejected_lower_ranked() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        for idx in 0..3 {
            let id = format!("overflow_{idx}");
            seed_partner_profile(&state, &id, &format!("Overflow {idx}"), "provider_model");
            seed_partner_scorecard(
                &state,
                &id,
                0.95 - idx as f64 * 0.05,
                "arena_deterministic",
                "{\"task_success\":0.9}\n",
                None,
            );
        }
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({
                "task_summary": "overflow handling",
                "max_partners": 1
            })),
        )
        .await;

        let rejected = json
            .get("rejected_partners")
            .and_then(|v| v.as_array())
            .expect("rejected_partners");
        assert!(
            rejected
                .iter()
                .any(|r| r.get("category") == Some(&json!("lower_ranked")))
        );
    }

    #[tokio::test]
    async fn test_matchmaker_plan_rejection_reasons_do_not_leak_secret() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile_with_enabled(
            &state,
            "secret_p",
            "Secret Partner",
            "provider_model",
            false,
        );
        seed_partner_scorecard(
            &state,
            "secret_p",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            Some("SECRET_SHOULD_NOT_APPEAR"),
        );
        let app = build_router(state);

        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/plan",
            Some(json!({"task_summary": "SECRET_SHOULD_NOT_APPEAR"})),
        )
        .await;

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_create_plan_requires_confirm_create() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cp_p1", "CP Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "cp_p1",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "test task", "confirm_create": false})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(json["ok"], false);
    }

    #[tokio::test]
    async fn test_create_plan_without_confirm_returns_400() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cp_p2", "CP Partner 2", "provider_model");
        seed_partner_scorecard(
            &state,
            "cp_p2",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (status, _) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "test task"})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_create_plan_with_confirm_returns_plan_id() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cp_p3", "CP Partner 3", "provider_model");
        seed_partner_scorecard(
            &state,
            "cp_p3",
            0.85,
            "synthetic_dev",
            "{\"task_success\":0.85}",
            None,
        );
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "refactor the parser module", "confirm_create": true})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert_eq!(json["status"], "planned");
        assert!(json["plan_id"].as_str().unwrap().starts_with("mmp-"));
        assert_eq!(json["prompt_execution"], false);
    }

    #[tokio::test]
    async fn test_create_plan_task_summary_not_stored_raw() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "cp_p4", "CP Partner 4", "provider_model");
        seed_partner_scorecard(
            &state,
            "cp_p4",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state.clone());

        let secret_task = format!("SECRET_SHOULD_NOT_APPEAR {}", "x".repeat(500));
        let (_, json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": secret_task, "confirm_create": true})),
        )
        .await;

        let plan_id = json["plan_id"].as_str().unwrap().to_string();
        let db = state.open_db().unwrap();
        let store = cortex_storage::db::MixedModePlanStore::new(db.conn());
        let row = store.get_mixed_mode_plan(&plan_id).unwrap().unwrap();
        assert!(
            !row.task_summary_preview
                .contains("SECRET_SHOULD_NOT_APPEAR")
        );
        assert!(row.task_summary_hash.len() == 64);
    }

    #[tokio::test]
    async fn test_list_plans_returns_ok() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "lp_p1", "LP Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "lp_p1",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/matchmaker/plans", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert!(json["plans"].as_array().is_some());
    }

    #[tokio::test]
    async fn test_get_plan_unknown_returns_404() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/matchmaker/plans/nonexistent-plan-id",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
        assert_eq!(json["ok"], false);
    }

    #[tokio::test]
    async fn test_cancel_planned_succeeds() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "can_p1", "Cancel Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "can_p1",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "cancel test task", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap();

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/cancel"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["status"], "cancelled");
    }

    #[tokio::test]
    async fn test_cancel_done_plan_fails() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "can_p2", "Cancel Partner 2", "provider_model");
        seed_partner_scorecard(
            &state,
            "can_p2",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state.clone());

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "done plan test", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap().to_string();

        let db = state.open_db().unwrap();
        cortex_storage::db::MixedModePlanStore::new(db.conn())
            .update_mixed_mode_plan_status(&plan_id, "done")
            .unwrap();

        let (status, _) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/cancel"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_execute_requires_confirm_execute() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "ex_p1", "Execute Partner", "provider_model");
        seed_partner_scorecard(
            &state,
            "ex_p1",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "execute test task", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap();

        let (status, _) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/execute"),
            Some(json!({"confirm_execute": false, "execution_mode": "mock"})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_execute_mock_updates_status_to_done() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "ex_p2", "Execute Partner 2", "provider_model");
        seed_partner_scorecard(
            &state,
            "ex_p2",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "mock execution task", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap();

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/execute"),
            Some(json!({"confirm_execute": true, "execution_mode": "mock"})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert_eq!(json["status"], "done");
        assert_eq!(json["prompt_execution"], false);
    }

    #[tokio::test]
    async fn test_execute_cancelled_plan_fails() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "ex_p3", "Execute Partner 3", "provider_model");
        seed_partner_scorecard(
            &state,
            "ex_p3",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "cancel then execute", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap();

        read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/cancel"),
            Some(json!({})),
        )
        .await;

        let (status, _) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/execute"),
            Some(json!({"confirm_execute": true, "execution_mode": "mock"})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn test_execute_configured_without_env_returns_not_enabled() {
        {
            let _guard = lock_env();
            // SAFETY: tests run with ENV_LOCK, no concurrent env access
            unsafe { std::env::remove_var("CORTEX_ENABLE_REAL_PROVIDERS") };
        }
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_partner_profile(&state, "ex_p4", "Execute Partner 4", "provider_model");
        seed_partner_scorecard(
            &state,
            "ex_p4",
            0.8,
            "synthetic_dev",
            "{\"task_success\":0.8}",
            None,
        );
        let app = build_router(state);

        let (_, create_json) = read_json_response(
            &app,
            Method::POST,
            "/api/matchmaker/create-plan",
            Some(json!({"task_summary": "configured exec test", "confirm_create": true})),
        )
        .await;
        let plan_id = create_json["plan_id"].as_str().unwrap();

        let (status, json) = read_json_response(
            &app,
            Method::POST,
            &format!("/api/matchmaker/plans/{plan_id}/execute"),
            Some(json!({"confirm_execute": true, "execution_mode": "configured"})),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["status"], "not_enabled");
    }

    fn seed_compact_snapshot(state: &DashboardState, invocation_id: &str, tool_id: &str) {
        let db = state.open_db().unwrap();
        let compact_json = r#"{"kind":"file_preview","files":["README.md"],"summary":"test"}"#;
        db.insert_dynamic_tool_invocation(
            invocation_id,
            tool_id,
            "done",
            "test",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
            Some(compact_json),
            Some(512),
            Some(1024),
            Some("snapshot"),
            Some("read_mode=snapshot, persisted compact envelope"),
            Some("cortex://project/file-preview/README.md"),
            Some(&format!("cortex://compact/tool-result/{invocation_id}")),
            "2026-05-10T12:00:00Z",
        )
        .unwrap();
    }

    #[tokio::test]
    async fn test_snapshot_status_returns_fields() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/tools/snapshots/status", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert!(
            json["total_snapshots"].is_number(),
            "total_snapshots missing"
        );
        assert!(json["retained_limit"].is_number(), "retained_limit missing");
        assert!(
            json["total_source_bytes"].is_number(),
            "total_source_bytes missing"
        );
        assert!(
            json["total_response_bytes"].is_number(),
            "total_response_bytes missing"
        );
        assert!(
            json["total_compact_json_bytes"].is_number(),
            "total_compact_json_bytes missing"
        );
        assert!(json["generated_at"].is_string(), "generated_at missing");
        assert!(!json.to_string().contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_snapshot_status_empty_db_counts_zero() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/tools/snapshots/status", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["total_snapshots"], 0);
        assert_eq!(json["total_compact_json_bytes"], 0);
    }

    #[tokio::test]
    async fn test_snapshot_recent_empty_db_returns_array() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/tools/snapshots/recent?limit=5",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert!(json["snapshots"].is_array(), "snapshots must be array");
        assert_eq!(json["snapshots"].as_array().unwrap().len(), 0);
        assert_eq!(json["count"], 0);
    }

    #[tokio::test]
    async fn test_snapshot_recent_limit_cap_does_not_error() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/tools/snapshots/recent?limit=999",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        assert!(json["snapshots"].is_array());
    }

    #[tokio::test]
    async fn test_snapshot_read_missing_id_returns_error() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/tools/snapshots/read?id=nonexistent-id-xyz",
            None,
        )
        .await;
        assert!(
            status == axum::http::StatusCode::NOT_FOUND || status == axum::http::StatusCode::OK,
            "status should be 404 or safe error"
        );
        let body = json.to_string();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
        assert!(!body.contains("sk-"));
        assert!(!body.contains(".env"));
    }

    #[tokio::test]
    async fn test_snapshot_read_no_id_param_returns_bad_request() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        let app = build_router(state);

        let (status, _json) =
            read_json_response(&app, Method::GET, "/api/tools/snapshots/read", None).await;
        assert!(
            status == axum::http::StatusCode::BAD_REQUEST
                || status == axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "missing id param should return 400 or 422, got {status}"
        );
    }

    #[tokio::test]
    async fn test_snapshot_recent_returns_seeded_snapshot() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_compact_snapshot(&state, "inv-abc-001", "project.files.read");
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/tools/snapshots/recent?limit=5",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["ok"], true);
        let snapshots = json["snapshots"].as_array().unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0]["id"], "inv-abc-001");
        assert_eq!(snapshots[0]["tool_id"], "project.files.read");
        assert_eq!(snapshots[0]["read_mode"], "snapshot");
        assert!(
            snapshots[0]["read_stability_note"]
                .as_str()
                .unwrap()
                .contains("persisted compact snapshot envelope")
        );
        assert!(snapshots[0]["compact_json_bytes"].as_i64().unwrap_or(0) > 0);
        assert!(
            snapshots[0]["snapshot_uri"]
                .as_str()
                .unwrap()
                .starts_with("cortex://compact/")
        );
        assert!(
            snapshots[0]["live_uri"]
                .as_str()
                .unwrap()
                .starts_with("cortex://project/")
        );
        assert_eq!(json["count"], 1);
    }

    #[tokio::test]
    async fn test_snapshot_read_returns_seeded_snapshot() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_compact_snapshot(&state, "inv-abc-002", "project.search_text");
        let app = build_router(state);

        let (status, json) = read_json_response(
            &app,
            Method::GET,
            "/api/tools/snapshots/read?id=inv-abc-002",
            None,
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["id"], "inv-abc-002");
        assert_eq!(json["tool_id"], "project.search_text");
        assert_eq!(json["read_mode"], "snapshot");
        assert!(json["compact_json_bytes"].as_i64().unwrap_or(0) > 0);
        assert!(json["compact_result"].is_object());
    }

    #[tokio::test]
    async fn test_snapshot_status_reflects_seeded_snapshot() {
        let tmp = TempDir::new().unwrap();
        let state = test_state(&tmp);
        seed_compact_snapshot(&state, "inv-abc-003", "project.files.read");
        let app = build_router(state);

        let (status, json) =
            read_json_response(&app, Method::GET, "/api/tools/snapshots/status", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json["total_snapshots"], 1);
        assert!(json["total_compact_json_bytes"].as_i64().unwrap_or(0) > 0);
        assert!(json["newest_created_at"].is_string());
    }
}
