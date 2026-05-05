use std::{
    path::{Component, Path, PathBuf},
    time::Duration,
};

use axum::{
    Json,
    extract::{Path as AxumPath, Query, State},
    http::{StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};
use chrono::Utc;
use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::classifier::classify_task;
use cortex_core::tool_broker::{ToolSafetyClass, local_readonly_tools};
use cortex_core::types::PartnerScoreDimensions;
use cortex_core::valve::hash_input;
use cortex_storage::{
    cache_store::CacheStore,
    db::{ArenaStore, CliEngineValidationStore, CouncilStore, PartnerStore},
};
use serde::Deserialize;
use serde_json::json;

use crate::dashboard_api::{
    response::ApiError,
    security::{cap_text, env_enabled},
    state::DashboardState,
};

const CACHE_NS: &str = "dashboard";
const BENCHMARK_NS: &str = "benchmark";
const MATCH_NS: &str = "matchmaker";

fn durable_cache_get(state: &DashboardState, key: &str) -> Option<serde_json::Value> {
    let db = state.open_db().ok()?;
    let store = CacheStore::new(db.conn());
    let entry = store.get_if_not_expired(CACHE_NS, key).ok()??;
    serde_json::from_str(&entry.value_json).ok()
}

fn durable_cache_put(state: &DashboardState, key: &str, value: &serde_json::Value, ttl_secs: i64) {
    let Ok(db) = state.open_db() else { return };
    let Ok(json_str) = serde_json::to_string(value) else {
        return;
    };
    let _ = CacheStore::new(db.conn()).put(CACHE_NS, key, &json_str, None, Some(ttl_secs));
}

fn web_dist_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("apps")
        .join("web")
        .join("dist")
}

fn fallback_dashboard_html() -> String {
    "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>Cortex Dashboard</title></head><body><main><h1>Cortex Browser Dashboard</h1><p>Dashboard assets not found. Run <code>npm run build</code> in <code>apps/web</code>.</p><p>API is available at <a href=\"/api/status\">/api/status</a>.</p></main></body></html>".to_string()
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("js") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("html") => "text/html; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn sanitize_relative_path(raw: &str) -> Option<PathBuf> {
    let mut clean = PathBuf::new();
    for component in Path::new(raw).components() {
        match component {
            Component::Normal(seg) => clean.push(seg),
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    Some(clean)
}

async fn serve_dashboard_root() -> Response {
    let index_path = web_dist_dir().join("index.html");
    if let Ok(contents) = tokio::fs::read_to_string(index_path).await {
        return Html(contents).into_response();
    }
    Html(fallback_dashboard_html()).into_response()
}

async fn serve_dashboard_asset(asset_path: &str) -> Response {
    let Some(clean_path) = sanitize_relative_path(asset_path) else {
        return (StatusCode::NOT_FOUND, Html("asset not found")).into_response();
    };

    let full_path = web_dist_dir().join("assets").join(clean_path);
    match tokio::fs::read(&full_path).await {
        Ok(contents) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type_for_path(&full_path))],
            contents,
        )
            .into_response(),
        Err(_) => (StatusCode::NOT_FOUND, Html("asset not found")).into_response(),
    }
}

fn open_db_for_state(state: &DashboardState) -> Result<cortex_storage::db::Database, ApiError> {
    state
        .open_db()
        .map_err(|error| ApiError::internal(format!("{error}")))
}

pub async fn get_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "status_snapshot";
    const MEM_TTL: Duration = Duration::from_secs(1);
    const DB_TTL: i64 = 5;

    if let Some(v) = state.cache_get_json(CACHE_NS, KEY) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, KEY) {
        state.cache_put_json(CACHE_NS, KEY, &v, MEM_TTL);
        return Ok(Json(v));
    }

    let value = json!({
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
    });
    state.cache_put_json(CACHE_NS, KEY, &value, MEM_TTL);
    durable_cache_put(&state, KEY, &value, DB_TTL);
    Ok(Json(value))
}

pub async fn get_dashboard_root() -> impl IntoResponse {
    serve_dashboard_root().await
}

pub async fn get_dashboard_asset(AxumPath(path): AxumPath<String>) -> impl IntoResponse {
    serve_dashboard_asset(&path).await
}

pub async fn get_config_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "config_snapshot";
    const MEM_TTL: Duration = Duration::from_secs(10);
    const DB_TTL: i64 = 60;

    if let Some(v) = state.cache_get_json(CACHE_NS, KEY) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, KEY) {
        state.cache_put_json(CACHE_NS, KEY, &v, MEM_TTL);
        return Ok(Json(v));
    }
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
                .map(|warning| cap_text(Some(warning.to_string())).unwrap_or_default())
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

    let value = json!({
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
    });
    state.cache_put_json(CACHE_NS, KEY, &value, MEM_TTL);
    durable_cache_put(&state, KEY, &value, DB_TTL);
    Ok(Json(value))
}

pub async fn get_providers(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "provider_summary";
    const MEM_TTL: Duration = Duration::from_secs(10);
    const DB_TTL: i64 = 60;

    if let Some(v) = state.cache_get_json(CACHE_NS, KEY) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, KEY) {
        state.cache_put_json(CACHE_NS, KEY, &v, MEM_TTL);
        return Ok(Json(v));
    }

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

    let value = json!({
        "ok": true,
        "status": "ok",
        "providers": providers,
    });
    state.cache_put_json(CACHE_NS, KEY, &value, MEM_TTL);
    durable_cache_put(&state, KEY, &value, DB_TTL);
    Ok(Json(value))
}

pub async fn get_cli_engines(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "cli_engine_summary";
    const MEM_TTL: Duration = Duration::from_secs(10);

    if let Some(v) = state.cache_get_json(CACHE_NS, KEY) {
        return Ok(Json(v));
    }

    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;
    let db = open_db_for_state(&state)?;
    let validation_store = CliEngineValidationStore::new(db.conn());

    let engines = registry
        .list()
        .into_iter()
        .map(|config| -> Result<serde_json::Value, ApiError> {
            let latest_validation = validation_store
                .latest_cli_engine_validation(&config.engine_id)
                .map_err(|error| {
                    ApiError::internal(format!("failed to load engine validations: {error}"))
                })?;

            let (validation_level, version, last_probe_status, last_probe_at, probe_required) =
                if let Some(row) = latest_validation {
                    let probe_status = row.probe_status;
                    let probe_required = probe_status != "ok";
                    (
                        Some(row.validation_level),
                        row.version,
                        Some(probe_status),
                        Some(row.created_at),
                        probe_required,
                    )
                } else {
                    (None, None, None, None, true)
                };

            Ok(json!({
                "engine_id": config.engine_id,
                "display_name": config.display_name,
                "kind": format!("{:?}", config.kind).to_ascii_lowercase(),
                "enabled": config.enabled,
                "executable": config.executable,
                "validation_level": validation_level,
                "version": version,
                "last_probe_status": last_probe_status,
                "last_probe_at": last_probe_at,
                "probe_required": probe_required,
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

    let value = json!({
        "ok": true,
        "status": "ok",
        "engines": engines,
    });
    state.cache_put_json(CACHE_NS, KEY, &value, MEM_TTL);
    Ok(Json(value))
}

pub async fn get_cli_engine_validations(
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

pub async fn get_tools(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "tool_catalog_summary";
    const MEM_TTL: Duration = Duration::from_secs(60);
    const DB_TTL: i64 = 300;

    if let Some(v) = state.cache_get_json(CACHE_NS, KEY) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, KEY) {
        state.cache_put_json(CACHE_NS, KEY, &v, MEM_TTL);
        return Ok(Json(v));
    }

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

    let value = json!({
        "ok": true,
        "status": "ok",
        "tools": tools,
    });
    state.cache_put_json(CACHE_NS, KEY, &value, MEM_TTL);
    durable_cache_put(&state, KEY, &value, DB_TTL);
    Ok(Json(value))
}

pub async fn get_partners(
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

pub async fn get_arena_runs(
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

pub async fn get_council_plans(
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

pub async fn get_cache_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mem_stats = state.cache.stats();

    let (sqlite_enabled, sqlite_total, sqlite_by_ns, sqlite_expired) =
        if let Ok(db) = state.open_db() {
            let store = CacheStore::new(db.conn());
            let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let ns_counts = store.count_by_namespace().unwrap_or_default();
            let expired = store.count_expired(&now).unwrap_or(0);
            let total: i64 = ns_counts.iter().map(|(_, c)| c).sum();
            let mut ns_map = serde_json::Map::new();
            for (ns, count) in ns_counts {
                ns_map.insert(ns, json!(count));
            }
            (true, total, serde_json::Value::Object(ns_map), expired)
        } else {
            (
                false,
                0i64,
                serde_json::Value::Object(serde_json::Map::new()),
                0i64,
            )
        };

    let last_refresh_at = state
        .last_cache_refresh_at
        .lock()
        .ok()
        .and_then(|g| g.clone());

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "memory_cache": {
            "enabled": true,
            "entries": mem_stats.entries,
            "hits": mem_stats.hits,
            "misses": mem_stats.misses,
            "expired": mem_stats.expired,
            "puts": mem_stats.puts,
        },
        "sqlite_kv_cache": {
            "enabled": sqlite_enabled,
            "total_entries": sqlite_total,
            "entries_by_namespace": sqlite_by_ns,
            "expired_count": sqlite_expired,
        },
        "lancedb_semantic_memory": "optional_future",
        "last_refresh_at": last_refresh_at,
    })))
}

pub async fn post_config_validate() -> Result<Json<serde_json::Value>, ApiError> {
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
                    .map(|warning| cap_text(Some(warning.to_string())).unwrap_or_default()),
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
pub struct CliEngineProbeRequest {
    pub engine_id: String,
}

pub async fn post_cli_engine_probe(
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
        "warnings": probe.warnings.into_iter().map(|w| cap_text(Some(w)).unwrap_or_default()).collect::<Vec<_>>(),
        "latency_ms": probe.latency_ms,
        "prompt_execution": false,
    })))
}

pub async fn post_cache_refresh(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.cache.clear_namespace(CACHE_NS);
    state.cache.clear_namespace(BENCHMARK_NS);
    state.cache.clear_namespace(MATCH_NS);

    let sqlite_expired_purged = if let Ok(db) = state.open_db() {
        let store = CacheStore::new(db.conn());
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        store.purge_expired(&now).unwrap_or(0)
    } else {
        0
    };

    let refreshed_at = Utc::now().to_rfc3339();
    if let Ok(mut guard) = state.last_cache_refresh_at.lock() {
        *guard = Some(refreshed_at.clone());
    }

    let mem_stats = state.cache.stats();
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "memory_cleared": true,
        "sqlite_expired_purged": sqlite_expired_purged,
        "refreshed_at": refreshed_at,
        "memory_entries_remaining": mem_stats.entries,
        "updated_cache_namespaces": ["dashboard", "benchmark", "matchmaker"],
    })))
}

const SETUP_NS: &str = "setup";

fn provider_status(
    kind: &cortex_core::types::ProviderKind,
    api_key_env: Option<&str>,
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
        _ => match api_key_env {
            Some(env) if std::env::var(env).is_ok() => "ready",
            Some(_) => "missing_api_key",
            None => "unknown",
        },
    }
}

fn provider_setup_hint(status: &str, api_key_env: Option<&str>) -> String {
    match status {
        "ready" => "Provider is ready.".to_string(),
        "missing_api_key" => {
            if let Some(env) = api_key_env {
                format!("Set the env var: export {env}=<your_key>")
            } else {
                "Set the required API key env var.".to_string()
            }
        }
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
        "openrouter_free" | "openrouter" => Some("https://openrouter.ai/docs"),
        "openai" => Some("https://platform.openai.com/api-keys"),
        "anthropic" => Some("https://docs.anthropic.com/en/api"),
        "ollama" => Some("https://ollama.com/"),
        _ => None,
    }
}

pub async fn get_setup_providers(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "provider_setup";
    const MEM_TTL: Duration = Duration::from_secs(10);

    if let Some(v) = state.cache_get_json(SETUP_NS, KEY) {
        return Ok(Json(v));
    }

    let registry = crate::load_registry()
        .map_err(|error| ApiError::internal(format!("failed to load providers: {error}")))?;

    let mut providers_ready: usize = 0;
    let mut providers_missing: usize = 0;

    let providers = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| {
            let api_key_env = card.provider.api_key_env.as_deref();
            let api_key_present = api_key_env
                .map(|env| std::env::var(env).is_ok())
                .unwrap_or(false);
            let status = provider_status(&card.provider.kind, api_key_env, card.provider.enabled);
            let hint = provider_setup_hint(status, api_key_env);
            let export_cmd = provider_export_template(api_key_env);
            let docs_url = provider_docs_url(&card.provider.provider_id.0);

            if status == "ready" {
                providers_ready += 1;
            } else if status == "missing_api_key" {
                providers_missing += 1;
            }

            json!({
                "provider_id": card.provider.provider_id.to_string(),
                "display_name": card.provider.display_name,
                "kind": format!("{:?}", card.provider.kind).to_ascii_lowercase(),
                "model_count": card.provider.models.len(),
                "enabled": card.provider.enabled,
                "api_key_env": api_key_env,
                "api_key_present": api_key_present,
                "status": status,
                "setup_hint": hint,
                "export_command_template": export_cmd,
                "docs_url": docs_url,
                "warnings": serde_json::Value::Array(vec![]),
            })
        })
        .collect::<Vec<_>>();

    let actions_required = providers_missing;

    let value = json!({
        "ok": true,
        "status": "ok",
        "providers": providers,
        "summary": {
            "providers_ready": providers_ready,
            "providers_missing": providers_missing,
            "actions_required": actions_required,
        },
    });
    state.cache_put_json(SETUP_NS, KEY, &value, MEM_TTL);
    Ok(Json(value))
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
        Some(_) => {
            let avail = executable_available.unwrap_or(false);
            let probe_ok = probe_status.map(|s| s == "ok").unwrap_or(false);
            if !avail || !probe_ok {
                "missing_executable"
            } else if validation_level == Some("mutation_guard") {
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
            "Run probe to verify: POST /api/setup/cli-engines/probe with engine_id.".to_string()
        }
        "prompt_validation_optional" => {
            "Probe passed. Prompt validation is optional and must be run manually.".to_string()
        }
        "disabled" => "Enable this engine in config to use it.".to_string(),
        _ => "Check CLI engine configuration.".to_string(),
    }
}

pub async fn get_setup_cli_engines(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "cli_engine_setup";
    const MEM_TTL: Duration = Duration::from_secs(15);

    if let Some(v) = state.cache_get_json(SETUP_NS, KEY) {
        return Ok(Json(v));
    }

    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;
    let db = open_db_for_state(&state)?;
    let validation_store = cortex_storage::db::CliEngineValidationStore::new(db.conn());

    let mut engines_ready: usize = 0;
    let mut engines_missing: usize = 0;

    let engines = registry
        .list()
        .into_iter()
        .map(|config| -> Result<serde_json::Value, ApiError> {
            let latest = validation_store
                .latest_cli_engine_validation(&config.engine_id)
                .map_err(|error| {
                    ApiError::internal(format!("failed to load engine validations: {error}"))
                })?;

            let (validation_level, version, probe_status, executable_available) =
                if let Some(row) = &latest {
                    (
                        Some(row.validation_level.as_str()),
                        row.version.as_deref(),
                        Some(row.probe_status.as_str()),
                        Some(row.executable_available),
                    )
                } else {
                    (None, None, None, None)
                };

            let status = cli_engine_status(
                config.enabled,
                validation_level,
                probe_status,
                executable_available,
            );
            let hint = cli_engine_setup_hint(status, &config.executable);

            if status == "ready" {
                engines_ready += 1;
            } else if status == "missing_executable" {
                engines_missing += 1;
            }

            let probe_cmd = format!("{} --version", config.executable);
            let validation_cmd = format!("{} --version (probe_only validation)", config.executable);
            let prompt_validation_cmd = format!(
                "POST /api/setup/cli-engines/probe {{\"engine_id\":\"{}\"}} (opt-in only)",
                config.engine_id
            );

            Ok(json!({
                "engine_id": config.engine_id,
                "display_name": config.display_name,
                "kind": format!("{:?}", config.kind).to_ascii_lowercase(),
                "enabled": config.enabled,
                "executable": config.executable,
                "executable_available": executable_available,
                "validation_level": validation_level,
                "version": version,
                "status": status,
                "probe_command_template": probe_cmd,
                "validation_command_template": validation_cmd,
                "prompt_validation_command_template": prompt_validation_cmd,
                "setup_hint": cap_text(Some(hint)).unwrap_or_default(),
                "warnings": serde_json::Value::Array(vec![]),
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

    let actions_required = engines_missing;

    let value = json!({
        "ok": true,
        "status": "ok",
        "engines": engines,
        "summary": {
            "engines_ready": engines_ready,
            "engines_missing": engines_missing,
            "actions_required": actions_required,
        },
    });
    state.cache_put_json(SETUP_NS, KEY, &value, MEM_TTL);
    Ok(Json(value))
}

pub async fn post_setup_config_validate(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let provider_result = crate::load_registry();
    let cli_result = crate::load_cli_engine_registry();

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let provider_loaded = match provider_result {
        Ok(reg) => {
            let ready = reg
                .list_provider_cards()
                .into_iter()
                .filter(|card| {
                    card.provider.enabled
                        && card
                            .provider
                            .api_key_env
                            .as_deref()
                            .map(|e| std::env::var(e).is_ok())
                            .unwrap_or(true)
                })
                .count();
            let _ = ready;
            true
        }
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
                    .map(|w| cap_text(Some(w.to_string())).unwrap_or_default()),
            );
            true
        }
        Err(error) => {
            errors.push(cap_text(Some(error.to_string())).unwrap_or_default());
            false
        }
    };

    let status = if errors.is_empty() { "ok" } else { "degraded" };
    let next_step = if errors.is_empty() {
        "Configuration loaded. Visit /api/setup/providers to review setup status."
    } else {
        "Fix configuration errors listed in 'errors'."
    };

    state.cache.clear_namespace(SETUP_NS);

    Ok(Json(json!({
        "ok": true,
        "status": status,
        "summary": {
            "provider_config_loaded": provider_loaded,
            "cli_engine_config_loaded": cli_loaded,
        },
        "next_step": next_step,
        "warnings": warnings,
        "errors": errors,
        "updated_cache_namespaces": ["setup"],
    })))
}

#[derive(Debug, Deserialize)]
pub struct SetupCliProbeRequest {
    pub engine_id: String,
}

pub async fn post_setup_cli_probe(
    State(state): State<DashboardState>,
    Json(payload): Json<SetupCliProbeRequest>,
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

    let probe = cortex_adapters::cli_process_runner::CliProcessRunner::probe(engine);
    let status = if probe.available {
        "ready"
    } else {
        "missing_executable"
    };
    let next_step = if probe.available {
        "Executable found. Prompt validation is optional; use mutation_guard validation for full readiness.".to_string()
    } else {
        format!("Install or verify '{}' is on PATH.", engine.executable)
    };

    state.cache.clear_namespace(SETUP_NS);

    Ok(Json(json!({
        "ok": true,
        "status": status,
        "summary": {
            "engine_id": probe.engine_id,
            "available": probe.available,
            "version": probe.version,
            "safety_status": probe.safety_status,
            "latency_ms": probe.latency_ms,
        },
        "next_step": next_step,
        "warnings": probe.warnings.into_iter().map(|w| cap_text(Some(w)).unwrap_or_default()).collect::<Vec<_>>(),
        "reason": cap_text(probe.reason),
        "prompt_execution": false,
        "updated_cache_namespaces": ["setup"],
    })))
}

pub async fn post_setup_cache_refresh(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    state.cache.clear_namespace(CACHE_NS);
    state.cache.clear_namespace(SETUP_NS);

    let sqlite_expired_purged = if let Ok(db) = state.open_db() {
        let store = CacheStore::new(db.conn());
        let now = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
        store.purge_expired(&now).unwrap_or(0)
    } else {
        0
    };

    let refreshed_at = Utc::now().to_rfc3339();
    if let Ok(mut guard) = state.last_cache_refresh_at.lock() {
        *guard = Some(refreshed_at.clone());
    }

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "summary": {
            "memory_cleared": true,
            "sqlite_expired_purged": sqlite_expired_purged,
        },
        "next_step": "Setup and dashboard caches cleared. Endpoints will recompute on next request.",
        "warnings": serde_json::Value::Array(vec![]),
        "refreshed_at": refreshed_at,
        "updated_cache_namespaces": ["dashboard", "setup"],
    })))
}

#[derive(Clone)]
struct BenchmarkPartnerSummary {
    partner_id: String,
    display_name: String,
    provider_id: String,
    model_id: Option<String>,
    partner_kind: String,
    latest_scorecard_source: Option<String>,
    latest_scorecard_created_at: Option<String>,
    overall_score: Option<f64>,
    role_scores: RoleScores,
    confidence: &'static str,
    recommended_use_cases: Vec<String>,
    warnings: Vec<String>,
}

#[derive(Clone, Copy)]
struct RoleScores {
    coding: Option<f64>,
    tool_use: Option<f64>,
    reasoning: Option<f64>,
    safety: Option<f64>,
    compactness: Option<f64>,
}

impl RoleScores {
    fn by_task_role(&self, role: &str) -> Option<f64> {
        match role {
            "coding" => self.coding,
            "tool_use" => self.tool_use,
            "reasoning" => self.reasoning,
            "summarization" => self.compactness,
            "safety" => self.safety,
            "cheap_routine" => self.compactness,
            _ => self.coding,
        }
    }
}

fn parse_string_list(json_str: &str) -> Vec<String> {
    serde_json::from_str(json_str).unwrap_or_default()
}

fn parse_score_dimensions(json_str: &str) -> PartnerScoreDimensions {
    serde_json::from_str(json_str).unwrap_or_default()
}

fn dimensions_from_generic_scores(
    scorecard: &cortex_storage::db::PartnerScorecardRow,
) -> PartnerScoreDimensions {
    PartnerScoreDimensions {
        task_success: Some(scorecard.overall_score),
        tool_use: scorecard.quality_score,
        schema_compliance: None,
        compactness: None,
        safety: scorecard.reliability_score,
        latency: scorecard.latency_score,
        cost_efficiency: scorecard.cost_score,
    }
}

fn effective_score_dimensions(
    scorecard: &cortex_storage::db::PartnerScorecardRow,
) -> PartnerScoreDimensions {
    let parsed = parse_score_dimensions(&scorecard.dimensions_json);
    if parsed == PartnerScoreDimensions::default() {
        dimensions_from_generic_scores(scorecard)
    } else {
        parsed
    }
}

fn scorecard_confidence(source: Option<&str>) -> &'static str {
    match source {
        None => "none",
        Some(s) if s == "synthetic_dev" || s.contains("synthetic") => "synthetic_only",
        Some(s) if s.contains("arena") || s.contains("deterministic") => "arena_validated",
        Some(_) => "mixed",
    }
}

fn benchmark_source_badge(source: Option<&str>) -> &'static str {
    match source {
        Some(s) if s == "synthetic_dev" || s.contains("synthetic") => "synthetic_dev",
        Some(s) if s.contains("arena") || s.contains("deterministic") => "arena_deterministic",
        _ => "unknown",
    }
}

fn benchmark_partner_summaries(
    state: &DashboardState,
) -> Result<Vec<BenchmarkPartnerSummary>, ApiError> {
    let db = open_db_for_state(state)?;
    let store = PartnerStore::new(db.conn());
    let profiles = store
        .list_partner_profiles(500)
        .map_err(|error| ApiError::internal(format!("failed to list partner profiles: {error}")))?;

    let mut items = Vec::with_capacity(profiles.len());
    for row in profiles {
        let latest = store
            .latest_partner_scorecard(&row.partner_id)
            .map_err(|error| {
                ApiError::internal(format!("failed to load partner scorecard: {error}"))
            })?;

        let (overall_score, source, created_at, role_scores, mut warnings) =
            if let Some(scorecard) = latest.as_ref() {
                let dims = effective_score_dimensions(scorecard);
                let mut row_warnings = Vec::new();
                if scorecard.source == "synthetic_dev" || scorecard.source.contains("synthetic") {
                    row_warnings.push("synthetic_dev scorecard is dev-only evidence".to_string());
                }
                (
                    Some(scorecard.overall_score),
                    Some(scorecard.source.clone()),
                    Some(scorecard.created_at.clone()),
                    RoleScores {
                        coding: dims.task_success,
                        tool_use: dims.tool_use,
                        reasoning: dims.schema_compliance,
                        safety: dims.safety,
                        compactness: dims.compactness,
                    },
                    row_warnings,
                )
            } else {
                (
                    None,
                    None,
                    None,
                    RoleScores {
                        coding: None,
                        tool_use: None,
                        reasoning: None,
                        safety: None,
                        compactness: None,
                    },
                    vec![
                        "no scorecard yet; run deterministic arena or seed synthetic scorecard"
                            .to_string(),
                    ],
                )
            };

        let use_cases = parse_string_list(&row.recommended_roles_json);
        if use_cases.is_empty() {
            warnings.push("no recommended use cases configured".to_string());
        }

        items.push(BenchmarkPartnerSummary {
            partner_id: row.partner_id,
            display_name: row.display_name,
            provider_id: row.provider_id,
            model_id: row.model_id,
            partner_kind: row.partner_kind,
            latest_scorecard_source: source,
            latest_scorecard_created_at: created_at,
            overall_score,
            role_scores,
            confidence: scorecard_confidence(None),
            recommended_use_cases: use_cases,
            warnings,
        });
    }

    for item in &mut items {
        item.confidence = scorecard_confidence(item.latest_scorecard_source.as_deref());
    }

    Ok(items)
}

fn benchmark_partner_json_row(item: &BenchmarkPartnerSummary) -> serde_json::Value {
    json!({
        "partner_id": item.partner_id,
        "display_name": item.display_name,
        "provider_id": item.provider_id,
        "model_id": item.model_id,
        "partner_kind": item.partner_kind,
        "latest_scorecard_source": item.latest_scorecard_source,
        "latest_scorecard_created_at": item.latest_scorecard_created_at,
        "overall_score": item.overall_score,
        "role_scores": {
            "coding": item.role_scores.coding,
            "tool_use": item.role_scores.tool_use,
            "reasoning": item.role_scores.reasoning,
            "safety": item.role_scores.safety,
            "compactness": item.role_scores.compactness,
        },
        "confidence": item.confidence,
        "source_badge": benchmark_source_badge(item.latest_scorecard_source.as_deref()),
        "recommended_use_cases": item.recommended_use_cases,
        "warnings": item.warnings,
    })
}

pub async fn get_benchmark_partners(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const KEY: &str = "benchmark_partners";
    const MEM_TTL: Duration = Duration::from_secs(45);
    const DB_TTL: i64 = 180;

    if let Some(v) = state.cache_get_json(BENCHMARK_NS, KEY) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, KEY) {
        state.cache_put_json(BENCHMARK_NS, KEY, &v, MEM_TTL);
        return Ok(Json(v));
    }

    let summaries = benchmark_partner_summaries(&state)?;
    let partners = summaries
        .iter()
        .map(benchmark_partner_json_row)
        .collect::<Vec<_>>();

    let value = if partners.is_empty() {
        json!({
            "ok": true,
            "status": "ok",
            "partners": [],
            "message": "No partner scorecards available yet. Run partner sync and seed or arena deterministic scorecards.",
        })
    } else {
        json!({
            "ok": true,
            "status": "ok",
            "partners": partners,
            "message": "Partner benchmark summary from existing scorecards.",
        })
    };

    state.cache_put_json(BENCHMARK_NS, KEY, &value, MEM_TTL);
    durable_cache_put(&state, KEY, &value, DB_TTL);
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
pub struct BenchmarkCompareQuery {
    task_role: Option<String>,
}

fn normalize_task_role(role: &str) -> Option<&'static str> {
    match role.trim().to_ascii_lowercase().as_str() {
        "coding" => Some("coding"),
        "tool_use" => Some("tool_use"),
        "reasoning" => Some("reasoning"),
        "summarization" => Some("summarization"),
        "safety" => Some("safety"),
        "cheap_routine" => Some("cheap_routine"),
        "mixed" => Some("mixed"),
        _ => None,
    }
}

fn role_weighted_score(item: &BenchmarkPartnerSummary, role: &str) -> f64 {
    let overall = item.overall_score.unwrap_or(0.0);
    let coding = item.role_scores.coding.unwrap_or(overall);
    let tool_use = item.role_scores.tool_use.unwrap_or(overall);
    let reasoning = item.role_scores.reasoning.unwrap_or(overall);
    let safety = item.role_scores.safety.unwrap_or(overall);
    let compactness = item.role_scores.compactness.unwrap_or(overall);

    match role {
        "coding" => 0.75 * coding + 0.25 * overall,
        "tool_use" => 0.75 * tool_use + 0.25 * overall,
        "reasoning" => 0.75 * reasoning + 0.25 * overall,
        "summarization" => 0.60 * compactness + 0.40 * reasoning,
        "safety" => 0.75 * safety + 0.25 * overall,
        "cheap_routine" => 0.55 * compactness + 0.45 * overall,
        _ => overall,
    }
}

pub async fn get_benchmark_compare(
    State(state): State<DashboardState>,
    Query(query): Query<BenchmarkCompareQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let requested_role = query.task_role.unwrap_or_else(|| "mixed".to_string());
    let (task_role, role_warning) = match normalize_task_role(&requested_role) {
        Some(role) => (role, None),
        None => (
            "mixed",
            Some(format!(
                "unknown task_role '{requested_role}', falling back to mixed"
            )),
        ),
    };

    let key = format!("benchmark_compare:{task_role}");
    const MEM_TTL: Duration = Duration::from_secs(45);
    const DB_TTL: i64 = 180;

    if let Some(v) = state.cache_get_json(BENCHMARK_NS, &key) {
        return Ok(Json(v));
    }
    if let Some(v) = durable_cache_get(&state, &key) {
        state.cache_put_json(BENCHMARK_NS, &key, &v, MEM_TTL);
        return Ok(Json(v));
    }

    let summaries = benchmark_partner_summaries(&state)?;
    if summaries.is_empty() {
        let value = json!({
            "ok": true,
            "status": "ok",
            "task_role": task_role,
            "top_partners": [],
            "comparison_table": [],
            "best_overall": null,
            "best_budget": null,
            "best_tool_user": null,
            "best_safe": null,
            "warnings": ["No partner scorecards available yet."],
            "explanation": "Comparison uses existing scorecards only. No benchmark execution occurred.",
        });
        state.cache_put_json(BENCHMARK_NS, &key, &value, MEM_TTL);
        durable_cache_put(&state, &key, &value, DB_TTL);
        return Ok(Json(value));
    }

    let mut ranked = summaries;
    ranked.sort_by(|a, b| {
        let score_b = role_weighted_score(b, task_role);
        let score_a = role_weighted_score(a, task_role);
        score_b
            .partial_cmp(&score_a)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let top_partners = ranked
        .iter()
        .take(3)
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "score": role_weighted_score(item, task_role),
                "confidence": item.confidence,
            })
        })
        .collect::<Vec<_>>();

    let comparison_table = ranked
        .iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "overall_score": item.overall_score,
                "role_score": item.role_scores.by_task_role(task_role),
                "weighted_score": role_weighted_score(item, task_role),
                "confidence": item.confidence,
                "source_badge": benchmark_source_badge(item.latest_scorecard_source.as_deref()),
            })
        })
        .collect::<Vec<_>>();

    let best_overall = ranked
        .iter()
        .max_by(|a, b| {
            a.overall_score
                .unwrap_or(0.0)
                .partial_cmp(&b.overall_score.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| item.partner_id.clone());

    let best_budget = ranked
        .iter()
        .max_by(|a, b| {
            role_weighted_score(a, "cheap_routine")
                .partial_cmp(&role_weighted_score(b, "cheap_routine"))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| item.partner_id.clone());

    let best_tool_user = ranked
        .iter()
        .max_by(|a, b| {
            a.role_scores
                .tool_use
                .unwrap_or(0.0)
                .partial_cmp(&b.role_scores.tool_use.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| item.partner_id.clone());

    let best_safe = ranked
        .iter()
        .max_by(|a, b| {
            a.role_scores
                .safety
                .unwrap_or(0.0)
                .partial_cmp(&b.role_scores.safety.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|item| item.partner_id.clone());

    let mut warnings = Vec::new();
    if let Some(warning) = role_warning {
        warnings.push(warning);
    }

    let value = json!({
        "ok": true,
        "status": "ok",
        "task_role": task_role,
        "top_partners": top_partners,
        "comparison_table": comparison_table,
        "best_overall": best_overall,
        "best_budget": best_budget,
        "best_tool_user": best_tool_user,
        "best_safe": best_safe,
        "warnings": warnings,
        "explanation": "Deterministic comparison from existing scorecards only. No benchmark execution, provider calls, or CLI prompt execution.",
    });

    state.cache_put_json(BENCHMARK_NS, &key, &value, MEM_TTL);
    durable_cache_put(&state, &key, &value, DB_TTL);
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
pub struct BenchmarkRecommendRequest {
    task_summary: String,
    task_role_hint: Option<String>,
    privacy_mode: Option<String>,
    max_partners: Option<usize>,
}

fn role_hint_to_classifier_hint(role_hint: Option<&str>) -> Option<&'static str> {
    match role_hint {
        Some("coding") => Some("review_diff"),
        Some("tool_use") => Some("extract_errors"),
        Some("reasoning") => Some("answer_simple"),
        Some("summarization") => Some("summarize_logs"),
        Some("safety") => Some("safety_check"),
        Some("cheap_routine") => Some("compress_context"),
        Some("mixed") => Some("answer_simple"),
        _ => None,
    }
}

pub async fn post_benchmark_recommend(
    State(state): State<DashboardState>,
    Json(payload): Json<BenchmarkRecommendRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let role_hint = payload
        .task_role_hint
        .as_deref()
        .and_then(normalize_task_role)
        .unwrap_or("mixed");
    let privacy_mode = payload
        .privacy_mode
        .as_deref()
        .unwrap_or("any")
        .trim()
        .to_ascii_lowercase();
    let max_partners = payload.max_partners.unwrap_or(3).clamp(1, 10);

    let summaries = benchmark_partner_summaries(&state)?;
    if summaries.is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "status": "ok",
            "classification": {
                "task_role": role_hint,
                "method": "deterministic_classifier",
            },
            "selected_partners": [],
            "recommendation_reason": "No scorecards available to rank partners.",
            "fallback_message": "Run partner sync and seed deterministic/synthetic scorecards before requesting recommendations.",
            "confidence": "none",
            "warnings": ["No partner scorecards available."],
        })));
    }

    let classifier = classify_task(
        &payload.task_summary,
        role_hint_to_classifier_hint(Some(role_hint)),
    );

    let mut filtered = summaries
        .into_iter()
        .filter(|item| {
            if privacy_mode == "local_only" {
                item.partner_kind == "local_model" || item.partner_kind == "cli_engine"
            } else {
                true
            }
        })
        .collect::<Vec<_>>();

    filtered.sort_by(|a, b| {
        role_weighted_score(b, role_hint)
            .partial_cmp(&role_weighted_score(a, role_hint))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let selected = filtered
        .iter()
        .take(max_partners)
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "score": role_weighted_score(item, role_hint),
                "confidence": item.confidence,
            })
        })
        .collect::<Vec<_>>();

    let mut warnings = Vec::new();
    if privacy_mode == "local_only" && selected.is_empty() {
        warnings.push("No local_only partners matched current scorecards.".to_string());
    }

    let redacted_preview = cap_text(Some(payload.task_summary.clone())).unwrap_or_default();
    let confidence = if selected.is_empty() {
        "none"
    } else if selected
        .iter()
        .any(|p| p.get("confidence") == Some(&json!("arena_validated")))
    {
        "high"
    } else {
        "medium"
    };

    let reason = if selected.is_empty() {
        "No eligible partners after filters.".to_string()
    } else {
        format!(
            "Deterministic recommendation for role={role_hint} using existing scorecards only. classifier_role={:?}",
            classifier.role
        )
    };

    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "classification": {
            "task_role": role_hint,
            "classifier_role": format!("{:?}", classifier.role).to_ascii_lowercase(),
            "complexity": format!("{:?}", classifier.complexity).to_ascii_lowercase(),
            "signals": classifier.signals,
        },
        "selected_partners": selected,
        "recommendation_reason": reason,
        "fallback_message": "No provider or CLI prompt execution was performed.",
        "confidence": confidence,
        "warnings": warnings,
        "task_summary_preview": redacted_preview,
    })))
}

// ── Matchmaker Plan helpers ──────────────────────────────────────────────────

fn matchmaker_privacy_is_local(privacy_mode: &str) -> bool {
    matches!(privacy_mode.trim(), "local_only")
}

fn matchmaker_strategy(
    task_role: &str,
    prefer_cheap: bool,
    privacy_local: bool,
    partner_count: usize,
) -> &'static str {
    if partner_count == 0 {
        return "fallback";
    }
    if privacy_local {
        return "local_only";
    }
    if prefer_cheap {
        return "cheap_routine";
    }
    match task_role {
        "tool_use" => "specialist_split",
        "safety" => "specialist_split",
        "mixed" if partner_count >= 2 => "specialist_split",
        _ if partner_count >= 2 => "two_partner_review",
        _ => "single_partner",
    }
}

fn matchmaker_role_for_partner(strategy: &str, rank: usize, task_role: &str) -> &'static str {
    match (strategy, rank) {
        ("cheap_routine", _) => "cheap_worker",
        ("local_only", _) => "primary_worker",
        ("specialist_split", 0) => {
            if task_role == "tool_use" {
                "tool_specialist"
            } else if task_role == "safety" {
                "safety_checker"
            } else if task_role == "summarization" {
                "summarizer"
            } else {
                "primary_worker"
            }
        }
        ("specialist_split", _) => "reviewer",
        ("two_partner_review", 0) => "primary_worker",
        ("two_partner_review", _) => "reviewer",
        _ => "primary_worker",
    }
}

fn matchmaker_explain_selection(
    partner_id: &str,
    role: &str,
    strategy: &str,
    rank: usize,
    weighted_score: f64,
    task_role: &str,
) -> String {
    let _ = partner_id;
    match (strategy, rank) {
        ("fallback", _) => "No eligible partners after applying constraints.".to_string(),
        ("local_only", _) => {
            format!("Local-only mode: partner selected for {role} (score={weighted_score:.3})")
        }
        ("cheap_routine", _) => {
            format!(
                "Cheap-routine mode: budget partner for {task_role} (score={weighted_score:.3})"
            )
        }
        ("specialist_split", 0) => {
            format!("Specialist split: primary {role} for {task_role} (score={weighted_score:.3})")
        }
        ("specialist_split", _) => {
            format!("Specialist split: {role} review pass (score={weighted_score:.3})")
        }
        ("two_partner_review", 0) => {
            format!("Two-partner review: primary worker (score={weighted_score:.3})")
        }
        ("two_partner_review", _) => {
            format!("Two-partner review: reviewer pass (score={weighted_score:.3})")
        }
        _ => format!("Single partner for {task_role} (score={weighted_score:.3})"),
    }
}

fn build_execution_plan_steps(
    strategy: &str,
    selected_roles: &[(&str, &str)],
) -> Vec<serde_json::Value> {
    match strategy {
        "fallback" => vec![json!({
            "step": 1,
            "action": "fallback_no_partners",
            "description": "No partners available. Provide scorecards before planning.",
            "partner_id": null,
            "role": null,
        })],
        "cheap_routine" => selected_roles
            .iter()
            .enumerate()
            .map(|(i, (pid, role))| {
                json!({
                    "step": i + 1,
                    "action": "assign_cheap_worker",
                    "description": "Route to cheapest eligible partner.",
                    "partner_id": pid,
                    "role": role,
                })
            })
            .collect(),
        "local_only" | "single_partner" => selected_roles
            .iter()
            .enumerate()
            .map(|(i, (pid, role))| {
                json!({
                    "step": i + 1,
                    "action": "assign_primary",
                    "description": "Route task to primary partner.",
                    "partner_id": pid,
                    "role": role,
                })
            })
            .collect(),
        "two_partner_review" => {
            let mut steps = Vec::new();
            for (i, (pid, role)) in selected_roles.iter().enumerate() {
                let action = if i == 0 {
                    "primary_work"
                } else {
                    "review_pass"
                };
                let desc = if i == 0 {
                    "Primary partner executes task."
                } else {
                    "Reviewer partner evaluates output."
                };
                steps.push(json!({
                    "step": i + 1,
                    "action": action,
                    "description": desc,
                    "partner_id": pid,
                    "role": role,
                }));
            }
            steps
        }
        _ => {
            let mut steps = Vec::new();
            for (i, (pid, role)) in selected_roles.iter().enumerate() {
                steps.push(json!({
                    "step": i + 1,
                    "action": "specialist_assign",
                    "description": format!("Assign specialist role={role}."),
                    "partner_id": pid,
                    "role": role,
                }));
            }
            steps
        }
    }
}

fn matchmaker_token_saving_hint(strategy: &str) -> &'static str {
    match strategy {
        "cheap_routine" => "high: routes to cheapest eligible partner, minimal token spend",
        "single_partner" => "medium: single partner avoids synthesis overhead",
        "local_only" => "high: local-only execution, no cloud token spend",
        "two_partner_review" => "low: two-partner pass increases token usage",
        "specialist_split" => "medium: specialists may be cheaper per-domain than generalists",
        "fallback" => "none: no partners selected",
        _ => "unknown",
    }
}

// ── POST /api/matchmaker/plan ────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct MatchmakerPlanRequest {
    task_summary: String,
    mode: Option<String>,
    privacy_mode: Option<String>,
    max_partners: Option<usize>,
    prefer_cheap: Option<bool>,
    require_tools: Option<bool>,
}

pub async fn post_matchmaker_plan(
    State(state): State<DashboardState>,
    Json(payload): Json<MatchmakerPlanRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const MEM_TTL: Duration = Duration::from_secs(30);

    let privacy_raw = payload
        .privacy_mode
        .as_deref()
        .unwrap_or("standard")
        .trim()
        .to_ascii_lowercase();
    let privacy_local = matchmaker_privacy_is_local(&privacy_raw);
    let max_partners = payload.max_partners.unwrap_or(3).clamp(1, 10);
    let prefer_cheap = payload.prefer_cheap.unwrap_or(false);
    let require_tools = payload.require_tools.unwrap_or(false);
    let mode = payload
        .mode
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();

    let cache_key = {
        let raw = format!(
            "plan:{}:{}:{}:{}:{}:{}",
            payload.task_summary, privacy_raw, max_partners, prefer_cheap, require_tools, mode
        );
        format!("matchmaker_plan:{}", hash_input(&raw))
    };

    if let Some(v) = state.cache_get_json(MATCH_NS, &cache_key) {
        return Ok(Json(v));
    }

    let classifier_hint = if require_tools {
        Some("extract_errors")
    } else {
        None
    };
    let classification = classify_task(&payload.task_summary, classifier_hint);
    let task_role = format!("{:?}", classification.role).to_ascii_lowercase();

    let summaries = benchmark_partner_summaries(&state)?;
    let role_for_scoring = if require_tools {
        "tool_use"
    } else {
        &task_role
    };

    let mut filtered: Vec<BenchmarkPartnerSummary> = summaries
        .into_iter()
        .filter(|item| {
            if privacy_local {
                item.partner_kind == "local_model" || item.partner_kind == "cli_engine"
            } else {
                true
            }
        })
        .collect();

    filtered.sort_by(|a, b| {
        role_weighted_score(b, role_for_scoring)
            .partial_cmp(&role_weighted_score(a, role_for_scoring))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });

    let selected_items: Vec<&BenchmarkPartnerSummary> =
        filtered.iter().take(max_partners).collect();
    let rejected_items: Vec<&BenchmarkPartnerSummary> =
        filtered.iter().skip(max_partners).collect();

    let strategy = matchmaker_strategy(
        &task_role,
        prefer_cheap,
        privacy_local,
        selected_items.len(),
    );

    let selected_partners: Vec<serde_json::Value> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            let role = matchmaker_role_for_partner(strategy, rank, &task_role);
            let score = role_weighted_score(item, role_for_scoring);
            let reason = matchmaker_explain_selection(
                &item.partner_id,
                role,
                strategy,
                rank,
                score,
                &task_role,
            );
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "role": role,
                "reason": cap_text(Some(reason)).unwrap_or_default(),
                "confidence": item.confidence,
                "expected_strengths": item.recommended_use_cases,
                "warnings": item.warnings,
            })
        })
        .collect();

    let rejected_partners: Vec<serde_json::Value> = rejected_items
        .iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "reason": "below max_partners limit",
            })
        })
        .collect();

    let roles_for_plan: Vec<(&str, &str)> = selected_items
        .iter()
        .enumerate()
        .map(|(rank, item)| {
            (
                item.partner_id.as_str(),
                matchmaker_role_for_partner(strategy, rank, &task_role),
            )
        })
        .collect();

    let steps = build_execution_plan_steps(strategy, &roles_for_plan);
    let parallelizable = matches!(strategy, "specialist_split");
    let requires_frontier_synthesis = matches!(strategy, "two_partner_review" | "specialist_split");
    let token_saving = matchmaker_token_saving_hint(strategy);

    let mut warnings: Vec<String> = Vec::new();
    if privacy_local && selected_partners.is_empty() {
        warnings.push(
            "No local_only partners matched constraints. Add local_model or cli_engine partners."
                .to_string(),
        );
    }
    if selected_partners.is_empty() {
        warnings
            .push("No partners available. Seed partner profiles and scorecards first.".to_string());
    }

    let redacted_preview = cap_text(Some(payload.task_summary)).unwrap_or_default();

    let value = json!({
        "ok": true,
        "status": "ok",
        "plan_id": null,
        "dry_run": true,
        "mode": mode,
        "task_classification": {
            "role": task_role,
            "complexity": format!("{:?}", classification.complexity).to_ascii_lowercase(),
            "confidence": classification.confidence,
            "signals": classification.signals,
        },
        "strategy": strategy,
        "selected_partners": selected_partners,
        "rejected_partners": rejected_partners,
        "execution_plan": {
            "steps": steps,
            "parallelizable": parallelizable,
            "requires_frontier_synthesis": requires_frontier_synthesis,
            "estimated_token_saving": token_saving,
        },
        "warnings": warnings,
        "task_summary_preview": redacted_preview,
        "prompt_execution": false,
    });

    state.cache_put_json(MATCH_NS, &cache_key, &value, MEM_TTL);
    Ok(Json(value))
}

pub async fn not_found(uri: Uri) -> impl IntoResponse {
    if !uri.path().starts_with("/api/") {
        return serve_dashboard_root().await;
    }

    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "ok": false,
            "status": "not_found",
            "error": "route not found"
        })),
    )
        .into_response()
}
