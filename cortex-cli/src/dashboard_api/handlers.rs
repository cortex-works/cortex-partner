use std::{path::{Component, Path, PathBuf}, time::Duration};

use axum::{
    Json,
    extract::{Path as AxumPath, State},
    http::{StatusCode, Uri, header},
    response::{Html, IntoResponse, Response},
};
use chrono::Utc;
use cortex_adapters::cli_process_runner::CliProcessRunner;
use cortex_core::tool_broker::{ToolSafetyClass, local_readonly_tools};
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

fn durable_cache_get(
    state: &DashboardState,
    key: &str,
) -> Option<serde_json::Value> {
    let db = state.open_db().ok()?;
    let store = CacheStore::new(db.conn());
    let entry = store.get_if_not_expired(CACHE_NS, key).ok()??;
    serde_json::from_str(&entry.value_json).ok()
}

fn durable_cache_put(
    state: &DashboardState,
    key: &str,
    value: &serde_json::Value,
    ttl_secs: i64,
) {
    let Ok(db) = state.open_db() else { return };
    let Ok(json_str) = serde_json::to_string(value) else { return };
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
    })))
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
