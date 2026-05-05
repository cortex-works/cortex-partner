use std::path::PathBuf;

use axum::{
    Router,
    routing::{get, post},
};

mod handlers;
mod response;
mod routes;
mod security;
mod state;

pub use routes::route_lines;
pub use security::validate_bind_host;
pub use state::DashboardState;

use handlers::{
    get_arena_runs, get_cache_status, get_cli_engine_validations, get_cli_engines,
    get_config_status, get_council_plans, get_dashboard_asset, get_dashboard_root, get_partners,
    get_providers, get_setup_cli_engines, get_setup_providers, get_status, get_tools, not_found,
    post_cache_refresh, post_cli_engine_probe, post_config_validate, post_setup_cache_refresh,
    post_setup_cli_probe, post_setup_config_validate,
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
        .route("/api/cli-engines", get(get_cli_engines))
        .route(
            "/api/cli-engines/validations",
            get(get_cli_engine_validations),
        )
        .route("/api/tools", get(get_tools))
        .route("/api/partners", get(get_partners))
        .route("/api/arena/runs", get(get_arena_runs))
        .route("/api/council/plans", get(get_council_plans))
        .route("/api/cache/status", get(get_cache_status))
        .route("/api/config/validate", post(post_config_validate))
        .route("/api/cli-engines/probe", post(post_cli_engine_probe))
        .route("/api/cache/refresh", post(post_cache_refresh))
        .route("/api/setup/providers", get(get_setup_providers))
        .route("/api/setup/cli-engines", get(get_setup_cli_engines))
        .route(
            "/api/setup/config/validate",
            post(post_setup_config_validate),
        )
        .route("/api/setup/cli-engines/probe", post(post_setup_cli_probe))
        .route("/api/setup/cache/refresh", post(post_setup_cache_refresh))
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
    use cortex_storage::db::{CliEngineValidationStore, Database};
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
            "/api/cache/status",
            "/api/setup/providers",
            "/api/setup/cli-engines",
        ] {
            let (status, json) = read_json_response(&app, Method::GET, path, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "path {path}");
            assert!(json.is_object(), "path {path}");
            assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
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
        assert_eq!(registered_routes().len(), 18);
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
}
