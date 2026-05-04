use std::{path::PathBuf, time::Instant};

use anyhow::bail;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::Utc;
use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::tool_broker::{ToolSafetyClass, local_readonly_tools};
use cortex_storage::db::{
    ArenaStore, CliEngineValidationStore, CouncilStore, Database, PartnerStore,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::cors::{AllowOrigin, CorsLayer};

const MAX_TEXT_FIELD: usize = 160;

pub const DEFAULT_DASHBOARD_HOST: &str = "127.0.0.1";
pub const DEFAULT_DASHBOARD_PORT: u16 = 8787;

#[derive(Clone)]
pub struct DashboardRoute {
    pub method: &'static str,
    pub path: &'static str,
}

const ROUTES: &[DashboardRoute] = &[
    DashboardRoute {
        method: "GET",
        path: "/api/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/config/status",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/providers",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cli-engines/validations",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/tools",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/partners",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/arena/runs",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/council/plans",
    },
    DashboardRoute {
        method: "GET",
        path: "/api/cache/status",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/config/validate",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cli-engines/probe",
    },
    DashboardRoute {
        method: "POST",
        path: "/api/cache/refresh",
    },
];

#[derive(Clone)]
pub struct DashboardState {
    pub started_at: Instant,
    pub db_path: PathBuf,
    pub allow_lan: bool,
}

impl DashboardState {
    pub fn new(db_path: PathBuf, allow_lan: bool) -> Self {
        Self {
            started_at: Instant::now(),
            db_path,
            allow_lan,
        }
    }
}

#[derive(Debug)]
pub struct ApiError {
    status_code: StatusCode,
    message: String,
}

impl ApiError {
    pub fn new(status_code: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status_code,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status_code,
            Json(json!({
                "ok": false,
                "status": "error",
                "error": self.message,
            })),
        )
            .into_response()
    }
}

pub fn registered_routes() -> &'static [DashboardRoute] {
    ROUTES
}

pub fn is_local_bind_host(host: &str) -> bool {
    let lowered = host.trim().to_ascii_lowercase();
    matches!(
        lowered.as_str(),
        "127.0.0.1" | "localhost" | "::1" | "[::1]"
    )
}

pub fn validate_bind_host(host: &str, allow_lan: bool) -> anyhow::Result<()> {
    if is_local_bind_host(host) || allow_lan {
        return Ok(());
    }
    bail!(
        "refusing non-local bind host '{host}' without --allow-lan (allowed by default: 127.0.0.1, localhost, ::1)"
    )
}

pub async fn serve_dashboard(
    db_path: PathBuf,
    host: String,
    port: u16,
    allow_lan: bool,
) -> anyhow::Result<()> {
    validate_bind_host(&host, allow_lan)?;

    let state = DashboardState::new(db_path, allow_lan);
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
        .fallback(not_found)
        .layer(cors_layer())
        .with_state(state)
}

fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            is_localhost_origin(origin)
        }))
}

fn is_localhost_origin(origin: &HeaderValue) -> bool {
    let Ok(origin_str) = origin.to_str() else {
        return false;
    };
    let lowered = origin_str.to_ascii_lowercase();
    lowered.starts_with("http://localhost")
        || lowered.starts_with("https://localhost")
        || lowered.starts_with("http://127.0.0.1")
        || lowered.starts_with("https://127.0.0.1")
        || lowered.starts_with("http://[::1]")
        || lowered.starts_with("https://[::1]")
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

fn env_enabled(var: &str) -> bool {
    std::env::var(var)
        .map(|value| {
            let lowered = value.trim().to_ascii_lowercase();
            lowered == "1" || lowered == "true" || lowered == "yes" || lowered == "on"
        })
        .unwrap_or(false)
}

fn cap_text(value: Option<String>) -> Option<String> {
    value.map(|text| text.chars().take(MAX_TEXT_FIELD).collect())
}

fn open_db_for_state(state: &DashboardState) -> Result<Database, ApiError> {
    if let Some(parent) = state.db_path.parent()
        && let Err(error) = std::fs::create_dir_all(parent)
    {
        return Err(ApiError::internal(format!(
            "failed to create data directory: {error}"
        )));
    }

    let db = Database::open(&state.db_path)
        .map_err(|error| ApiError::internal(format!("failed to open database: {error}")))?;
    db.migrate()
        .map_err(|error| ApiError::internal(format!("failed to migrate database: {error}")))?;
    Ok(db)
}

async fn get_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "app": "cortex-partner",
        "version": env!("CARGO_PKG_VERSION"),
        "timestamp": Utc::now().to_rfc3339(),
        "uptime_seconds": state.started_at.elapsed().as_secs(),
        "db_path": state.db_path.display().to_string(),
        "feature_flags": {
            "dashboard_api": true,
            "allow_lan": state.allow_lan,
            "real_providers_enabled": env_enabled("CORTEX_ENABLE_REAL_PROVIDERS"),
            "ollama_enabled": env_enabled("CORTEX_ENABLE_OLLAMA"),
            "cli_engines_enabled": env_enabled("CORTEX_ENABLE_CLI_ENGINES"),
        }
    })))
}

async fn get_config_status() -> Result<Json<serde_json::Value>, ApiError> {
    let mut warnings = Vec::new();

    let provider_result = crate::load_registry();
    let (provider_loaded, provider_count, provider_error) = match provider_result {
        Ok(registry) => {
            let count = registry.list_provider_cards().len();
            (true, count, None)
        }
        Err(error) => {
            warnings.push("provider config failed to load".to_string());
            (
                false,
                0,
                Some(cap_text(Some(error.to_string())).unwrap_or_default()),
            )
        }
    };

    let cli_result = crate::load_cli_engine_registry();
    let (cli_loaded, cli_count, cli_error, cli_warnings) = match cli_result {
        Ok(registry) => {
            let warning_lines = registry
                .warnings()
                .iter()
                .map(|warning| warning.chars().take(MAX_TEXT_FIELD).collect::<String>())
                .collect::<Vec<_>>();
            (true, registry.list().len(), None, warning_lines)
        }
        Err(error) => {
            warnings.push("cli engine config failed to load".to_string());
            (
                false,
                0,
                Some(cap_text(Some(error.to_string())).unwrap_or_default()),
                Vec::new(),
            )
        }
    };

    let status = if provider_loaded && cli_loaded {
        "ok"
    } else {
        "degraded"
    };

    Ok(Json(json!({
        "ok": true,
        "status": status,
        "provider_config": {
            "loaded": provider_loaded,
            "provider_count": provider_count,
            "error": provider_error,
        },
        "cli_engine_config": {
            "loaded": cli_loaded,
            "engine_count": cli_count,
            "error": cli_error,
            "warnings": cli_warnings,
        },
        "warnings": warnings,
    })))
}

async fn get_providers() -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_registry()
        .map_err(|error| ApiError::internal(format!("failed to load providers: {error}")))?;

    let providers = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| {
            let api_key_present = card
                .provider
                .api_key_env
                .as_ref()
                .map(|name| std::env::var(name).is_ok())
                .unwrap_or(false);
            json!({
                "provider_id": card.provider.provider_id.to_string(),
                "display_name": card.provider.display_name,
                "kind": format!("{:?}", card.provider.kind).to_ascii_lowercase(),
                "model_count": card.provider.models.len(),
                "api_key_env": card.provider.api_key_env,
                "api_key_present": api_key_present,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "providers": providers,
    })))
}

async fn get_cli_engines() -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;

    let engines = registry
        .list()
        .into_iter()
        .map(|config| {
            let probe = CliProcessRunner::probe(config);
            json!({
                "engine_id": config.engine_id,
                "display_name": config.display_name,
                "kind": format!("{:?}", config.kind).to_ascii_lowercase(),
                "enabled": config.enabled,
                "executable": config.executable,
                "available": probe.available,
                "version": probe.version,
                "safety_status": probe.safety_status,
                "reason": cap_text(probe.reason),
                "warnings": probe.warnings.into_iter().map(|w| w.chars().take(MAX_TEXT_FIELD).collect::<String>()).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "engines": engines,
    })))
}

async fn get_cli_engine_validations(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = CliEngineValidationStore::new(db.conn());
    let rows = store
        .list_cli_engine_validations(50)
        .map_err(|error| ApiError::internal(format!("failed to list validations: {error}")))?;

    let validations = rows
        .into_iter()
        .map(|row| {
            json!({
                "validation_id": row.validation_id,
                "engine_id": row.engine_id,
                "validation_level": row.validation_level,
                "version": row.version,
                "executable_available": row.executable_available,
                "probe_status": row.probe_status,
                "prompt_smoke_status": row.prompt_status,
                "mutation_guard_status": row.mutation_guard_status,
                "latency_ms": row.latency_ms,
                "created_at": row.created_at,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "validations": validations,
    })))
}

async fn get_tools() -> Result<Json<serde_json::Value>, ApiError> {
    let tools = local_readonly_tools()
        .into_iter()
        .map(|tool| {
            let read_only = matches!(tool.safety_class, ToolSafetyClass::ReadOnly);
            json!({
                "tool_id": tool.tool_id,
                "description": tool.description,
                "safety_class": format!("{:?}", tool.safety_class).to_ascii_lowercase(),
                "read_only": read_only,
                "input_schema": tool.input_schema,
                "output_schema": tool.output_schema,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "tools": tools,
    })))
}

async fn get_partners(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = PartnerStore::new(db.conn());
    let rows = store
        .list_partners_with_scores(100)
        .map_err(|error| ApiError::internal(format!("failed to list partners: {error}")))?;

    let partners = rows
        .into_iter()
        .map(|row| {
            json!({
                "partner_id": row.partner_id,
                "display_name": row.display_name,
                "latest_suite_id": row.latest_suite_id,
                "latest_overall_score": row.overall_score,
                "latest_score_source": row.source,
                "latest_score_updated_at": row.updated_at,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "partners": partners,
    })))
}

async fn get_arena_runs(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = ArenaStore::new(db.conn());
    let runs = store
        .list_runs(20)
        .map_err(|error| ApiError::internal(format!("failed to list arena runs: {error}")))?;

    let arena_runs = runs
        .into_iter()
        .map(|run| {
            json!({
                "arena_run_id": run.arena_run_id,
                "suite_id": run.suite_id,
                "status": run.status,
                "project_id": run.project_id,
                "created_at": run.created_at,
                "updated_at": run.updated_at,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "arena_runs": arena_runs,
    })))
}

async fn get_council_plans(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = CouncilStore::new(db.conn());
    let plans = store
        .list_plans(None, 20)
        .map_err(|error| ApiError::internal(format!("failed to list council plans: {error}")))?;

    let council_plans = plans
        .into_iter()
        .map(|plan| {
            json!({
                "plan_id": plan.plan_id,
                "status": plan.status,
                "role": plan.role,
                "complexity": plan.complexity,
                "dry_run": plan.dry_run,
                "execution_mode": plan.execution_mode,
                "created_at": plan.created_at,
                "updated_at": plan.updated_at,
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "council_plans": council_plans,
    })))
}

async fn get_cache_status() -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "enabled": false,
        "memory_cache": "planned",
        "sqlite_kv_cache": "planned",
        "lancedb_semantic_memory": "optional_future",
    })))
}

async fn post_config_validate() -> Result<Json<serde_json::Value>, ApiError> {
    let provider_result = crate::load_registry();
    let cli_result = crate::load_cli_engine_registry();

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let provider_loaded = match provider_result {
        Ok(_) => true,
        Err(error) => {
            errors.push(cap_text(Some(error.to_string())).unwrap_or_default());
            false
        }
    };

    let cli_loaded = match cli_result {
        Ok(registry) => {
            warnings.extend(
                registry
                    .warnings()
                    .iter()
                    .map(|warning| warning.chars().take(MAX_TEXT_FIELD).collect::<String>()),
            );
            true
        }
        Err(error) => {
            errors.push(cap_text(Some(error.to_string())).unwrap_or_default());
            false
        }
    };

    let status = if errors.is_empty() { "ok" } else { "degraded" };

    Ok(Json(json!({
        "ok": true,
        "status": status,
        "provider_config_loaded": provider_loaded,
        "cli_engine_config_loaded": cli_loaded,
        "warnings": warnings,
        "errors": errors,
    })))
}

#[derive(Debug, Deserialize)]
struct CliEngineProbeRequest {
    engine_id: String,
}

async fn post_cli_engine_probe(
    Json(payload): Json<CliEngineProbeRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;

    let Some(engine) = registry
        .list()
        .into_iter()
        .find(|config| config.engine_id == payload.engine_id)
    else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            format!("unknown engine_id: {}", payload.engine_id),
        ));
    };

    let probe = CliProcessRunner::probe(engine);
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "engine_id": probe.engine_id,
        "available": probe.available,
        "version": probe.version,
        "safety_status": probe.safety_status,
        "reason": cap_text(probe.reason),
        "warnings": probe.warnings.into_iter().map(|w| w.chars().take(MAX_TEXT_FIELD).collect::<String>()).collect::<Vec<_>>(),
        "latency_ms": probe.latency_ms,
        "prompt_execution": false,
    })))
}

async fn post_cache_refresh() -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "message": "cache layer planned",
    })))
}

async fn not_found() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "ok": false,
            "status": "not_found",
            "error": "route not found"
        })),
    )
}

#[derive(Debug, Serialize)]
pub struct DashboardRouteLine {
    pub method: &'static str,
    pub path: &'static str,
}

pub fn route_lines() -> Vec<DashboardRouteLine> {
    registered_routes()
        .iter()
        .map(|route| DashboardRouteLine {
            method: route.method,
            path: route.path,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{self, Body},
        http::Request,
    };
    use cortex_core::types::CliEngineConfig;
    use cortex_storage::db::CliEngineValidationStore;
    use tempfile::TempDir;
    use tower::util::ServiceExt;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    ) -> (StatusCode, serde_json::Value) {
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

    #[test]
    fn test_local_bind_host_rules() {
        assert!(is_local_bind_host("127.0.0.1"));
        assert!(is_local_bind_host("localhost"));
        assert!(is_local_bind_host("::1"));
        assert!(!is_local_bind_host("0.0.0.0"));
    }

    #[test]
    fn test_non_local_bind_requires_allow_lan() {
        assert!(validate_bind_host("0.0.0.0", false).is_err());
        assert!(validate_bind_host("0.0.0.0", true).is_ok());
    }

    #[test]
    fn test_localhost_origin_predicate() {
        assert!(is_localhost_origin(&HeaderValue::from_static(
            "http://localhost:3000"
        )));
        assert!(is_localhost_origin(&HeaderValue::from_static(
            "http://127.0.0.1:5173"
        )));
        assert!(!is_localhost_origin(&HeaderValue::from_static(
            "https://example.com"
        )));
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
        ] {
            let (status, json) = read_json_response(&app, Method::GET, path, None).await;
            assert_eq!(status, StatusCode::OK, "path {path}");
            assert!(json.is_object(), "path {path}");
            assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        }
    }

    #[test]
    fn test_provider_endpoint_does_not_leak_env_value() {
        let _lock = ENV_LOCK.lock().unwrap();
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
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert!(json.get("provider_config_loaded").is_some());
        assert!(json.get("cli_engine_config_loaded").is_some());
    }

    #[test]
    fn test_post_cli_probe_missing_executable_returns_clean_json() {
        let _lock = ENV_LOCK.lock().unwrap();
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

        assert_eq!(status, StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("prompt_execution"),
            Some(&serde_json::Value::Bool(false))
        );
        assert_eq!(json.get("available"), Some(&serde_json::Value::Bool(false)));

        let body = serde_json::to_string(&json).unwrap();
        assert!(!body.contains("SECRET_SHOULD_NOT_APPEAR"));
    }

    #[tokio::test]
    async fn test_post_cache_refresh_placeholder() {
        let tmp = TempDir::new().unwrap();
        let app = build_router(test_state(&tmp));

        let (status, json) =
            read_json_response(&app, Method::POST, "/api/cache/refresh", Some(json!({}))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json.get("ok"), Some(&serde_json::Value::Bool(true)));
        assert_eq!(
            json.get("message"),
            Some(&serde_json::Value::String(
                "cache layer planned".to_string()
            ))
        );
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
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            json.get("status"),
            Some(&serde_json::Value::String("not_found".to_string()))
        );
    }
}
