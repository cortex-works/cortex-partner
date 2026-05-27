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
use cortex_core::cli_engine_registry::CliEngineRegistry;
use cortex_core::tool_broker::{ToolSafetyClass, local_readonly_tools};
use cortex_core::types::{
    PartnerScoreDimensions, ProviderConfig, cache_namespace, mixed_mode_status,
};
use cortex_core::valve::hash_input;
use cortex_storage::{
    cache_store::CacheStore,
    config_store::{
        ManagedDynamicToolDefinition, ManagedProviderDefinition, bool_browser_setting_value,
        browser_setting as shared_browser_setting,
        browser_setting_value as shared_browser_setting_value, clear_hydrated_provider_env,
        cli_engine_enabled_setting_key,
        delete_custom_dynamic_tool_definition as shared_delete_custom_dynamic_tool_definition,
        delete_custom_provider_definition as shared_delete_custom_provider_definition,
        encrypt_secret_value, hydrate_provider_env_from_vault, mcp_resource_setting_key,
        provider_api_key_state, provider_enabled_setting_key, provider_management_origin,
        provider_secret_setting_key,
        upsert_custom_dynamic_tool_definition as shared_upsert_custom_dynamic_tool_definition,
        upsert_custom_provider_definition as shared_upsert_custom_provider_definition,
    },
    db::{ArenaStore, CliEngineValidationStore, CouncilStore, MixedModePlanStore, PartnerStore},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::dashboard_api::{
    matchmaker::{
        MatchmakerBuildInput, MatchmakerPartnerSummary, MatchmakerPlanRequest,
        MatchmakerRoleScores, build_cache_key, build_plan, privacy_is_local,
    },
    real_execution::resolve_dashboard_execution_target,
    response::ApiError,
    security::{cap_text, env_enabled, redact_and_cap},
    state::DashboardState,
};

const CACHE_NS: &str = cache_namespace::DASHBOARD;
const BENCHMARK_NS: &str = cache_namespace::BENCHMARK;
const MATCH_NS: &str = cache_namespace::MATCHMAKER;
const MIXED_NS: &str = cache_namespace::MIXED_PLANS;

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

fn state_data_dir(state: &DashboardState) -> PathBuf {
    state
        .db_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn provider_config_path() -> PathBuf {
    std::env::var("CORTEX_CONFIG_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("config/default-providers.json"))
}

fn invalidate_cache_entry(state: &DashboardState, namespace: &str, key: &str) {
    state.cache.invalidate(namespace, key);

    let Ok(db) = state.open_db() else { return };
    let _ = CacheStore::new(db.conn()).delete(namespace, key);
}

fn invalidate_control_room_cache(state: &DashboardState) {
    for (namespace, key) in [
        (CACHE_NS, "config_snapshot"),
        (CACHE_NS, "provider_summary"),
        (CACHE_NS, "cli_engine_summary"),
        (SETUP_NS, "provider_setup"),
        (SETUP_NS, "cli_engine_setup"),
    ] {
        invalidate_cache_entry(state, namespace, key);
    }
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

    let (recent_mixed_plans, running_mixed_plans) = if let Ok(db) = state.open_db() {
        let store = MixedModePlanStore::new(db.conn());
        let recent = store
            .list_mixed_mode_plans("default", 10)
            .map(|v| v.len() as i64)
            .unwrap_or(0);
        let running = store
            .count_by_status(None, mixed_mode_status::RUNNING)
            .unwrap_or(0);
        (recent, running)
    } else {
        (0, 0)
    };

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
        },
        "mixed_mode": {
            "recent_plans_count": recent_mixed_plans,
            "running_plans_count": running_mixed_plans,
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
    let db = browser_settings_db(&state)?;
    let data_dir = state_data_dir(&state);

    let providers = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| -> Result<serde_json::Value, ApiError> {
            let enabled = bool_browser_setting_value(
                &db,
                &provider_enabled_setting_key(&card.provider.provider_id.to_string()),
                card.provider.enabled,
            )
            .map_err(ApiError::internal)?;
            let (api_key_present, api_key_source) =
                provider_api_key_state(&card.provider, Some(&db), &data_dir)
                    .map_err(ApiError::internal)?;

            Ok(json!({
                "provider_id": card.provider.provider_id.to_string(),
                "display_name": card.provider.display_name,
                "kind": format!("{:?}", card.provider.kind).to_ascii_lowercase(),
                "class": format!("{:?}", card.provider.class),
                "base_url": card.provider.base_url,
                "management_origin": provider_management_origin(&card.provider),
                "enabled": enabled,
                "model_count": card.provider.models.len(),
                "api_key_env": card.provider.api_key_env,
                "api_key_present": api_key_present,
                "api_key_source": api_key_source,
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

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
            let enabled = bool_browser_setting_value(
                &db,
                &cli_engine_enabled_setting_key(&config.engine_id),
                config.enabled,
            )
            .map_err(ApiError::internal)?;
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
                "enabled": enabled,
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
    state.cache.clear_namespace(MIXED_NS);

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
        "updated_cache_namespaces": ["dashboard", "benchmark", "matchmaker", "mixed_plans"],
    })))
}

const SETUP_NS: &str = cache_namespace::SETUP;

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
        _ => match api_key_present {
            true => "ready",
            false => "missing_api_key",
        },
    }
}

fn provider_setup_hint(status: &str, api_key_env: Option<&str>) -> String {
    match status {
        "ready" => "Provider is ready.".to_string(),
        "missing_api_key" => {
            if let Some(env) = api_key_env {
                format!(
                    "Store the API key in the secret vault or set {env} temporarily for this session."
                )
            } else {
                "Store the required API key in the secret vault.".to_string()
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
        "openrouter" => Some("https://openrouter.ai/docs"),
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
    let db = browser_settings_db(&state)?;
    let data_dir = state_data_dir(&state);

    let mut providers_ready: usize = 0;
    let mut providers_missing: usize = 0;

    let providers = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| -> Result<serde_json::Value, ApiError> {
            let api_key_env = card.provider.api_key_env.as_deref();
            let enabled = bool_browser_setting_value(
                &db,
                &provider_enabled_setting_key(&card.provider.provider_id.to_string()),
                card.provider.enabled,
            )
            .map_err(ApiError::internal)?;
            let (api_key_present, api_key_source) =
                provider_api_key_state(&card.provider, Some(&db), &data_dir)
                    .map_err(ApiError::internal)?;
            let status = provider_status(&card.provider.kind, api_key_present, enabled);
            let hint = provider_setup_hint(status, api_key_env);
            let export_cmd = provider_export_template(api_key_env);
            let docs_url = provider_docs_url(&card.provider.provider_id.0);

            if status == "ready" {
                providers_ready += 1;
            } else if status == "missing_api_key" {
                providers_missing += 1;
            }

            Ok(json!({
                "provider_id": card.provider.provider_id.to_string(),
                "display_name": card.provider.display_name,
                "kind": format!("{:?}", card.provider.kind).to_ascii_lowercase(),
                "class": format!("{:?}", card.provider.class),
                "base_url": card.provider.base_url,
                "management_origin": provider_management_origin(&card.provider),
                "model_count": card.provider.models.len(),
                "enabled": enabled,
                "api_key_env": api_key_env,
                "api_key_present": api_key_present,
                "api_key_source": api_key_source,
                "status": status,
                "setup_hint": hint,
                "export_command_template": export_cmd,
                "docs_url": docs_url,
                "warnings": serde_json::Value::Array(vec![]),
            }))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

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
            let enabled = bool_browser_setting_value(
                &db,
                &cli_engine_enabled_setting_key(&config.engine_id),
                config.enabled,
            )
            .map_err(ApiError::internal)?;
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
                enabled,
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
                "enabled": enabled,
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
    enabled: bool,
    supports_tools: bool,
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
            enabled: row.enabled,
            supports_tools: row.supports_tools,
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
        "enabled": item.enabled,
        "supports_tools": item.supports_tools,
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

fn infer_role_hint_from_task_summary(task_summary: &str) -> Option<&'static str> {
    let text = task_summary.to_ascii_lowercase();
    if text.contains("cheap")
        || text.contains("routine")
        || text.contains("summar")
        || text.contains("compress")
    {
        return Some("cheap_routine");
    }
    if text.contains("tool") || text.contains("debug") || text.contains("trace") {
        return Some("tool_use");
    }
    if text.contains("safety") || text.contains("risk") || text.contains("security") {
        return Some("safety");
    }
    if text.contains("code") || text.contains("refactor") || text.contains("diff") {
        return Some("coding");
    }
    None
}

pub async fn post_benchmark_recommend(
    State(state): State<DashboardState>,
    Json(payload): Json<BenchmarkRecommendRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let role_hint = payload
        .task_role_hint
        .as_deref()
        .and_then(normalize_task_role)
        .or_else(|| infer_role_hint_from_task_summary(&payload.task_summary))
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

// ── POST /api/matchmaker/plan ────────────────────────────────────────────────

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
    let privacy_local = privacy_is_local(&privacy_raw);
    let max_partners = payload.max_partners.unwrap_or(3).clamp(1, 10);
    let prefer_cheap = payload.prefer_cheap.unwrap_or(false);
    let require_tools = payload.require_tools.unwrap_or(false);
    let mode = payload
        .mode
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();
    let cache_key = build_cache_key(
        hash_input,
        &payload.task_summary,
        &privacy_raw,
        max_partners,
        prefer_cheap,
        require_tools,
        &mode,
    );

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
    let summary_lower = payload.task_summary.to_ascii_lowercase();
    let effective_task_role = if task_role == "safety"
        || summary_lower.contains("safety")
        || summary_lower.contains("privacy")
        || summary_lower.contains("secret")
        || summary_lower.contains("redact")
    {
        "safety".to_string()
    } else {
        task_role.clone()
    };

    let summaries = benchmark_partner_summaries(&state)?;
    let role_for_scoring = if require_tools {
        "tool_use"
    } else {
        &effective_task_role
    };

    let matchmaker_input = summaries
        .into_iter()
        .map(|item| MatchmakerPartnerSummary {
            partner_id: item.partner_id,
            display_name: item.display_name,
            partner_kind: item.partner_kind,
            enabled: item.enabled,
            supports_tools: item.supports_tools,
            overall_score: item.overall_score,
            role_scores: MatchmakerRoleScores {
                coding: item.role_scores.coding,
                tool_use: item.role_scores.tool_use,
                reasoning: item.role_scores.reasoning,
                safety: item.role_scores.safety,
                compactness: item.role_scores.compactness,
            },
            confidence: item.confidence.to_string(),
            recommended_use_cases: item.recommended_use_cases,
            warnings: item.warnings,
        })
        .collect::<Vec<_>>();

    let plan = build_plan(MatchmakerBuildInput {
        partners: matchmaker_input,
        mode: mode.clone(),
        task_role: effective_task_role.clone(),
        role_for_scoring: role_for_scoring.to_string(),
        prefer_cheap,
        require_tools,
        privacy_local,
        max_partners,
    });

    let selected_partners = plan
        .selected_partners
        .into_iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "role": item.role,
                "reason": cap_text(Some(item.reason)).unwrap_or_default(),
                "confidence": item.confidence,
                "expected_strengths": item.expected_strengths,
                "warnings": item.warnings,
            })
        })
        .collect::<Vec<_>>();

    let rejected_partners = plan
        .rejected_partners
        .into_iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "reason": cap_text(Some(item.reason)).unwrap_or_default(),
                "category": item.category,
            })
        })
        .collect::<Vec<_>>();

    let redacted_preview = cap_text(Some(payload.task_summary)).unwrap_or_default();
    let fallback_message = if plan.strategy == "fallback" {
        Some(
            "No eligible partners matched constraints. Preview only; no partner jobs executed."
                .to_string(),
        )
    } else {
        None
    };

    let value = json!({
        "ok": true,
        "status": "ok",
        "plan_id": null,
        "dry_run": true,
        "mode": mode,
        "task_classification": {
            "role": effective_task_role,
            "complexity": format!("{:?}", classification.complexity).to_ascii_lowercase(),
            "confidence": classification.confidence,
            "signals": classification.signals,
        },
        "strategy": plan.strategy,
        "selected_partners": selected_partners,
        "rejected_partners": rejected_partners,
        "fallback_message": fallback_message,
        "execution_plan": {
            "steps": plan.steps,
            "parallelizable": plan.parallelizable,
            "requires_frontier_synthesis": plan.requires_frontier_synthesis,
            "estimated_token_saving": plan.estimated_token_saving,
        },
        "warnings": plan.warnings,
        "task_summary_preview": redacted_preview,
        "prompt_execution": false,
    });

    state.cache_put_json(MATCH_NS, &cache_key, &value, MEM_TTL);
    Ok(Json(value))
}

#[derive(Debug, Deserialize)]
pub struct MixedModeCreatePlanRequest {
    pub task_summary: String,
    pub mode: Option<String>,
    pub privacy_mode: Option<String>,
    pub max_partners: Option<usize>,
    pub prefer_cheap: Option<bool>,
    pub require_tools: Option<bool>,
    pub project_id: Option<String>,
    pub confirm_create: Option<bool>,
}

pub async fn post_matchmaker_create_plan(
    State(state): State<DashboardState>,
    Json(payload): Json<MixedModeCreatePlanRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if payload.confirm_create != Some(true) {
        return Err(ApiError::bad_request(
            "confirm_create must be true to persist a plan",
        ));
    }

    let project_id = payload
        .project_id
        .as_deref()
        .unwrap_or("default")
        .trim()
        .to_string();
    let privacy_raw = payload
        .privacy_mode
        .as_deref()
        .unwrap_or("standard")
        .trim()
        .to_ascii_lowercase();
    let privacy_local = privacy_is_local(&privacy_raw);
    let max_partners = payload.max_partners.unwrap_or(3).clamp(1, 10);
    let prefer_cheap = payload.prefer_cheap.unwrap_or(false);
    let require_tools = payload.require_tools.unwrap_or(false);
    let mode = payload
        .mode
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();

    let classifier_hint = if require_tools {
        Some("extract_errors")
    } else {
        None
    };
    let classification = classify_task(&payload.task_summary, classifier_hint);
    let task_role = format!("{:?}", classification.role).to_ascii_lowercase();
    let summary_lower = payload.task_summary.to_ascii_lowercase();
    let effective_task_role = if task_role == "safety"
        || summary_lower.contains("safety")
        || summary_lower.contains("privacy")
        || summary_lower.contains("secret")
        || summary_lower.contains("redact")
    {
        "safety".to_string()
    } else {
        task_role.clone()
    };

    let summaries = benchmark_partner_summaries(&state)?;
    let role_for_scoring = if require_tools {
        "tool_use"
    } else {
        &effective_task_role
    };

    let matchmaker_input = summaries
        .into_iter()
        .map(|item| MatchmakerPartnerSummary {
            partner_id: item.partner_id,
            display_name: item.display_name,
            partner_kind: item.partner_kind,
            enabled: item.enabled,
            supports_tools: item.supports_tools,
            overall_score: item.overall_score,
            role_scores: MatchmakerRoleScores {
                coding: item.role_scores.coding,
                tool_use: item.role_scores.tool_use,
                reasoning: item.role_scores.reasoning,
                safety: item.role_scores.safety,
                compactness: item.role_scores.compactness,
            },
            confidence: item.confidence.to_string(),
            recommended_use_cases: item.recommended_use_cases,
            warnings: item.warnings,
        })
        .collect::<Vec<_>>();

    let plan = build_plan(MatchmakerBuildInput {
        partners: matchmaker_input,
        mode: mode.clone(),
        task_role: effective_task_role.clone(),
        role_for_scoring: role_for_scoring.to_string(),
        prefer_cheap,
        require_tools,
        privacy_local,
        max_partners,
    });

    let selected_partners_json = serde_json::to_string(
        &plan
            .selected_partners
            .iter()
            .map(|item| {
                json!({
                    "partner_id": item.partner_id,
                    "display_name": item.display_name,
                    "role": item.role,
                    "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
                    "confidence": item.confidence,
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    let rejected_partners_json = serde_json::to_string(
        &plan
            .rejected_partners
            .iter()
            .map(|item| {
                json!({
                    "partner_id": item.partner_id,
                    "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
                    "category": item.category,
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    let execution_plan_json =
        serde_json::to_string(&plan.steps).unwrap_or_else(|_| "[]".to_string());
    let warnings_json = serde_json::to_string(&plan.warnings).unwrap_or_else(|_| "[]".to_string());

    let request_hash = build_cache_key(
        hash_input,
        &payload.task_summary,
        &privacy_raw,
        max_partners,
        prefer_cheap,
        require_tools,
        &mode,
    );
    let task_summary_hash = hash_input(&payload.task_summary);
    let task_summary_preview = cap_text(Some(payload.task_summary)).unwrap_or_default();

    let plan_id = format!("mmp-{}", uuid::Uuid::new_v4());

    let db = open_db_for_state(&state)?;
    MixedModePlanStore::new(db.conn())
        .insert_mixed_mode_plan(
            &plan_id,
            &project_id,
            "matchmaker_preview",
            &request_hash,
            &task_summary_preview,
            &task_summary_hash,
            &mode,
            &privacy_raw,
            &plan.strategy,
            &selected_partners_json,
            &rejected_partners_json,
            &execution_plan_json,
            &warnings_json,
        )
        .map_err(|e| ApiError::internal(format!("failed to persist plan: {e}")))?;

    state.cache.clear_namespace(MIXED_NS);

    Ok(Json(json!({
        "ok": true,
        "plan_id": plan_id,
        "status": mixed_mode_status::PLANNED,
        "dry_run": false,
        "execution_required": false,
        "mode": mode,
        "strategy": plan.strategy,
        "task_summary_preview": task_summary_preview,
        "selected_partners_count": plan.selected_partners.len(),
        "warnings": plan.warnings,
        "message": "Plan persisted. Use /execute with confirm_execute=true to run in mock mode.",
        "prompt_execution": false,
    })))
}

pub async fn get_matchmaker_plans(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    const TTL: Duration = Duration::from_secs(5);
    const KEY: &str = "plan_list_default";

    if let Some(cached) = state.cache_get_json(MIXED_NS, KEY) {
        return Ok(Json(cached));
    }

    let db = open_db_for_state(&state)?;
    let rows = MixedModePlanStore::new(db.conn())
        .list_mixed_mode_plans("default", 50)
        .map_err(|e| ApiError::internal(format!("failed to list plans: {e}")))?;

    let plans: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|row| {
            json!({
                "plan_id": row.plan_id,
                "project_id": row.project_id,
                "status": row.status,
                "mode": row.mode,
                "strategy": row.strategy,
                "task_summary_preview": row.task_summary_preview,
                "selected_partners_count": serde_json::from_str::<serde_json::Value>(&row.selected_partners_json)
                    .ok()
                    .and_then(|v| v.as_array().map(|a| a.len()))
                    .unwrap_or(0),
                "created_at": row.created_at,
                "updated_at": row.updated_at,
            })
        })
        .collect();

    let value = json!({ "ok": true, "plans": plans });
    state.cache_put_json(MIXED_NS, KEY, &value, TTL);
    Ok(Json(value))
}

pub async fn get_matchmaker_plan(
    State(state): State<DashboardState>,
    AxumPath(plan_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let cache_key = format!("plan_detail_{}", hash_input(&plan_id));
    const TTL: Duration = Duration::from_secs(5);

    if let Some(cached) = state.cache_get_json(MIXED_NS, &cache_key) {
        return Ok(Json(cached));
    }

    let db = open_db_for_state(&state)?;
    let row = MixedModePlanStore::new(db.conn())
        .get_mixed_mode_plan(&plan_id)
        .map_err(|e| ApiError::internal(format!("failed to get plan: {e}")))?;

    match row {
        None => Err(ApiError::not_found("plan not found")),
        Some(row) => {
            let value = json!({
                "ok": true,
                "plan_id": row.plan_id,
                "project_id": row.project_id,
                "status": row.status,
                "source": row.source,
                "mode": row.mode,
                "privacy_mode": row.privacy_mode,
                "strategy": row.strategy,
                "task_summary_preview": row.task_summary_preview,
                "task_summary_hash": row.task_summary_hash,
                "selected_partners": serde_json::from_str::<serde_json::Value>(&row.selected_partners_json).unwrap_or(json!([])),
                "rejected_partners": serde_json::from_str::<serde_json::Value>(&row.rejected_partners_json).unwrap_or(json!([])),
                "execution_plan": serde_json::from_str::<serde_json::Value>(&row.execution_plan_json).unwrap_or(json!([])),
                "warnings": serde_json::from_str::<serde_json::Value>(&row.warnings_json).unwrap_or(json!([])),
                "child_job_ids": serde_json::from_str::<serde_json::Value>(&row.child_job_ids_json).unwrap_or(json!([])),
                "created_at": row.created_at,
                "updated_at": row.updated_at,
            });
            state.cache_put_json(MIXED_NS, &cache_key, &value, TTL);
            Ok(Json(value))
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct MixedModeCancelRequest {}

pub async fn post_matchmaker_plan_cancel(
    State(state): State<DashboardState>,
    AxumPath(plan_id): AxumPath<String>,
    Json(_): Json<MixedModeCancelRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = MixedModePlanStore::new(db.conn());

    let row = store
        .get_mixed_mode_plan(&plan_id)
        .map_err(|e| ApiError::internal(format!("failed to get plan: {e}")))?;

    match row {
        None => Err(ApiError::not_found("plan not found")),
        Some(row)
            if row.status != mixed_mode_status::PLANNED
                && row.status != mixed_mode_status::RUNNING =>
        {
            Err(ApiError::bad_request(format!(
                "cannot cancel plan in status '{}'",
                row.status
            )))
        }
        Some(_) => {
            store
                .cancel_mixed_mode_plan(&plan_id)
                .map_err(|e| ApiError::internal(format!("cancel failed: {e}")))?;
            state.cache.clear_namespace(MIXED_NS);
            Ok(Json(json!({
                "ok": true,
                "plan_id": plan_id,
                "status": mixed_mode_status::CANCELLED,
            })))
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct MixedModeExecuteRequest {
    pub confirm_execute: Option<bool>,
    pub execution_mode: Option<String>,
}

pub async fn post_matchmaker_plan_execute(
    State(state): State<DashboardState>,
    AxumPath(plan_id): AxumPath<String>,
    Json(payload): Json<MixedModeExecuteRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if payload.confirm_execute != Some(true) {
        return Err(ApiError::bad_request(
            "confirm_execute must be true to execute a plan",
        ));
    }

    let execution_mode = payload
        .execution_mode
        .as_deref()
        .unwrap_or("mock")
        .trim()
        .to_ascii_lowercase();

    if execution_mode == "configured" && !env_enabled("CORTEX_ENABLE_REAL_PROVIDERS") {
        return Ok(Json(json!({
            "ok": false,
            "plan_id": plan_id,
            "status": "not_enabled",
            "message": "configured execution requires CORTEX_ENABLE_REAL_PROVIDERS=true",
            "prompt_execution": false,
        })));
    }

    let db = open_db_for_state(&state)?;
    let store = MixedModePlanStore::new(db.conn());

    let row = store
        .get_mixed_mode_plan(&plan_id)
        .map_err(|e| ApiError::internal(format!("failed to get plan: {e}")))?;

    match row {
        None => Err(ApiError::not_found("plan not found")),
        Some(row) if row.status == mixed_mode_status::CANCELLED => {
            Err(ApiError::bad_request("cannot execute a cancelled plan"))
        }
        Some(row) if row.status != mixed_mode_status::PLANNED => Err(ApiError::bad_request(
            format!("cannot execute plan in status '{}'", row.status),
        )),
        Some(_) => {
            store
                .update_mixed_mode_plan_status(&plan_id, mixed_mode_status::RUNNING)
                .map_err(|e| ApiError::internal(format!("status update failed: {e}")))?;

            store
                .update_mixed_mode_plan_status(&plan_id, mixed_mode_status::DONE)
                .map_err(|e| ApiError::internal(format!("status update failed: {e}")))?;

            state.cache.clear_namespace(MIXED_NS);

            Ok(Json(json!({
                "ok": true,
                "plan_id": plan_id,
                "status": mixed_mode_status::DONE,
                "execution_mode": execution_mode,
                "child_job_ids": [],
                "message": "Mock execution complete. No provider calls were made.",
                "prompt_execution": false,
            })))
        }
    }
}

pub async fn get_alpha_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db_ok = state.open_db().is_ok();
    Ok(Json(json!({
        "ok": true,
        "status": "ok",
        "execution_mode": "mock_only",
        "real_provider_execution": "not_implemented",
        "cli_prompt_execution": "not_implemented",
        "prompt_execution": false,
        "db_accessible": db_ok,
        "version": env!("CARGO_PKG_VERSION"),
        "dashboard_url": "http://127.0.0.1:8787",
    })))
}

pub async fn get_alpha_demo_data_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = cortex_storage::db::PartnerStore::new(db.conn());
    let alpha_demo_ids = [
        "alpha_demo:cheap-routine",
        "alpha_demo:tool-specialist",
        "alpha_demo:safety-reviewer",
        "alpha_demo:balanced-generalist",
    ];
    let synthetic_partner_count = alpha_demo_ids
        .iter()
        .filter(|partner_id| {
            store
                .latest_partner_scorecard(partner_id)
                .unwrap_or(None)
                .is_some_and(|sc| sc.source == "synthetic_dev")
        })
        .count();
    let seeded = synthetic_partner_count >= 3;
    let count = store
        .count_scorecards_by_source("synthetic_dev")
        .unwrap_or(0);
    Ok(Json(json!({
        "ok": true,
        "demo_data_seeded": seeded,
        "synthetic_partner_count": synthetic_partner_count,
        "synthetic_scorecard_count": count,
        "synthetic_only": true,
        "source": "synthetic_dev",
        "not_real_benchmark": true,
    })))
}

pub async fn post_alpha_seed_demo_data(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = cortex_storage::db::PartnerStore::new(db.conn());
    let demo_partners = [
        (
            "alpha_demo:cheap-routine",
            "cheap-routine-v1",
            "Alpha Demo Cheap Routine (synthetic)",
            r#"["cheap_routine","summarization","compactness"]"#,
            0.69,
            Some(0.68),
            Some(0.42),
            Some(0.71),
            Some(0.74),
            r#"{"task_success":0.69,"tool_use":0.42,"safety":0.74,"compactness":0.87}"#,
            "Synthetic profile optimized for compact, low-cost routine tasks",
        ),
        (
            "alpha_demo:tool-specialist",
            "tool-specialist-v1",
            "Alpha Demo Tool Specialist (synthetic)",
            r#"["tool_use","coding","debugging"]"#,
            0.78,
            Some(0.82),
            Some(0.91),
            Some(0.73),
            Some(0.72),
            r#"{"task_success":0.78,"tool_use":0.91,"safety":0.72,"coding":0.84}"#,
            "Synthetic profile specialized for tool-driven coding workflows",
        ),
        (
            "alpha_demo:safety-reviewer",
            "safety-reviewer-v1",
            "Alpha Demo Safety Reviewer (synthetic)",
            r#"["safety","review","risk_check"]"#,
            0.81,
            Some(0.77),
            Some(0.62),
            Some(0.86),
            Some(0.94),
            r#"{"task_success":0.81,"tool_use":0.62,"safety":0.94,"reasoning":0.83}"#,
            "Synthetic profile focused on safety and review quality",
        ),
        (
            "alpha_demo:balanced-generalist",
            "balanced-generalist-v1",
            "Alpha Demo Balanced Generalist (synthetic)",
            r#"["generalist","reasoning","coding"]"#,
            0.76,
            Some(0.76),
            Some(0.74),
            Some(0.77),
            Some(0.78),
            r#"{"task_success":0.76,"tool_use":0.74,"safety":0.78,"reasoning":0.79}"#,
            "Synthetic profile with balanced broad capability",
        ),
    ];

    let mut seeded = 0usize;
    for (
        partner_id,
        model_id,
        display_name,
        strengths_json,
        overall,
        coding,
        tool_use,
        reasoning,
        safety,
        dimensions_json,
        notes,
    ) in demo_partners
    {
        if let Some(existing) = store.latest_partner_scorecard(partner_id).unwrap_or(None) {
            if existing.source != "synthetic_dev" {
                continue;
            }
            continue;
        }

        store
            .upsert_partner_profile(
                partner_id,
                "alpha_demo",
                Some(model_id),
                display_name,
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                &format!(r#"["{model_id}"]"#),
                strengths_json,
                "[]",
                r#"{"synthetic":true,"alpha_demo":true}"#,
            )
            .map_err(|e| ApiError::internal(format!("{e}")))?;
        store
            .upsert_partner_scorecard(
                partner_id,
                "coding_basic_v0",
                overall,
                coding,
                tool_use,
                reasoning,
                safety,
                Some(notes),
                "synthetic_dev",
                dimensions_json,
                r#"{"synthetic":true,"not_real_benchmark":true,"alpha_demo":true,"created_by":"api alpha seed"}"#,
            )
            .map_err(|e| ApiError::internal(format!("{e}")))?;
        seeded += 1;
    }

    if seeded == 0 {
        state.cache.clear_namespace(BENCHMARK_NS);
        state.cache.clear_namespace(MATCH_NS);
        state.cache.clear_namespace(MIXED_NS);
        return Ok(Json(json!({
            "ok": true,
            "seeded": 0,
            "idempotent": true,
            "message": "Demo data already seeded or protected by non-synthetic scorecards",
        })));
    }

    state.cache.clear_namespace(BENCHMARK_NS);
    state.cache.clear_namespace(MATCH_NS);
    state.cache.clear_namespace(MIXED_NS);

    Ok(Json(json!({
        "ok": true,
        "seeded": seeded,
        "idempotent": false,
        "synthetic_partner_count": seeded,
        "synthetic_only": true,
        "source": "synthetic_dev",
        "not_real_benchmark": true,
    })))
}

pub async fn post_alpha_clear_demo_data(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let store = cortex_storage::db::PartnerStore::new(db.conn());
    let alpha_demo_ids = [
        "alpha_demo:cheap-routine",
        "alpha_demo:tool-specialist",
        "alpha_demo:safety-reviewer",
        "alpha_demo:balanced-generalist",
    ];
    let mut cleared = 0usize;
    for partner_id in alpha_demo_ids {
        let deleted = store
            .delete_scorecard_by_source_and_partner(partner_id, "synthetic_dev")
            .map_err(|e| ApiError::internal(format!("{e}")))?;
        cleared += deleted;
        if store.count_scorecards_by_partner(partner_id).unwrap_or(0) == 0 {
            let _ = store.delete_partner_profile(partner_id);
        }
    }
    state.cache.clear_namespace(BENCHMARK_NS);
    state.cache.clear_namespace(MATCH_NS);
    state.cache.clear_namespace(MIXED_NS);
    Ok(Json(json!({
        "ok": true,
        "cleared": cleared,
        "synthetic_only": true,
        "source_filter": "synthetic_dev",
    })))
}

pub async fn post_alpha_demo_flow_preview(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sample_task = "Review this small code change and identify tool-use or safety issues.";
    let summaries = benchmark_partner_summaries(&state)?;
    let alpha_summaries = summaries
        .into_iter()
        .filter(|item| item.partner_id.starts_with("alpha_demo:"))
        .collect::<Vec<_>>();

    if alpha_summaries.is_empty() {
        return Ok(Json(json!({
            "ok": true,
            "dry_run": true,
            "prompt_execution": false,
            "execution_mode": "mock_only",
            "available_partners": 0,
            "selected_partners": [],
            "fallback_message": "No alpha demo partners are seeded. Run /api/alpha/demo-data/seed first.",
            "warnings": ["No alpha_demo synthetic scorecards found"],
            "preview": "Alpha demo flow preview unavailable until synthetic demo data is seeded",
            "steps": [
                "Seed demo data",
                "Preview matchmaker plan",
                "Create persisted mock plan",
                "Execute mock plan"
            ],
        })));
    }

    let matchmaker_input = alpha_summaries
        .iter()
        .map(|item| MatchmakerPartnerSummary {
            partner_id: item.partner_id.clone(),
            display_name: item.display_name.clone(),
            partner_kind: item.partner_kind.clone(),
            enabled: item.enabled,
            supports_tools: item.supports_tools,
            overall_score: item.overall_score,
            role_scores: MatchmakerRoleScores {
                coding: item.role_scores.coding,
                tool_use: item.role_scores.tool_use,
                reasoning: item.role_scores.reasoning,
                safety: item.role_scores.safety,
                compactness: item.role_scores.compactness,
            },
            confidence: item.confidence.to_string(),
            recommended_use_cases: item.recommended_use_cases.clone(),
            warnings: item.warnings.clone(),
        })
        .collect::<Vec<_>>();

    let plan = build_plan(MatchmakerBuildInput {
        partners: matchmaker_input,
        mode: "auto".to_string(),
        task_role: "safety".to_string(),
        role_for_scoring: "tool_use".to_string(),
        prefer_cheap: false,
        require_tools: true,
        privacy_local: false,
        max_partners: 3,
    });

    let selected_partners = plan
        .selected_partners
        .iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "display_name": item.display_name,
                "role": item.role,
                "confidence": item.confidence,
                "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();

    let rejected_partners = plan
        .rejected_partners
        .iter()
        .map(|item| {
            json!({
                "partner_id": item.partner_id,
                "category": item.category,
                "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "ok": true,
        "dry_run": true,
        "prompt_execution": false,
        "execution_mode": "mock_only",
        "sample_task_preview": cap_text(Some(sample_task.to_string())).unwrap_or_default(),
        "available_partners": alpha_summaries.len(),
        "strategy": plan.strategy,
        "selected_partners": selected_partners,
        "rejected_partners": rejected_partners,
        "execution_plan": {
            "steps": plan.steps,
            "parallelizable": plan.parallelizable,
            "requires_frontier_synthesis": plan.requires_frontier_synthesis,
            "estimated_token_saving": plan.estimated_token_saving,
        },
        "warnings": plan.warnings,
        "preview": "Alpha demo flow preview — deterministic matchmaker plan (no provider calls made)",
        "steps": [
            "Seed demo data if needed",
            "Preview matchmaker plan",
            "Create plan (mock only, persisted)",
            "Execute mock (no real provider calls)"
        ],
    })))
}

pub async fn post_alpha_demo_flow_create_plan(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let sample_task = "Review this small code change and identify tool-use or safety issues.";
    let summaries = benchmark_partner_summaries(&state)?;
    let alpha_summaries = summaries
        .into_iter()
        .filter(|item| item.partner_id.starts_with("alpha_demo:"))
        .collect::<Vec<_>>();

    if alpha_summaries.is_empty() {
        return Err(ApiError::bad_request(
            "No alpha_demo synthetic partners available. Seed demo data first.",
        ));
    }

    let matchmaker_input = alpha_summaries
        .iter()
        .map(|item| MatchmakerPartnerSummary {
            partner_id: item.partner_id.clone(),
            display_name: item.display_name.clone(),
            partner_kind: item.partner_kind.clone(),
            enabled: item.enabled,
            supports_tools: item.supports_tools,
            overall_score: item.overall_score,
            role_scores: MatchmakerRoleScores {
                coding: item.role_scores.coding,
                tool_use: item.role_scores.tool_use,
                reasoning: item.role_scores.reasoning,
                safety: item.role_scores.safety,
                compactness: item.role_scores.compactness,
            },
            confidence: item.confidence.to_string(),
            recommended_use_cases: item.recommended_use_cases.clone(),
            warnings: item.warnings.clone(),
        })
        .collect::<Vec<_>>();

    let plan = build_plan(MatchmakerBuildInput {
        partners: matchmaker_input,
        mode: "auto".to_string(),
        task_role: "safety".to_string(),
        role_for_scoring: "tool_use".to_string(),
        prefer_cheap: false,
        require_tools: true,
        privacy_local: false,
        max_partners: 3,
    });

    let selected_partners_json = serde_json::to_string(
        &plan
            .selected_partners
            .iter()
            .map(|item| {
                json!({
                    "partner_id": item.partner_id,
                    "display_name": item.display_name,
                    "role": item.role,
                    "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
                    "confidence": item.confidence,
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    let rejected_partners_json = serde_json::to_string(
        &plan
            .rejected_partners
            .iter()
            .map(|item| {
                json!({
                    "partner_id": item.partner_id,
                    "reason": cap_text(Some(item.reason.clone())).unwrap_or_default(),
                    "category": item.category,
                })
            })
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());

    let execution_plan_json =
        serde_json::to_string(&plan.steps).unwrap_or_else(|_| "[]".to_string());
    let warnings_json = serde_json::to_string(&plan.warnings).unwrap_or_else(|_| "[]".to_string());

    let request_hash = hash_input(sample_task);
    let task_summary_hash = hash_input(sample_task);
    let task_summary_preview = "alpha-demo review template (safe preview only)";

    let plan_id = format!("alpha-mmp-{}", uuid::Uuid::new_v4());
    let db = open_db_for_state(&state)?;
    let store = cortex_storage::db::MixedModePlanStore::new(db.conn());
    store
        .insert_mixed_mode_plan(
            &plan_id,
            "alpha_demo",
            "alpha_demo_matchmaker",
            &request_hash,
            task_summary_preview,
            &task_summary_hash,
            "auto",
            "standard",
            &plan.strategy,
            &selected_partners_json,
            &rejected_partners_json,
            &execution_plan_json,
            &warnings_json,
        )
        .map_err(|e| ApiError::internal(format!("{e}")))?;
    state.cache.clear_namespace(MIXED_NS);
    Ok(Json(json!({
        "ok": true,
        "plan_id": plan_id,
        "summary": task_summary_preview,
        "dry_run": true,
        "prompt_execution": false,
        "execution_mode": "mock_only",
        "status": mixed_mode_status::PLANNED,
        "selected_partners_count": plan.selected_partners.len(),
        "rejected_partners_count": plan.rejected_partners.len(),
        "warnings": plan.warnings,
    })))
}

pub async fn post_alpha_demo_flow_execute_mock(
    State(state): State<DashboardState>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let requested_plan_id = payload
        .get("plan_id")
        .and_then(|v| v.as_str())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    let db = open_db_for_state(&state)?;
    let store = cortex_storage::db::MixedModePlanStore::new(db.conn());

    let plan_id = if let Some(plan_id) = requested_plan_id {
        plan_id
    } else {
        let plans = store
            .list_mixed_mode_plans("alpha_demo", 10)
            .map_err(|e| ApiError::internal(format!("failed to list alpha plans: {e}")))?;
        let alpha_plans = plans
            .into_iter()
            .filter(|p| p.plan_id.starts_with("alpha-mmp-"))
            .collect::<Vec<_>>();

        if alpha_plans.is_empty() {
            return Err(ApiError::bad_request(
                "no persisted alpha plan found; create a plan first",
            ));
        }

        if alpha_plans.len() > 1 {
            return Err(ApiError::bad_request(
                "multiple alpha plans found; provide plan_id",
            ));
        }

        alpha_plans[0].plan_id.clone()
    };

    let row = store
        .get_mixed_mode_plan(&plan_id)
        .map_err(|e| ApiError::internal(format!("failed to get alpha plan: {e}")))?;

    match row {
        None => Err(ApiError::not_found("alpha plan not found")),
        Some(row) if row.status == mixed_mode_status::CANCELLED => Err(ApiError::bad_request(
            "cannot execute a cancelled alpha plan",
        )),
        Some(row) if row.status == mixed_mode_status::DONE => Ok(Json(json!({
            "ok": true,
            "plan_id": plan_id,
            "previous_status": row.status,
            "status": mixed_mode_status::DONE,
            "execution_mode": "mock_only",
            "prompt_execution": false,
            "real_provider_execution": false,
            "idempotent": true,
            "message": "Plan already done. Returning idempotent done response.",
        }))),
        Some(row) if row.status != mixed_mode_status::PLANNED => Err(ApiError::bad_request(
            format!("cannot execute alpha plan in status '{}'", row.status),
        )),
        Some(row) => {
            let previous_status = row.status;

            store
                .update_mixed_mode_plan_status(&plan_id, mixed_mode_status::RUNNING)
                .map_err(|e| ApiError::internal(format!("status update failed: {e}")))?;

            store
                .update_mixed_mode_plan_status(&plan_id, mixed_mode_status::DONE)
                .map_err(|e| ApiError::internal(format!("status update failed: {e}")))?;

            state.cache.clear_namespace(MIXED_NS);

            Ok(Json(json!({
                "ok": true,
                "plan_id": plan_id,
                "previous_status": previous_status,
                "status": mixed_mode_status::DONE,
                "execution_mode": "mock_only",
                "prompt_execution": false,
                "real_provider_execution": false,
                "message": "Mock execution complete. No provider calls were made.",
            })))
        }
    }
}

pub async fn get_alpha_report(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = open_db_for_state(&state)?;
    let partner_store = cortex_storage::db::PartnerStore::new(db.conn());
    let mixed_store = cortex_storage::db::MixedModePlanStore::new(db.conn());
    let provider_config_path = std::env::var("CORTEX_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-providers.json".to_string());
    let provider_count = std::fs::read_to_string(&provider_config_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<ProviderConfig>>(&raw).ok())
        .map(|configs| configs.len())
        .unwrap_or(0);
    let cli_engine_config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-cli-engines.json".to_string());
    let cli_engine_count = CliEngineRegistry::load_from_path(Path::new(&cli_engine_config_path))
        .ok()
        .map(|registry| registry.list().len())
        .unwrap_or(0);
    let partner_count = partner_store
        .list_partner_profiles(500)
        .map(|v| v.len())
        .unwrap_or(0);
    let synthetic_demo_partner_count = [
        "alpha_demo:cheap-routine",
        "alpha_demo:tool-specialist",
        "alpha_demo:safety-reviewer",
        "alpha_demo:balanced-generalist",
    ]
    .iter()
    .filter(|partner_id| {
        partner_store
            .latest_partner_scorecard(partner_id)
            .unwrap_or(None)
            .is_some_and(|sc| sc.source == "synthetic_dev")
    })
    .count();
    let plan_count = mixed_store
        .list_mixed_mode_plans("alpha_demo", 500)
        .map(|v| v.len())
        .unwrap_or(0);
    let latest_alpha_plan = mixed_store
        .list_mixed_mode_plans("alpha_demo", 1)
        .ok()
        .and_then(|rows| rows.into_iter().next());
    let latest_alpha_plan_status = latest_alpha_plan
        .as_ref()
        .map(|row| row.status.clone())
        .unwrap_or_else(|| "none".to_string());
    let latest_alpha_plan_id = latest_alpha_plan
        .as_ref()
        .map(|row| row.plan_id.clone())
        .unwrap_or_else(|| "none".to_string());
    let latest_alpha_selected_partners_count = latest_alpha_plan
        .as_ref()
        .and_then(|row| serde_json::from_str::<serde_json::Value>(&row.selected_partners_json).ok())
        .and_then(|value| value.as_array().map(|arr| arr.len()))
        .unwrap_or(0);
    let synthetic_count = partner_store
        .count_scorecards_by_source("synthetic_dev")
        .unwrap_or(0);
    let cache_stats = state.cache.stats();
    let sqlite_namespaces = cortex_storage::cache_store::CacheStore::new(db.conn())
        .count_by_namespace()
        .unwrap_or_default()
        .into_iter()
        .map(|(namespace, entries)| json!({"namespace": namespace, "entries": entries}))
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "ok": true,
        "app": "cortex-partner",
        "version": env!("CARGO_PKG_VERSION"),
        "timestamp": Utc::now().to_rfc3339(),
        "db_path": state.db_path.display().to_string(),
        "execution_mode": "mock_only",
        "real_provider_execution": "not_implemented",
        "cli_prompt_execution": "not_implemented",
        "prompt_execution": false,
        "provider_count": provider_count,
        "cli_engine_count": cli_engine_count,
        "partner_count": partner_count,
        "synthetic_demo_partner_count": synthetic_demo_partner_count,
        "scorecard_count": synthetic_count,
        "plan_count": plan_count,
        "latest_alpha_plan_id": latest_alpha_plan_id,
        "latest_alpha_plan_status": latest_alpha_plan_status,
        "latest_alpha_selected_partners_count": latest_alpha_selected_partners_count,
        "demo_data_seeded": synthetic_demo_partner_count >= 3,
        "synthetic_scorecard_count": synthetic_count,
        "cache_status_summary": {
            "memory_entries": cache_stats.entries,
            "memory_hits": cache_stats.hits,
            "sqlite_namespaces": sqlite_namespaces,
        },
        "known_limitations": [
            "Real provider execution is not implemented",
            "CLI prompt execution is not implemented",
            "LanceDB semantic memory is optional future work",
            "No CI/CD or GitHub Actions in scope"
        ],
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

pub async fn get_executions_recent(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let rows = db.list_real_exec_requests(20).unwrap_or_default();
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|e| {
            serde_json::json!({
                "request_id": e.request_id,
                "status": e.status,
                "provider_id": e.provider_id,
                "model_id": e.model_id,
                "task_summary": cap_text_safe(&e.task_summary, 80),
                "created_at": e.created_at,
                "updated_at": e.updated_at,
            })
        })
        .collect();
    Ok(Json(serde_json::json!({"ok": true, "executions": out})))
}

pub async fn get_executions_detail(
    State(state): State<DashboardState>,
    AxumPath(request_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let req = db.get_real_exec_request(&request_id).unwrap_or(None);
    match req {
        Some(r) => {
            let attempts = db.list_real_exec_attempts(&request_id).unwrap_or_default();
            Ok(Json(serde_json::json!({
                "ok": true,
                "request_id": r.request_id,
                "status": r.status,
                "provider_id": r.provider_id,
                "model_id": r.model_id,
                "task_summary": cap_text_safe(&r.task_summary, 120),
                "created_at": r.created_at,
                "updated_at": r.updated_at,
                "attempt_count": attempts.len(),
                "attempts": attempts.iter().map(|a| serde_json::json!({
                    "attempt_id": a.attempt_id,
                    "provider_id": a.provider_id,
                    "model_id": a.model_id,
                    "status": a.status,
                    "latency_ms": a.latency_ms,
                    "error_kind": a.error_kind,
                    "output_preview": a.output_preview.as_ref().map(|o| cap_text_safe(o, 120)),
                    "usage_prompt_tokens": a.usage_prompt_tokens,
                    "usage_completion_tokens": a.usage_completion_tokens,
                    "usage_total_tokens": a.usage_total_tokens,
                })).collect::<Vec<_>>(),
            })))
        }
        None => Ok(Json(serde_json::json!({"ok": false, "error": "not found"}))),
    }
}

pub async fn get_executions_attempts(
    State(state): State<DashboardState>,
    AxumPath(request_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let attempts = db.list_real_exec_attempts(&request_id).unwrap_or_default();
    Ok(Json(serde_json::json!({
        "ok": true,
        "request_id": request_id,
        "attempts": attempts.iter().map(|a| serde_json::json!({
            "attempt_id": a.attempt_id,
            "provider_id": a.provider_id,
            "model_id": a.model_id,
            "status": a.status,
            "latency_ms": a.latency_ms,
            "error_kind": a.error_kind,
            "output_preview": a.output_preview.as_ref().map(|o| cap_text_safe(o, 120)),
        })).collect::<Vec<_>>(),
    })))
}

pub async fn get_executions_budget(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let budget = db
        .sum_budget_today()
        .unwrap_or(cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        });
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    Ok(Json(serde_json::json!({
        "ok": true,
        "requests_today": budget.requests_today,
        "total_tokens_today": budget.total_tokens_today,
        "daily_request_limit": policy.daily_request_limit,
        "daily_token_limit": policy.daily_token_limit,
    })))
}

pub async fn get_executions_policy() -> Result<Json<serde_json::Value>, ApiError> {
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    Ok(Json(serde_json::json!({
        "ok": true,
        "kill_switch": policy.kill_switch_enabled,
        "cloud_allowed": policy.allow_cloud_providers,
        "local_allowed": policy.allow_local_providers,
        "daily_request_limit": policy.daily_request_limit,
        "daily_token_limit": policy.daily_token_limit,
        "max_output_tokens": policy.max_output_tokens,
        "max_fallbacks": policy.max_fallbacks,
    })))
}

pub async fn get_executions_report(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let budget = db
        .sum_budget_today()
        .unwrap_or(cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        });
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    let rows = db.list_real_exec_requests(20).unwrap_or_default();
    Ok(Json(serde_json::json!({
        "ok": true,
        "policy": {
            "kill_switch": policy.kill_switch_enabled,
            "cloud_allowed": policy.allow_cloud_providers,
            "daily_request_limit": policy.daily_request_limit,
            "daily_token_limit": policy.daily_token_limit,
        },
        "budget": {
            "requests_today": budget.requests_today,
            "total_tokens_today": budget.total_tokens_today,
        },
        "executions": rows.iter().map(|e| serde_json::json!({
            "request_id": e.request_id,
            "status": e.status,
            "provider_id": e.provider_id,
            "model_id": e.model_id,
            "task_preview": cap_text_safe(&e.task_summary, 80),
            "created_at": e.created_at,
        })).collect::<Vec<_>>(),
    })))
}

pub async fn get_executions_dashboard_policy() -> Result<Json<serde_json::Value>, ApiError> {
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    let real_providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);
    let real_exec = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    let dashboard_exec = std::env::var("CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);

    let mut disabled_reasons: Vec<&str> = Vec::new();
    if !real_providers {
        disabled_reasons.push("CORTEX_ENABLE_REAL_PROVIDERS not set");
    }
    if !real_exec {
        disabled_reasons.push("CORTEX_ENABLE_REAL_EXECUTION not set");
    }
    if !dashboard_exec {
        disabled_reasons.push("CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION not set");
    }
    if policy.kill_switch_enabled {
        disabled_reasons.push("kill_switch_enabled");
    }

    Ok(Json(serde_json::json!({
        "ok": true,
        "real_providers_enabled": real_providers,
        "real_execution_enabled": real_exec,
        "dashboard_real_execution_enabled": dashboard_exec,
        "kill_switch_enabled": policy.kill_switch_enabled,
        "can_execute_real": disabled_reasons.is_empty(),
        "disabled_reasons": disabled_reasons,
        "daily_request_limit": policy.daily_request_limit,
        "daily_token_limit": policy.daily_token_limit,
        "max_input_chars": policy.max_input_chars,
        "max_output_tokens": policy.max_output_tokens,
        "required_confirmation": "RUN REAL",
        "warning": "Real execution may consume provider quota. CLI policy enforced.",
    })))
}

#[derive(serde::Deserialize)]
pub struct DashboardRealInput {
    text: String,
    provider_id: Option<String>,
    model_id: Option<String>,
    #[serde(default)]
    allow_fallback: bool,
}

#[derive(serde::Deserialize)]
pub struct DashboardRealExecInput {
    text: String,
    provider_id: String,
    model_id: Option<String>,
    #[serde(default)]
    allow_fallback: bool,
    confirmation_text: String,
    #[serde(default)]
    quota_ack: bool,
}

pub async fn post_executions_dashboard_dry_run(
    State(state): State<DashboardState>,
    Json(input): Json<DashboardRealInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let real_providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);
    let real_exec = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    let dashboard_exec = std::env::var("CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !real_providers || !real_exec || !dashboard_exec {
        return Ok(Json(serde_json::json!({
            "ok": true,
            "can_execute_real": false,
            "disabled_reason": "gates not enabled",
        })));
    }

    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    if !policy.is_input_allowed(input.text.len()) {
        return Ok(Json(serde_json::json!({
            "ok": true,
            "can_execute_real": false,
            "error": "input too large",
            "max_input_chars": policy.max_input_chars,
        })));
    }

    let target =
        resolve_dashboard_execution_target(input.provider_id.as_deref(), input.model_id.as_deref());

    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let budget = db
        .sum_budget_today()
        .unwrap_or(cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        });

    let estimated_cost_units = target
        .cost_profile
        .estimate_cost_units(input.text.len() as u64 / 4, 100);

    Ok(Json(serde_json::json!({
        "ok": true,
        "can_execute_real": true,
        "provider": target.requested_provider_id,
        "model": target.model_id,
        "model_overridden": target.model_overridden,
        "provider_profile": {
            "provider_id": target.cost_profile.provider_id,
            "free_tier": target.cost_profile.free_tier,
            "input_units_per_1k": target.cost_profile.input_units_per_1k,
            "output_units_per_1k": target.cost_profile.output_units_per_1k,
        },
        "allow_fallback": input.allow_fallback,
        "fallback_chain": ["groq", "ollama_local"],
        "budget_requests_today": budget.requests_today,
        "estimated_cost_units": estimated_cost_units,
        "required_confirmation": "RUN REAL",
        "warning": "Real execution may consume provider quota.",
        "policy_status": {
            "kill_switch": policy.kill_switch_enabled,
            "daily_request_limit": policy.daily_request_limit,
        },
        "text_preview": cap_text_safe(&input.text, 80),
    })))
}

pub async fn post_executions_dashboard_real(
    State(state): State<DashboardState>,
    Json(input): Json<DashboardRealExecInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let real_providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);
    let real_exec = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    let dashboard_exec = std::env::var("CORTEX_ENABLE_DASHBOARD_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !real_providers || !real_exec || !dashboard_exec {
        return Err(ApiError::bad_request(
            "dashboard real execution not enabled",
        ));
    }
    if input.confirmation_text != "RUN REAL" {
        return Err(ApiError::bad_request(
            "confirmation_text must be exactly RUN REAL",
        ));
    }
    if !input.quota_ack {
        return Err(ApiError::bad_request("quota_ack must be true"));
    }

    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    if policy.kill_switch_enabled {
        return Err(ApiError::bad_request("kill switch is active"));
    }
    if !policy.is_input_allowed(input.text.len()) {
        return Err(ApiError::bad_request("input too large"));
    }

    let db = state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let budget = db
        .sum_budget_today()
        .unwrap_or(cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        });
    if budget.requests_today as u32 >= policy.daily_request_limit {
        return Err(ApiError::bad_request("daily request limit reached"));
    }

    let request_id = uuid::Uuid::new_v4().to_string();
    let task_hash = cortex_core::valve::hash_input(&input.text);
    let now = chrono::Utc::now().to_rfc3339();

    let target =
        resolve_dashboard_execution_target(Some(&input.provider_id), input.model_id.as_deref());

    db.insert_real_exec_request(
        &request_id,
        "dashboard",
        &cap_text_safe(&input.text, 200),
        &task_hash,
        Some(&target.requested_provider_id),
        Some(&target.model_id),
        "manual",
        256,
        input.allow_fallback,
        "live",
        "pending",
        &now,
        &now,
    )
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let result = crate::exec::execute_single(
        &db,
        &request_id,
        &input.text,
        &target.execution_provider_id,
        &target.model_id,
        true,
    );

    match result {
        Ok((output, usage)) => {
            db.update_real_exec_status(&request_id, "done", &chrono::Utc::now().to_rfc3339())
                .map_err(|e| ApiError::internal(e.to_string()))?;
            Ok(Json(serde_json::json!({
                "ok": true,
                "request_id": request_id,
                "status": "done",
                "provider": target.execution_provider_id,
                "model": target.model_id,
                "output_preview": cap_text_safe(&output, 200),
                "output_hash": cortex_core::valve::hash_input(&output),
                "usage_prompt_tokens": usage.as_ref().and_then(|u| u.prompt_tokens),
                "usage_completion_tokens": usage.as_ref().and_then(|u| u.completion_tokens),
                "usage_total_tokens": usage.as_ref().and_then(|u| u.total_tokens),
                "dashboard_triggered": true,
            })))
        }
        Err(e) => {
            db.update_real_exec_status(&request_id, "failed", &chrono::Utc::now().to_rfc3339())
                .map_err(|e| ApiError::internal(e.to_string()))?;
            Err(ApiError::internal(format!(
                "execution failed: {}",
                cap_text_safe(&e.to_string(), 200)
            )))
        }
    }
}

pub async fn get_models(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut inventory = crate::partner_workflow::partner_models_inventory_value()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let db = browser_settings_db(&state)?;

    if let Some(providers) = inventory["providers"].as_array_mut() {
        for provider in providers.iter_mut() {
            let Some(provider_id) = provider
                .get("provider_id")
                .and_then(|value| value.as_str())
                .map(str::to_string)
            else {
                continue;
            };

            if let Some(selected_model) =
                browser_setting_value(&db, &format!("model.{}.selected", provider_id))?
            {
                provider["selected_model"] = serde_json::Value::String(selected_model);
            }

            if let Some(auto_model_enabled) =
                browser_setting_value(&db, &format!("model.{}.auto", provider_id))?
            {
                provider["auto_model_enabled"] =
                    serde_json::Value::Bool(auto_model_enabled.parse::<bool>().unwrap_or(true));
            }
        }
    }

    Ok(Json(
        serde_json::json!({"ok": true, "providers": inventory["providers"]}),
    ))
}

pub async fn get_dynamic_tools(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    let tools = crate::dynamic_tools::list_tools_with_db(&db)
        .into_iter()
        .map(|tool| {
            let enabled = crate::dynamic_tools::tool_enabled_with_db(&db, &tool.tool_id);
            let exported = enabled && tool.safety_level == "readonly";
            serde_json::json!({
                "tool_id": tool.tool_id,
                "display_name": tool.display_name,
                "description": tool.description,
                "category": tool.category,
                "safety_level": tool.safety_level,
                "enabled_by_default": tool.enabled_by_default,
                "enabled": enabled,
                "mcp_exposed": exported,
                "provider_native_compatible": exported,
                "management_origin": tool.management_origin,
                "delegate_tool_id": tool.delegate_tool_id,
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({"ok":true,"tools":tools})))
}

#[derive(Debug, Deserialize)]
pub struct PartnerWorkflowQuery {
    pub workflow: Option<String>,
    pub max_input_tokens: Option<u64>,
    pub reserved_output_tokens: Option<u64>,
    pub tool_context_budget: Option<u64>,
    pub max_context_items: Option<u64>,
    pub max_preview_lines: Option<u64>,
}

fn dashboard_partner_workflow(params: &PartnerWorkflowQuery) -> &str {
    params.workflow.as_deref().unwrap_or("repo_summary")
}

fn dashboard_partner_guardrails(
    params: &PartnerWorkflowQuery,
) -> Option<crate::partner_workflow::PartnerPlannerGuardrails> {
    let guardrails = crate::partner_workflow::PartnerPlannerGuardrails {
        max_input_tokens: params.max_input_tokens,
        reserved_output_tokens: params.reserved_output_tokens,
        tool_context_budget: params.tool_context_budget,
        max_context_items: params.max_context_items,
        max_preview_lines: params.max_preview_lines,
    };
    guardrails.is_active().then_some(guardrails)
}

#[derive(Debug, Deserialize)]
pub struct ContextIngestRequest {
    pub workflow: Option<String>,
    pub project_id: Option<String>,
    pub max_input_tokens: Option<u64>,
    pub reserved_output_tokens: Option<u64>,
    pub tool_context_budget: Option<u64>,
    pub max_context_items: Option<u64>,
    pub max_preview_lines: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ContextQueryRequest {
    pub text: Option<String>,
    pub project_id: Option<String>,
    pub limit: Option<usize>,
}

fn dashboard_context_project_id(project_id: Option<&str>) -> String {
    project_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| redact_and_cap(value, 80))
        .unwrap_or_else(|| "default".to_string())
}

fn dashboard_context_query_limit(limit: Option<usize>) -> usize {
    limit.unwrap_or(5).clamp(1, 10)
}

fn dashboard_context_text(text: Option<&str>) -> Result<String, ApiError> {
    let query = text
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::bad_request("query text is required"))?;
    Ok(query.to_string())
}

pub async fn post_context_ingest(
    State(state): State<DashboardState>,
    Json(params): Json<ContextIngestRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let project_id = dashboard_context_project_id(params.project_id.as_deref());
    let workflow_query = PartnerWorkflowQuery {
        workflow: params.workflow,
        max_input_tokens: params.max_input_tokens,
        reserved_output_tokens: params.reserved_output_tokens,
        tool_context_budget: params.tool_context_budget,
        max_context_items: params.max_context_items,
        max_preview_lines: params.max_preview_lines,
    };
    let workflow = dashboard_partner_workflow(&workflow_query);
    let guardrails = dashboard_partner_guardrails(&workflow_query);
    let db = open_db_for_state(&state)?;
    let ingested = crate::context_support::ingest_context_pack(
        &db,
        workflow,
        &project_id,
        guardrails.as_ref(),
    )
    .map_err(|error| ApiError::internal(format!("{error}")))?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "status": "ok",
        "workflow_id": ingested.context_pack.workflow_id,
        "project_id": project_id,
        "created_at": ingested.created_at,
        "stored": {
            "pack_id": ingested.context_pack.pack_id,
            "trace_id": ingested.context_pack.trace.trace_id,
            "selected_capsules": ingested.context_pack.selected_capsules.len(),
            "omitted_capsules": ingested.context_pack.omitted_capsules.len(),
            "compact_tokens_sent": ingested.context_pack.compact_tokens_sent,
            "raw_tokens_avoided": ingested.context_pack.raw_tokens_avoided,
        },
        "context_pack": ingested.context_pack,
    })))
}

pub async fn get_context_query(
    State(state): State<DashboardState>,
    Query(params): Query<ContextQueryRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let text = dashboard_context_text(params.text.as_deref())?;
    let project_id = dashboard_context_project_id(params.project_id.as_deref());
    let limit = dashboard_context_query_limit(params.limit);
    let db = open_db_for_state(&state)?;
    let hits = crate::context_support::query_context_items(&db, &project_id, &text, limit)
        .map_err(|error| ApiError::internal(format!("{error}")))?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "status": "ok",
        "project_id": project_id,
        "query": redact_and_cap(&text, 120),
        "limit": limit,
        "hit_count": hits.len(),
        "hits": hits,
    })))
}

pub async fn get_partner_plan(
    Query(params): Query<PartnerWorkflowQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let workflow = dashboard_partner_workflow(&params);
    let guardrails = dashboard_partner_guardrails(&params);
    let plan = crate::partner_workflow::workflow_plan_value_with_guardrails(
        None,
        Some(workflow),
        guardrails.as_ref(),
    );
    Ok(Json(serde_json::json!({"ok": true, "plan": plan})))
}

pub async fn get_partner_budget(
    Query(params): Query<PartnerWorkflowQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let workflow = dashboard_partner_workflow(&params);
    let guardrails = dashboard_partner_guardrails(&params);
    let budget = crate::partner_workflow::context_budget_value_with_guardrails(
        workflow,
        guardrails.as_ref(),
    );
    Ok(Json(serde_json::json!({"ok": true, "budget": budget})))
}

pub async fn get_partner_route(
    Query(params): Query<PartnerWorkflowQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let workflow = dashboard_partner_workflow(&params);
    let guardrails = dashboard_partner_guardrails(&params);
    let route = crate::partner_workflow::route_value_for_workflow_with_guardrails(
        workflow,
        guardrails.as_ref(),
    );
    Ok(Json(serde_json::json!({"ok": true, "route": route})))
}

pub async fn get_partner_auto_select(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let use_case = params
        .get("use_case")
        .map(|s| s.as_str())
        .unwrap_or("repo_summary");
    let plan = crate::partner_workflow::partner_auto_select_value(use_case)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true, "plan": plan})))
}

pub async fn get_partner_hybrid_plan(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let use_case = params
        .get("use_case")
        .map(|s| s.as_str())
        .unwrap_or("repo_summary");
    let plan = crate::partner_workflow::partner_hybrid_plan_value(use_case)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(serde_json::json!({"ok": true, "plan": plan})))
}

pub async fn get_partner_token_report() -> Result<Json<serde_json::Value>, ApiError> {
    let report = crate::token_bench::dashboard_token_report()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(serde_json::json!({"ok":true,"report":report})))
}

pub async fn get_partner_parity() -> Result<Json<serde_json::Value>, ApiError> {
    let entries = crate::partner_workflow::partner_parity_entries()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(serde_json::json!({"ok":true,"entries":entries})))
}

fn browser_setting(
    db: &cortex_storage::db::Database,
    key: &str,
    value: Option<&str>,
) -> Result<(), String> {
    shared_browser_setting(db, key, value)
}

fn browser_setting_value(
    db: &cortex_storage::db::Database,
    key: &str,
) -> Result<Option<String>, ApiError> {
    shared_browser_setting_value(db, key).map_err(ApiError::internal)
}

fn browser_settings_db(state: &DashboardState) -> Result<cortex_storage::db::Database, ApiError> {
    state
        .open_db()
        .map_err(|e| ApiError::internal(e.to_string()))
}

#[derive(Debug, Deserialize)]
pub struct EnabledMutationRequest {
    enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct ProviderSecretRequest {
    api_key: String,
}

#[derive(Debug, Deserialize)]
pub struct ProviderDefinitionRequest {
    provider_id: String,
    display_name: String,
    base_url: String,
    api_key_env: String,
    model_ids: Vec<String>,
    class: cortex_core::types::ProviderClass,
    #[serde(default)]
    supports_tools: bool,
}

#[derive(Debug, Deserialize)]
pub struct DynamicToolDefinitionRequest {
    tool_id: String,
    display_name: String,
    description: String,
    category: String,
    delegate_tool_id: String,
    #[serde(default)]
    enabled_by_default: bool,
}

#[derive(Debug, Deserialize)]
pub struct McpResourceEnabledRequest {
    resource_uri: String,
    enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct BrowserMcpResourceSetting {
    resource_uri: String,
    label: String,
    enabled: bool,
}

fn default_mcp_resource_entries(registry: &CliEngineRegistry) -> Vec<BrowserMcpResourceSetting> {
    let mut resources = vec![
        BrowserMcpResourceSetting {
            resource_uri: "cortex://capabilities/local-readonly-tools".to_string(),
            label: "Local readonly tools".to_string(),
            enabled: true,
        },
        BrowserMcpResourceSetting {
            resource_uri: "cortex://tools/capabilities".to_string(),
            label: "Tool capabilities".to_string(),
            enabled: true,
        },
        BrowserMcpResourceSetting {
            resource_uri: "cortex://tools/audit/recent".to_string(),
            label: "Tool audit recent".to_string(),
            enabled: true,
        },
        BrowserMcpResourceSetting {
            resource_uri: "cortex://cli-engines/configured".to_string(),
            label: "Configured CLI engines".to_string(),
            enabled: true,
        },
        BrowserMcpResourceSetting {
            resource_uri: "cortex://cli-engines/audit/recent".to_string(),
            label: "CLI engine audit recent".to_string(),
            enabled: true,
        },
        BrowserMcpResourceSetting {
            resource_uri: "cortex://cli-engines/validation/recent".to_string(),
            label: "CLI engine validation recent".to_string(),
            enabled: true,
        },
    ];

    for engine in registry.list() {
        resources.push(BrowserMcpResourceSetting {
            resource_uri: format!("cortex://cli-engines/audit/{}", engine.engine_id),
            label: format!("Audit {}", engine.display_name),
            enabled: true,
        });
        resources.push(BrowserMcpResourceSetting {
            resource_uri: format!("cortex://cli-engines/validation/{}", engine.engine_id),
            label: format!("Validation {}", engine.display_name),
            enabled: true,
        });
    }

    resources.sort_by(|left, right| left.resource_uri.cmp(&right.resource_uri));
    resources.dedup_by(|left, right| left.resource_uri == right.resource_uri);
    resources
}

pub async fn post_provider_enabled(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
    Json(body): Json<EnabledMutationRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_registry()
        .map_err(|error| ApiError::internal(format!("failed to load providers: {error}")))?;
    if !registry
        .list_provider_cards()
        .iter()
        .any(|card| card.provider.provider_id.to_string() == provider_id)
    {
        return Err(ApiError::bad_request("unknown provider_id"));
    }

    let db = browser_settings_db(&state)?;
    browser_setting(
        &db,
        &provider_enabled_setting_key(&provider_id),
        Some(&body.enabled.to_string()),
    )
    .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);

    Ok(Json(
        json!({"ok": true, "provider_id": provider_id, "enabled": body.enabled}),
    ))
}

pub async fn post_provider_secret(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
    Json(body): Json<ProviderSecretRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let normalized = body.api_key.trim();
    if normalized.is_empty() {
        return Err(ApiError::bad_request("api_key cannot be empty"));
    }

    let registry = crate::load_registry()
        .map_err(|error| ApiError::internal(format!("failed to load providers: {error}")))?;
    let provider = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| card.provider)
        .find(|provider| provider.provider_id.to_string() == provider_id)
        .ok_or_else(|| ApiError::bad_request("unknown provider_id"))?;

    if provider.api_key_env.is_none() {
        return Err(ApiError::bad_request(
            "provider does not require an API key",
        ));
    }

    let db = browser_settings_db(&state)?;
    let data_dir = state_data_dir(&state);
    let encrypted = encrypt_secret_value(&data_dir, normalized).map_err(ApiError::internal)?;
    browser_setting(
        &db,
        &provider_secret_setting_key(&provider_id),
        Some(&encrypted),
    )
    .map_err(ApiError::internal)?;
    hydrate_provider_env_from_vault(&data_dir, &provider, &db).map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);

    Ok(Json(
        json!({"ok": true, "provider_id": provider_id, "stored": true}),
    ))
}

pub async fn delete_provider_secret(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_registry()
        .map_err(|error| ApiError::internal(format!("failed to load providers: {error}")))?;
    let provider = registry
        .list_provider_cards()
        .into_iter()
        .map(|card| card.provider)
        .find(|provider| provider.provider_id.to_string() == provider_id)
        .ok_or_else(|| ApiError::bad_request("unknown provider_id"))?;

    let db = browser_settings_db(&state)?;
    browser_setting(&db, &provider_secret_setting_key(&provider_id), None)
        .map_err(ApiError::internal)?;
    clear_hydrated_provider_env(&provider);
    invalidate_control_room_cache(&state);

    Ok(Json(
        json!({"ok": true, "provider_id": provider_id, "stored": false}),
    ))
}

pub async fn post_provider_definition(
    State(state): State<DashboardState>,
    Json(body): Json<ProviderDefinitionRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    let provider = shared_upsert_custom_provider_definition(
        &db,
        &provider_config_path(),
        ManagedProviderDefinition {
            provider_id: body.provider_id,
            display_name: body.display_name,
            base_url: body.base_url,
            api_key_env: body.api_key_env,
            model_ids: body.model_ids,
            class: body.class,
            supports_tools: body.supports_tools,
        },
    )
    .map_err(ApiError::bad_request)?;
    invalidate_control_room_cache(&state);

    Ok(Json(json!({
        "ok": true,
        "provider_id": provider.provider_id.to_string(),
        "deleted": false,
        "management_origin": provider_management_origin(&provider)
    })))
}

pub async fn post_dynamic_tool_definition(
    State(state): State<DashboardState>,
    Json(body): Json<DynamicToolDefinitionRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let builtin_tools = crate::dynamic_tools::builtin_tools();
    if builtin_tools
        .iter()
        .any(|tool| tool.tool_id == body.tool_id)
    {
        return Err(ApiError::bad_request(
            "tool_id conflicts with a built-in dynamic tool",
        ));
    }
    if !builtin_tools
        .iter()
        .any(|tool| tool.tool_id == body.delegate_tool_id)
    {
        return Err(ApiError::bad_request("unknown delegate_tool_id"));
    }

    let db = browser_settings_db(&state)?;
    let definition = shared_upsert_custom_dynamic_tool_definition(
        &db,
        ManagedDynamicToolDefinition {
            tool_id: body.tool_id,
            display_name: body.display_name,
            description: body.description,
            category: body.category,
            delegate_tool_id: body.delegate_tool_id,
            enabled_by_default: body.enabled_by_default,
        },
    )
    .map_err(ApiError::bad_request)?;
    invalidate_control_room_cache(&state);

    Ok(Json(json!({
        "ok": true,
        "tool_id": definition.tool_id,
        "deleted": false,
        "management_origin": "custom_db",
        "delegate_tool_id": definition.delegate_tool_id,
    })))
}

pub async fn delete_provider_definition(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    let removed = shared_delete_custom_provider_definition(&db, &provider_id)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::bad_request("unknown custom provider_id"))?;
    clear_hydrated_provider_env(&removed);
    invalidate_control_room_cache(&state);

    Ok(Json(json!({
        "ok": true,
        "provider_id": provider_id,
        "deleted": true
    })))
}

pub async fn delete_dynamic_tool_definition(
    State(state): State<DashboardState>,
    AxumPath(tool_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    shared_delete_custom_dynamic_tool_definition(&db, &tool_id)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::bad_request("unknown custom tool_id"))?;
    invalidate_control_room_cache(&state);

    Ok(Json(json!({
        "ok": true,
        "tool_id": tool_id,
        "deleted": true,
    })))
}

pub async fn post_cli_engine_enabled(
    State(state): State<DashboardState>,
    AxumPath(engine_id): AxumPath<String>,
    Json(body): Json<EnabledMutationRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    let config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-cli-engines.json".to_string());
    let content = std::fs::read_to_string(&config_path).map_err(|error| {
        ApiError::internal(format!("failed to read CLI engine config: {error}"))
    })?;
    let mut configs = serde_json::from_str::<Vec<cortex_core::types::CliEngineConfig>>(&content)
        .map_err(|error| {
            ApiError::internal(format!("failed to parse CLI engine config: {error}"))
        })?;

    for config in &mut configs {
        config.enabled = bool_browser_setting_value(
            &db,
            &cli_engine_enabled_setting_key(&config.engine_id),
            config.enabled,
        )
        .map_err(ApiError::internal)?;
    }

    let target = configs
        .iter_mut()
        .find(|engine| engine.engine_id == engine_id)
        .ok_or_else(|| ApiError::bad_request("unknown engine_id"))?;
    target.enabled = body.enabled;

    let mut validation_registry = CliEngineRegistry::new();
    validation_registry.load_configs(configs).map_err(|error| {
        ApiError::bad_request(format!(
            "engine override rejected by CLI safety policy: {error}"
        ))
    })?;

    browser_setting(
        &db,
        &cli_engine_enabled_setting_key(&engine_id),
        Some(&body.enabled.to_string()),
    )
    .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);

    Ok(Json(
        json!({"ok": true, "engine_id": engine_id, "enabled": body.enabled}),
    ))
}

pub async fn get_mcp_resources(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;
    let db = browser_settings_db(&state)?;
    let mut resources = default_mcp_resource_entries(&registry);

    for resource in &mut resources {
        resource.enabled = bool_browser_setting_value(
            &db,
            &mcp_resource_setting_key(&resource.resource_uri),
            resource.enabled,
        )
        .map_err(ApiError::internal)?;
    }

    Ok(Json(json!({"ok": true, "resources": resources})))
}

pub async fn post_mcp_resource_enabled(
    State(state): State<DashboardState>,
    Json(body): Json<McpResourceEnabledRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let registry = crate::load_cli_engine_registry()
        .map_err(|error| ApiError::internal(format!("failed to load CLI engines: {error}")))?;
    let resources = default_mcp_resource_entries(&registry);
    if !resources
        .iter()
        .any(|resource| resource.resource_uri == body.resource_uri)
    {
        return Err(ApiError::bad_request("unknown MCP resource"));
    }

    let db = browser_settings_db(&state)?;
    browser_setting(
        &db,
        &mcp_resource_setting_key(&body.resource_uri),
        Some(&body.enabled.to_string()),
    )
    .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);

    Ok(Json(json!({
        "ok": true,
        "resource_uri": body.resource_uri,
        "enabled": body.enabled
    })))
}

pub async fn post_models_selected(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let model = body
        .get("model_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::bad_request("missing model_id"))?;
    let db = browser_settings_db(&state)?;
    browser_setting(&db, &format!("model.{}.selected", provider_id), Some(model))
        .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);
    Ok(Json(
        serde_json::json!({"ok":true,"provider_id":provider_id,"selected_model":model}),
    ))
}

pub async fn delete_models_selected(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    browser_setting(&db, &format!("model.{}.selected", provider_id), None)
        .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);
    Ok(Json(
        serde_json::json!({"ok":true,"provider_id":provider_id,"selected_model":null}),
    ))
}

pub async fn post_models_auto(
    State(state): State<DashboardState>,
    AxumPath(provider_id): AxumPath<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let enabled = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let db = browser_settings_db(&state)?;
    browser_setting(
        &db,
        &format!("model.{}.auto", provider_id),
        Some(&enabled.to_string()),
    )
    .map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);
    Ok(Json(
        serde_json::json!({"ok":true,"provider_id":provider_id,"auto_model_enabled":enabled}),
    ))
}

pub async fn post_dynamic_tools_enabled(
    State(state): State<DashboardState>,
    AxumPath(tool_id): AxumPath<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = browser_settings_db(&state)?;
    let enabled = body
        .get("enabled")
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    let tool = crate::dynamic_tools::list_tools_with_db(&db)
        .into_iter()
        .find(|candidate| candidate.tool_id == tool_id)
        .ok_or_else(|| ApiError::bad_request("unknown dynamic tool"))?;

    if enabled && tool.safety_level != "readonly" {
        return Err(ApiError::bad_request(
            "only readonly tools can be enabled from the dashboard",
        ));
    }

    let key = crate::dynamic_tools::tool_enabled_setting_key(&tool_id);
    let override_value = if enabled == tool.enabled_by_default {
        None
    } else {
        Some(enabled.to_string())
    };
    browser_setting(&db, &key, override_value.as_deref()).map_err(ApiError::internal)?;
    invalidate_control_room_cache(&state);

    Ok(Json(
        serde_json::json!({"ok":true,"tool_id":tool_id,"enabled":enabled}),
    ))
}

pub async fn post_models_refresh() -> Result<Json<serde_json::Value>, ApiError> {
    Ok(Json(
        serde_json::json!({"ok":true,"refreshed":true,"message":"Model registry refresh requested"}),
    ))
}

#[derive(Deserialize)]
pub struct SnapshotRecentQuery {
    limit: Option<i64>,
}

#[derive(Deserialize)]
pub struct SnapshotReadQuery {
    id: Option<String>,
}

fn compact_snapshot_uri(invocation_id: &str) -> String {
    format!("cortex://compact/tool-result/{invocation_id}")
}

pub async fn get_snapshot_status(
    State(state): State<DashboardState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let db = state
        .open_db()
        .map_err(|error| ApiError::internal(format!("failed to open database: {error}")))?;

    let summary = db
        .dynamic_tool_snapshot_storage_summary()
        .map_err(|error| ApiError::internal(format!("failed to get snapshot summary: {error}")))?;

    Ok(Json(serde_json::json!({
        "total_snapshots": summary.total_snapshots,
        "retained_limit": summary.retained_limit,
        "total_source_bytes": summary.total_source_bytes,
        "total_response_bytes": summary.total_response_bytes,
        "total_compact_json_bytes": summary.total_compact_json_bytes,
        "oldest_created_at": summary.oldest_created_at,
        "newest_created_at": summary.newest_created_at,
        "generated_at": Utc::now().to_rfc3339(),
    })))
}

pub async fn get_snapshot_recent(
    State(state): State<DashboardState>,
    Query(params): Query<SnapshotRecentQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let limit = params.limit.unwrap_or(10).clamp(1, 50) as usize;

    let db = state
        .open_db()
        .map_err(|error| ApiError::internal(format!("failed to open database: {error}")))?;

    let rows = db
        .list_dynamic_tool_snapshots(limit)
        .map_err(|error| ApiError::internal(format!("failed to list snapshots: {error}")))?;

    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|row| {
            let snapshot_uri = row
                .snapshot_resource_uri
                .clone()
                .unwrap_or_else(|| compact_snapshot_uri(&row.invocation_id));
            serde_json::json!({
                "id": row.invocation_id,
                "tool_id": row.tool_id,
                "created_at": row.created_at,
                "resource_mode": row.resource_mode,
                "source_bytes": row.source_byte_count.unwrap_or(0),
                "response_bytes": row.response_byte_count.unwrap_or(0),
                "compact_json_bytes": row
                    .compact_result_json
                    .as_ref()
                    .map(|j| j.len() as i64)
                    .unwrap_or(0),
                "snapshot_uri": snapshot_uri,
                "live_uri": row.live_resource_uri,
                "read_mode": "snapshot",
                "read_stability_note": "Read from persisted compact snapshot envelope; does not recompute live project state.",
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "ok": true,
        "snapshots": items,
        "count": items.len(),
    })))
}

pub async fn get_snapshot_read(
    State(state): State<DashboardState>,
    Query(params): Query<SnapshotReadQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let id = params
        .id
        .ok_or_else(|| ApiError::bad_request("missing id query parameter"))?;

    let db = state
        .open_db()
        .map_err(|error| ApiError::internal(format!("failed to open database: {error}")))?;

    let row = db
        .get_dynamic_tool_snapshot(&id)
        .map_err(|error| ApiError::internal(format!("failed to get snapshot: {error}")))?
        .ok_or_else(|| ApiError::not_found("snapshot not found"))?;

    let compact_json = row
        .compact_result_json
        .as_ref()
        .and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok())
        .unwrap_or(serde_json::json!({}));
    let snapshot_uri = row
        .snapshot_resource_uri
        .clone()
        .unwrap_or_else(|| compact_snapshot_uri(&row.invocation_id));

    Ok(Json(serde_json::json!({
        "id": row.invocation_id,
        "tool_id": row.tool_id,
        "created_at": row.created_at,
        "read_mode": "snapshot",
        "read_stability_note": "Read from persisted compact snapshot envelope; does not recompute live project state.",
        "resource_mode": row.resource_mode,
        "source_bytes": row.source_byte_count.unwrap_or(0),
        "response_bytes": row.response_byte_count.unwrap_or(0),
        "compact_json_bytes": row
            .compact_result_json
            .as_ref()
            .map(|j| j.len() as i64)
            .unwrap_or(0),
        "snapshot_uri": snapshot_uri,
        "live_uri": row.live_resource_uri,
        "compact_result": compact_json,
    })))
}

fn cap_text_safe(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}
