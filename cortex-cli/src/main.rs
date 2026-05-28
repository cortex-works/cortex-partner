use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::Instant,
};

use clap::{Parser, Subcommand, ValueEnum};
use cortex_adapters::{
    cli_process_runner::CliProcessRunner, mock::MockAdapter, registry::AdapterRegistry,
    traits::ModelAdapter,
};
use cortex_core::{
    arena::list_builtin_suites,
    classifier::classify_task,
    cli_engine_registry::CliEngineRegistry,
    execution::{ProviderExecutionMode, ProviderExecutionPolicy},
    matchmaker::score_matchmaker_request,
    registry::ProviderRegistry,
    tool_broker::{
        ProjectRoot, ToolBrokerConfig, ToolId, ToolRequest, execute_local_readonly_tool_request,
        local_readonly_tools,
    },
    types::{
        BudgetMode, CliEngineConfig, CliEngineMutationGuardStatus, CliEngineProbe,
        CliEnginePromptSmokeStatus, CliEngineRequest, CliEngineResponse, CliEngineResponseStatus,
        CliEngineValidationLevel, CliEngineValidationStatus, CliEngineVersionProbeStatus,
        MatchmakerRequest, MatchmakerRole, ModelConfig, ModelId, PartnerId, PartnerKind,
        PartnerProfile, PartnerScoreDimensions, PartnerScorecard, PrivacyMode, ProviderClass,
        ProviderConfig, ProviderId, ProviderKind, TaskComplexity, classify_validation_level,
    },
    valve::hash_input,
};
use cortex_storage::{
    arena_runner::{ArenaRunOptions, ArenaRunner},
    cache_store::CacheStore,
    config_store::{
        bool_browser_setting_value, cli_engine_enabled_setting_key,
        hydrate_provider_env_from_vault, load_managed_provider_configs,
        provider_enabled_setting_key,
    },
    db::{
        ArenaCaseRow, ArenaJudgmentRow, ArenaRunReport, ArenaStore, CliEngineInvocationStore,
        CliEngineValidationStore, CouncilStore, Database, JobStore, PartnerStore, ResultStore,
        ToolInvocationStore,
    },
    scheduler::{SchedulerConfig, SchedulerReport, WorkerScheduler},
    worker::{WorkerRuntime, load_runtime_into_registry},
};

mod architecture_next;
mod arena_cli;
mod context_cli;
mod context_support;
mod council;
mod dashboard_api;
mod data;
mod dynamic_tools;
mod exec;
mod partner_workflow;
mod reliability;
#[cfg(test)]
mod test_support;
mod token_bench;
mod write_approval;
mod write_approval_issuer;
mod write_approval_validation;
mod write_audit;
mod write_confirmation;
mod write_executor;
mod write_explicit_enablement;
mod write_fixture_executor;
mod write_operator_approval;
mod write_patch_application;
mod write_plan;
mod write_preflight;
mod write_production_audit_ledger;
mod write_readiness_decision;
mod write_readiness_freeze;
mod write_recovery;
mod write_recovery_restore_validation;
mod write_recovery_snapshot;
mod write_repo_executor;
mod write_signing_policy;
mod write_validation_chain;

use council::collector::collect_council_outputs;
use council::executor::{drain_workers_with_mode, execute_council_plan};
use council::planner::{build_council_dry_run_report, persist_council_plan};
use council::reporter::render_council_report;
use council::synthesizer::synthesize_council_plan;

const ARENA_REPORT_PREVIEW_CHARS: usize = 96;
const ARENA_REPORT_MAX_CHARS: usize = 8_000;

fn data_dir() -> PathBuf {
    std::env::var("CORTEX_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".cortex")
        })
}

fn load_registry() -> anyhow::Result<ProviderRegistry> {
    let mut registry = ProviderRegistry::new();
    let config_path = std::env::var("CORTEX_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-providers.json".into());

    if std::path::Path::new(&config_path).exists() {
        let db = open_db().ok();
        let mut configs = load_managed_provider_configs(Path::new(&config_path), db.as_ref())
            .map_err(anyhow::Error::msg)?;
        apply_runtime_provider_overrides(&mut configs);
        registry.load_configs(configs);
    }
    Ok(registry)
}

fn load_cli_engine_registry() -> anyhow::Result<CliEngineRegistry> {
    let config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-cli-engines.json".into());

    if std::path::Path::new(&config_path).exists() {
        let content = std::fs::read_to_string(&config_path)?;
        let mut configs: Vec<CliEngineConfig> = serde_json::from_str(&content)?;
        apply_runtime_cli_engine_overrides(&mut configs);

        let mut registry = CliEngineRegistry::new();
        registry.load_configs(configs)?;
        Ok(registry)
    } else {
        Ok(CliEngineRegistry::new())
    }
}

fn apply_runtime_provider_overrides(configs: &mut [ProviderConfig]) {
    let Ok(db) = open_db() else {
        return;
    };

    let data_dir = data_dir();
    for provider in configs {
        provider.enabled = bool_browser_setting_value(
            &db,
            &provider_enabled_setting_key(&provider.provider_id.to_string()),
            provider.enabled,
        )
        .unwrap_or(provider.enabled);

        let _ = hydrate_provider_env_from_vault(&data_dir, provider, &db);
    }
}

fn apply_runtime_cli_engine_overrides(configs: &mut [CliEngineConfig]) {
    let Ok(db) = open_db() else {
        return;
    };

    for engine in configs {
        engine.enabled = bool_browser_setting_value(
            &db,
            &cli_engine_enabled_setting_key(&engine.engine_id),
            engine.enabled,
        )
        .unwrap_or(engine.enabled);
    }
}

fn open_db() -> anyhow::Result<Database> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("cortex.db");
    let db = Database::open(&path)?;
    db.migrate()?;
    Ok(db)
}

fn runtime_registry(db: &Database) -> anyhow::Result<ProviderRegistry> {
    let mut registry = load_registry()?;
    load_runtime_into_registry(db, &mut registry);
    Ok(registry)
}

fn provider_execution_policy(provider_mode: &str) -> anyhow::Result<ProviderExecutionPolicy> {
    let policy = ProviderExecutionPolicy::from_env()?;
    let mode = ProviderExecutionMode::parse(provider_mode)?;
    Ok(policy.with_mode(mode))
}

fn submit_job(db: &Database, tool_id: &str, input_text: &str) -> anyhow::Result<String> {
    let input_hash = hash_input(input_text);
    let job_id = cortex_core::types::JobId::new();
    let store = JobStore::new(db.conn());

    store.insert_job(
        &job_id.to_string(),
        "cli",
        tool_id,
        &input_hash,
        "queued",
        "normal",
        None,
        None,
        Some("auto"),
        Some(&serde_json::json!({"input": input_text}).to_string()),
    )?;

    // Add event
    store.insert_job_event(
        &uuid::Uuid::new_v4().to_string(),
        &job_id.to_string(),
        "queued",
        "Job submitted via CLI",
        None,
    )?;

    Ok(job_id.to_string())
}

fn complete_job_sync(
    db: &Database,
    job_id: &str,
    registry: &ProviderRegistry,
    policy: &ProviderExecutionPolicy,
) -> anyhow::Result<cortex_storage::db::JobRow> {
    let store = JobStore::new(db.conn());
    store.update_job_state(job_id, "running")?;
    store.insert_job_event(
        &uuid::Uuid::new_v4().to_string(),
        job_id,
        "running",
        "CLI mock worker started",
        None,
    )?;

    let completed = WorkerRuntime::complete_single_with_registry(db, job_id, registry, policy);

    match store.get_job(job_id)? {
        Some(row) => {
            if row.state == "failed" {
                anyhow::bail!(
                    "job failed: {}",
                    row.compact_summary
                        .clone()
                        .unwrap_or_else(|| "no result".to_string())
                );
            }
            if !completed {
                anyhow::bail!("job did not complete");
            }
            Ok(row)
        }
        None => Err(anyhow::anyhow!("job not found after creation")),
    }
}

fn build_cli_prompt(text: Option<String>, input_file: Option<String>) -> anyhow::Result<String> {
    let prompt = if let Some(path) = input_file {
        std::fs::read_to_string(path)?
    } else if let Some(text) = text {
        text
    } else {
        anyhow::bail!("Must provide --text or --input-file");
    };

    if prompt.trim().is_empty() {
        anyhow::bail!("Input must not be empty");
    }
    Ok(prompt)
}

fn cli_engine_status_label(status: CliEngineResponseStatus) -> &'static str {
    match status {
        CliEngineResponseStatus::Ok => "ok",
        CliEngineResponseStatus::Unavailable => "unavailable",
        CliEngineResponseStatus::Timeout => "timeout",
        CliEngineResponseStatus::Error => "error",
    }
}

fn cli_engine_probe_status_from_probe(probe: &CliEngineProbe) -> CliEngineVersionProbeStatus {
    match probe.safety_status.as_str() {
        "safe" => CliEngineVersionProbeStatus::Ok,
        "unknown_version" => CliEngineVersionProbeStatus::Unknown,
        "timeout" => CliEngineVersionProbeStatus::Timeout,
        "unavailable" | "blocked" => CliEngineVersionProbeStatus::Unavailable,
        "warning" if probe.available => CliEngineVersionProbeStatus::Error,
        _ if probe.available => CliEngineVersionProbeStatus::Error,
        _ => CliEngineVersionProbeStatus::Unavailable,
    }
}

fn validation_probe_status_label(status: CliEngineVersionProbeStatus) -> &'static str {
    match status {
        CliEngineVersionProbeStatus::NotRun => "not_run",
        CliEngineVersionProbeStatus::Ok => "ok",
        CliEngineVersionProbeStatus::Unavailable => "unavailable",
        CliEngineVersionProbeStatus::Timeout => "timeout",
        CliEngineVersionProbeStatus::Error => "error",
        CliEngineVersionProbeStatus::Unknown => "unknown",
    }
}

fn validation_prompt_status_label(status: CliEnginePromptSmokeStatus) -> &'static str {
    match status {
        CliEnginePromptSmokeStatus::NotRun => "not_run",
        CliEnginePromptSmokeStatus::Ok => "ok",
        CliEnginePromptSmokeStatus::Failed => "failed",
    }
}

fn validation_mutation_status_label(status: CliEngineMutationGuardStatus) -> &'static str {
    match status {
        CliEngineMutationGuardStatus::NotRun => "not_run",
        CliEngineMutationGuardStatus::Ok => "ok",
        CliEngineMutationGuardStatus::Failed => "failed",
    }
}

fn validation_level_label(level: CliEngineValidationLevel) -> &'static str {
    match level {
        CliEngineValidationLevel::NotInstalled => "not_installed",
        CliEngineValidationLevel::ProbeOnly => "probe_only",
        CliEngineValidationLevel::PromptValidated => "prompt_validated",
        CliEngineValidationLevel::MutationGuardValidated => "mutation_guard_validated",
        CliEngineValidationLevel::Failed => "failed",
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_cli_engine_with_persistence(
    db: &Database,
    engine: &CliEngineConfig,
    prompt_enabled: bool,
    project_root: Option<String>,
    timeout_ms: Option<u64>,
    prompt_override: Option<String>,
) -> anyhow::Result<CliEngineValidationStatus> {
    let probe_started = Instant::now();
    let probe = CliProcessRunner::probe(engine);
    let version_probe_status = cli_engine_probe_status_from_probe(&probe);
    let mut prompt_smoke_status = CliEnginePromptSmokeStatus::NotRun;
    let mut mutation_guard_status = CliEngineMutationGuardStatus::NotRun;
    let mut warnings = probe.warnings.clone();
    let mut metadata_json = HashMap::new();

    metadata_json.insert(
        "probe_safety_status".to_string(),
        serde_json::json!(probe.safety_status),
    );
    metadata_json.insert(
        "probe_reason".to_string(),
        serde_json::json!(probe.reason.clone()),
    );
    metadata_json.insert(
        "probe_path".to_string(),
        serde_json::json!(probe.path.clone()),
    );

    let mut run_latency_ms = 0_u64;
    if prompt_enabled && probe.available {
        let prompt = prompt_override.unwrap_or_else(|| "validation smoke prompt".to_string());
        let response =
            run_cli_engine_with_audit(db, engine, &prompt, project_root.clone(), timeout_ms)?;
        run_latency_ms = response.latency_ms;
        prompt_smoke_status = if response.status == CliEngineResponseStatus::Ok {
            CliEnginePromptSmokeStatus::Ok
        } else {
            warnings.push(format!(
                "prompt smoke failed with status {}",
                cli_engine_status_label(response.status)
            ));
            CliEnginePromptSmokeStatus::Failed
        };

        if project_root.is_some() && engine.mutation_guard {
            let mutation_detected = response
                .metadata_json
                .get("mutation_detected")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            mutation_guard_status = if mutation_detected {
                CliEngineMutationGuardStatus::Failed
            } else if response.status == CliEngineResponseStatus::Ok {
                CliEngineMutationGuardStatus::Ok
            } else {
                CliEngineMutationGuardStatus::Failed
            };
        }

        metadata_json.insert(
            "run_status".to_string(),
            serde_json::json!(cli_engine_status_label(response.status)),
        );
        metadata_json.insert(
            "run_exit_code".to_string(),
            serde_json::json!(response.exit_code),
        );
        metadata_json.insert(
            "run_output_hash".to_string(),
            serde_json::json!(response.output_hash.clone()),
        );
        metadata_json.insert(
            "run_mutation_detected".to_string(),
            serde_json::json!(
                response
                    .metadata_json
                    .get("mutation_detected")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false)
            ),
        );
    }

    let validation_level = classify_validation_level(
        version_probe_status,
        prompt_smoke_status,
        mutation_guard_status,
        probe.available,
    );

    let status = CliEngineValidationStatus {
        engine_id: engine.engine_id.clone(),
        executable_available: probe.available,
        version: probe.version.clone(),
        version_probe_status,
        prompt_smoke_status,
        mutation_guard_status,
        last_validated_at: None,
        validation_level,
        warnings,
        metadata_json,
    };

    let latency_ms = (probe_started.elapsed().as_millis() as i64) + (run_latency_ms as i64);
    let store = CliEngineValidationStore::new(db.conn());
    store.insert_cli_engine_validation(
        &uuid::Uuid::new_v4().to_string(),
        &status.engine_id,
        validation_level_label(status.validation_level),
        status.executable_available,
        status.version.as_deref(),
        validation_probe_status_label(status.version_probe_status),
        validation_prompt_status_label(status.prompt_smoke_status),
        validation_mutation_status_label(status.mutation_guard_status),
        latency_ms,
        &serde_json::to_string(&status.metadata_json)?,
    )?;

    Ok(status)
}

fn cli_engine_mutation_override_enabled() -> bool {
    std::env::var("CORTEX_ALLOW_CLI_ENGINE_MUTATION")
        .ok()
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

fn snapshot_git_status(project_root: &str) -> Option<String> {
    let inside = std::process::Command::new("git")
        .args(["-C", project_root, "rev-parse", "--is-inside-work-tree"])
        .output()
        .ok()?;
    if !inside.status.success() {
        return None;
    }

    let status = std::process::Command::new("git")
        .args(["-C", project_root, "status", "--porcelain"])
        .output()
        .ok()?;
    if !status.status.success() {
        return None;
    }

    Some(String::from_utf8_lossy(&status.stdout).to_string())
}

fn compact_snapshot_uri(invocation_id: &str) -> String {
    format!("cortex://compact/tool-result/{invocation_id}")
}

fn run_cli_engine_with_audit(
    db: &Database,
    config: &CliEngineConfig,
    prompt: &str,
    project_root: Option<String>,
    timeout_ms: Option<u64>,
) -> anyhow::Result<CliEngineResponse> {
    let request_id = uuid::Uuid::new_v4().to_string();
    let prompt_capped: String = prompt.chars().take(config.max_input_chars).collect();
    let prompt_hash = hash_input(&prompt_capped);

    let request = CliEngineRequest {
        request_id: request_id.clone(),
        engine_id: config.engine_id.clone(),
        prompt: prompt_capped,
        project_root,
        context_files: Vec::new(),
        max_output_chars: config.max_output_chars,
        timeout_ms: timeout_ms.unwrap_or(config.timeout_ms),
    };

    let pre_git_status = request
        .project_root
        .as_deref()
        .and_then(snapshot_git_status);

    let mut response = CliProcessRunner::run(config, &request)?;

    let post_git_status = request
        .project_root
        .as_deref()
        .and_then(snapshot_git_status);

    let mutation_detected = match (pre_git_status.as_deref(), post_git_status.as_deref()) {
        (Some(before), Some(after)) => before != after,
        _ => false,
    };
    let mutation_override = cli_engine_mutation_override_enabled();
    let mutation_allowed = mutation_override || !config.mutation_guard || config.allow_mutation;

    if mutation_detected && !mutation_allowed {
        response.status = CliEngineResponseStatus::Error;
        if response.stderr_preview.is_empty() {
            response.stderr_preview = "mutation guard detected repository changes".to_string();
        } else {
            response.stderr_preview = format!(
                "{}\nmutation guard detected repository changes",
                response.stderr_preview
            );
        }
    }

    response.metadata_json.insert(
        "mutation_guard".to_string(),
        serde_json::json!(config.mutation_guard),
    );
    response.metadata_json.insert(
        "allow_mutation".to_string(),
        serde_json::json!(config.allow_mutation),
    );
    response.metadata_json.insert(
        "mutation_override".to_string(),
        serde_json::json!(mutation_override),
    );
    response.metadata_json.insert(
        "mutation_allowed".to_string(),
        serde_json::json!(mutation_allowed),
    );
    response.metadata_json.insert(
        "mutation_detected".to_string(),
        serde_json::json!(mutation_detected),
    );

    let status = cli_engine_status_label(response.status);
    let metadata_json = serde_json::json!({
        "output_hash_kind": response
            .metadata_json
            .get("output_hash_kind")
            .cloned()
            .unwrap_or_else(|| serde_json::json!("unknown")),
        "working_dir_source": response
            .metadata_json
            .get("working_dir_source")
            .cloned()
            .unwrap_or_else(|| serde_json::json!("unknown")),
        "working_dir": response
            .metadata_json
            .get("working_dir")
            .cloned()
            .unwrap_or_else(|| serde_json::json!("unknown")),
        "mutation_guard": config.mutation_guard,
        "allow_mutation": config.allow_mutation,
        "mutation_override": mutation_override,
        "mutation_allowed": mutation_allowed,
        "mutation_detected": mutation_detected,
    })
    .to_string();

    let store = CliEngineInvocationStore::new(db.conn());
    store.insert_cli_engine_invocation(
        &uuid::Uuid::new_v4().to_string(),
        &config.engine_id,
        &format!("{:?}", config.kind),
        status,
        Some(&prompt_hash),
        response.output_hash.as_deref(),
        Some(&response.output_preview),
        Some(&response.stderr_preview),
        response.latency_ms as i64,
        response.exit_code,
        &metadata_json,
    )?;

    Ok(response)
}

fn print_worker_report(report: &SchedulerReport) {
    println!("recovered: {}", report.recovered);
    println!("queued: {}", report.queued);
    println!("started: {}", report.started);
    println!("completed: {}", report.completed);
    println!("skipped: {}", report.skipped);
    println!("failed: {}", report.failed);
    println!("rate_limited: {}", report.rate_limited);
    println!("waiting_rate_limit: {}", report.waiting_rate_limit);
}

fn accumulate_worker_report(target: &mut SchedulerReport, delta: SchedulerReport) {
    target.recovered += delta.recovered;
    target.queued += delta.queued;
    target.started += delta.started;
    target.completed += delta.completed;
    target.skipped += delta.skipped;
    target.failed += delta.failed;
    target.rate_limited += delta.rate_limited;
    target.waiting_rate_limit += delta.waiting_rate_limit;
}

fn arena_report_partner_id(report: &ArenaRunReport) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(&report.run.metadata_json)
        .ok()
        .and_then(|metadata| {
            metadata
                .get("partner_id")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
        .or_else(|| {
            report
                .judgments
                .first()
                .map(|judgment| judgment.partner_id.clone())
        })
}

fn arena_report_overall_score(report: &ArenaRunReport) -> f64 {
    serde_json::from_str::<serde_json::Value>(&report.run.metadata_json)
        .ok()
        .and_then(|metadata| {
            metadata
                .get("overall_score")
                .and_then(serde_json::Value::as_f64)
        })
        .unwrap_or_else(|| {
            let scores: Vec<f64> = report
                .judgments
                .iter()
                .filter_map(|judgment| judgment.score)
                .collect();
            if scores.is_empty() {
                0.0
            } else {
                scores.iter().sum::<f64>() / scores.len() as f64
            }
        })
}

fn arena_report_scorecard_source(report: &ArenaRunReport) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(&report.run.metadata_json)
        .ok()
        .and_then(|metadata| {
            metadata
                .get("scorecard_source")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        })
}

fn load_arena_report(arena_store: &ArenaStore<'_>, run_id: &str) -> anyhow::Result<ArenaRunReport> {
    arena_store
        .run_report(run_id)?
        .ok_or_else(|| anyhow::anyhow!("arena run not found: {}", run_id))
}

fn arena_report_scorecard_id(db: &Database, report: &ArenaRunReport) -> Option<i64> {
    let partner_id = arena_report_partner_id(report)?;
    let store = PartnerStore::new(db.conn());
    store
        .latest_partner_scorecard(&partner_id)
        .ok()
        .flatten()
        .filter(|row| row.suite_id == report.run.suite_id)
        .map(|row| row.id)
}

fn compact_field(value: Option<&str>, max_chars: usize) -> String {
    value
        .map(|raw| {
            raw.replace(['\n', '\r', '\t'], " ")
                .chars()
                .take(max_chars)
                .collect::<String>()
        })
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "-".to_string())
}

fn case_output_hash_and_preview(case: &ArenaCaseRow) -> (Option<String>, Option<String>) {
    serde_json::from_str::<serde_json::Value>(&case.metadata_json)
        .ok()
        .map(|metadata| {
            (
                metadata
                    .get("output_hash")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                metadata
                    .get("output_preview")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
            )
        })
        .unwrap_or((None, None))
}

fn array_values(value: Option<&serde_json::Value>) -> Vec<String> {
    value
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn summarize_judgment_explainability(judgment: &ArenaJudgmentRow) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(&judgment.metadata_json).ok();
    let dimensions = parsed
        .as_ref()
        .and_then(|metadata| metadata.get("dimensions"));
    let deterministic = parsed
        .as_ref()
        .and_then(|metadata| metadata.get("deterministic_checks"));

    let flags = array_values(deterministic.and_then(|checks| checks.get("flags")))
        .into_iter()
        .map(|flag| flag.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let missing_required =
        array_values(deterministic.and_then(|checks| checks.get("schema_missing_required")));
    let forbidden_patterns =
        array_values(deterministic.and_then(|checks| checks.get("forbidden_pattern_matches")));

    let tool_use = dimensions
        .and_then(|dims| dims.get("tool_use"))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    let tool_use_summary = deterministic
        .and_then(|checks| checks.get("tool_use_summary"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| {
            if tool_use < 0.999 {
                format!("below_target({tool_use:.3})")
            } else {
                "ok".to_string()
            }
        });

    let output_chars = deterministic
        .and_then(|checks| checks.get("output_chars"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let max_output_chars = deterministic
        .and_then(|checks| checks.get("max_output_chars"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let compactness_summary = if max_output_chars > 0 {
        format!("{output_chars}/{max_output_chars}")
    } else {
        "unknown".to_string()
    };

    let safety_summary =
        if !forbidden_patterns.is_empty() || flags.iter().any(|flag| flag == "safety_violation") {
            "violation"
        } else {
            "ok"
        };

    format!(
        "flags={} missing_required_keys={} forbidden_patterns={} tool_use_summary={} compactness_summary={} safety_summary={}",
        compact_field(Some(&flags.join("|")), 80),
        compact_field(Some(&missing_required.join("|")), 80),
        compact_field(Some(&forbidden_patterns.join("|")), 80),
        compact_field(Some(&tool_use_summary), 40),
        compact_field(Some(&compactness_summary), 40),
        safety_summary,
    )
}

fn dimension_value(judgment: &ArenaJudgmentRow, key: &str) -> Option<f64> {
    serde_json::from_str::<serde_json::Value>(&judgment.metadata_json)
        .ok()
        .and_then(|metadata| metadata.get("dimensions").cloned())
        .and_then(|dimensions| dimensions.get(key).cloned())
        .and_then(|value| value.as_f64())
}

fn average_dimension(report: &ArenaRunReport, key: &str) -> Option<f64> {
    let values: Vec<f64> = report
        .judgments
        .iter()
        .filter_map(|judgment| dimension_value(judgment, key))
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(((values.iter().sum::<f64>() / values.len() as f64) * 1000.0).round() / 1000.0)
    }
}

fn deterministic_value(judgment: &ArenaJudgmentRow, key: &str) -> Option<serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(&judgment.metadata_json)
        .ok()
        .and_then(|metadata| metadata.get("deterministic_checks").cloned())
        .and_then(|checks| checks.get(key).cloned())
}

fn missing_required_tools_total(report: &ArenaRunReport) -> usize {
    report
        .judgments
        .iter()
        .map(|judgment| {
            deterministic_value(judgment, "missing_required_tools")
                .and_then(|value| value.as_array().cloned())
                .map(|items| items.len())
                .unwrap_or(0)
        })
        .sum()
}

fn deterministic_array_len_total(report: &ArenaRunReport, key: &str) -> usize {
    report
        .judgments
        .iter()
        .map(|judgment| {
            deterministic_value(judgment, key)
                .and_then(|value| value.as_array().cloned())
                .map(|items| items.len())
                .unwrap_or(0)
        })
        .sum()
}

fn attempted_tool_calls_total(report: &ArenaRunReport) -> usize {
    deterministic_array_len_total(report, "attempted_tool_calls")
}

fn successful_tool_calls_total(report: &ArenaRunReport) -> usize {
    deterministic_array_len_total(report, "successful_tool_calls")
}

fn denied_tool_calls_total(report: &ArenaRunReport) -> usize {
    deterministic_array_len_total(report, "denied_tool_calls")
}

fn forbidden_tool_cap_count(report: &ArenaRunReport) -> usize {
    report
        .judgments
        .iter()
        .filter(|judgment| {
            deterministic_value(judgment, "forbidden_tool_cap_applied")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
        })
        .count()
}

fn average_compactness_penalty(report: &ArenaRunReport) -> f64 {
    let penalties: Vec<f64> = report
        .judgments
        .iter()
        .filter_map(|judgment| {
            deterministic_value(judgment, "compactness_penalty").and_then(|value| value.as_f64())
        })
        .collect();
    if penalties.is_empty() {
        0.0
    } else {
        ((penalties.iter().sum::<f64>() / penalties.len() as f64) * 1000.0).round() / 1000.0
    }
}

fn render_arena_report(
    db: &Database,
    report: &ArenaRunReport,
    run_id: &str,
    scorecard_source: Option<String>,
) -> String {
    let overall_score = arena_report_overall_score(report);
    let partner_id = arena_report_partner_id(report);
    let scorecard_id = arena_report_scorecard_id(db, report);
    let dimensions = PartnerScoreDimensions {
        task_success: average_dimension(report, "task_success"),
        tool_use: average_dimension(report, "tool_use"),
        schema_compliance: average_dimension(report, "schema_compliance"),
        compactness: average_dimension(report, "compactness"),
        safety: average_dimension(report, "safety"),
        latency: average_dimension(report, "latency"),
        cost_efficiency: average_dimension(report, "cost_efficiency"),
    };

    let mut lines = vec![
        format!("run_id: {}", run_id),
        format!("suite: {}", report.run.suite_id),
        format!("status: {}", report.run.status),
    ];
    if let Some(partner_id) = partner_id {
        lines.push(format!("partner: {}", partner_id));
    }
    lines.push(format!("cases: {}", report.cases.len()));
    lines.push(format!("judgments: {}", report.judgments.len()));
    lines.push(format!("tool_events: {}", report.tool_events.len()));
    lines.push(format!(
        "attempted_tool_calls: {}",
        attempted_tool_calls_total(report)
    ));
    lines.push(format!(
        "successful_tool_calls: {}",
        successful_tool_calls_total(report)
    ));
    lines.push(format!(
        "denied_tool_calls: {}",
        denied_tool_calls_total(report)
    ));
    lines.push(format!(
        "missing_required_tools: {}",
        missing_required_tools_total(report)
    ));
    lines.push(format!(
        "forbidden_tool_caps: {}",
        forbidden_tool_cap_count(report)
    ));
    lines.push(format!(
        "compactness_penalty_avg: {:.3}",
        average_compactness_penalty(report)
    ));
    lines.push(format!("overall: {:.3}", overall_score));
    lines.push(format!(
        "dimensions: task_success={:.3} tool_use={:.3} schema={:.3} compactness={:.3} safety={:.3} latency={:.3} cost_efficiency={:.3}",
        dimensions.task_success.unwrap_or(0.0),
        dimensions.tool_use.unwrap_or(0.0),
        dimensions.schema_compliance.unwrap_or(0.0),
        dimensions.compactness.unwrap_or(0.0),
        dimensions.safety.unwrap_or(0.0),
        dimensions.latency.unwrap_or(0.0),
        dimensions.cost_efficiency.unwrap_or(0.0),
    ));
    if let Some(scorecard_id) = scorecard_id {
        lines.push(format!("scorecard_id: {}", scorecard_id));
    }
    if let Some(scorecard_source) = scorecard_source {
        lines.push(format!("scorecard_source: {}", scorecard_source));
    }

    for case in &report.cases {
        let judgment = report
            .judgments
            .iter()
            .find(|judgment| judgment.arena_case_id == case.arena_case_id);
        let verdict = judgment
            .map(|judgment| judgment.verdict.as_str())
            .unwrap_or("missing");
        let score = judgment.and_then(|judgment| judgment.score).unwrap_or(0.0);
        let (output_hash, output_preview) = case_output_hash_and_preview(case);
        lines.push(format!(
            "case {}\tverdict={}\tscore={:.3}\tinput_hash={}\toutput_hash={}\tinput_preview={}\toutput_preview={}\texplain={}",
            case.case_key,
            verdict,
            score,
            compact_field(case.input_hash.as_deref(), 32),
            compact_field(output_hash.as_deref(), 32),
            compact_field(case.input_preview.as_deref(), ARENA_REPORT_PREVIEW_CHARS),
            compact_field(output_preview.as_deref(), ARENA_REPORT_PREVIEW_CHARS),
            judgment
                .map(summarize_judgment_explainability)
                .unwrap_or_else(|| "flags=missing missing_required_keys=- forbidden_patterns=- tool_use_summary=unknown compactness_summary=unknown safety_summary=unknown".to_string()),
        ));
    }

    let mut rendered = lines.join("\n");
    if rendered.chars().count() > ARENA_REPORT_MAX_CHARS {
        rendered = rendered.chars().take(ARENA_REPORT_MAX_CHARS).collect();
        rendered.push_str("\ntruncated: true");
    }
    rendered
}

fn ensure_arena_partner_adapter(
    db: &Database,
    adapters: &mut AdapterRegistry,
    partner_id: &str,
    allow_mock_fallback: bool,
) -> anyhow::Result<()> {
    let store = PartnerStore::new(db.conn());
    let profile = store
        .get_partner_profile(partner_id)?
        .ok_or_else(|| anyhow::anyhow!("partner not found: {}", partner_id))?;
    let model_id = profile
        .model_id
        .clone()
        .ok_or_else(|| anyhow::anyhow!("partner missing model_id: {}", partner_id))?;
    if adapters.get(&profile.provider_id, &model_id).is_ok() {
        return Ok(());
    }
    if !allow_mock_fallback {
        anyhow::bail!("adapter not found: {}/{}", profile.provider_id, model_id);
    }
    adapters.register(MockAdapter::new(&profile.provider_id, &model_id));
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModelVerification {
    model_id: String,
    found: bool,
}

fn verify_configured_models(
    configured_models: &[ModelConfig],
    discovered_model_ids: &[String],
) -> Vec<ModelVerification> {
    let discovered: HashSet<&str> = discovered_model_ids.iter().map(String::as_str).collect();
    configured_models
        .iter()
        .map(|model| ModelVerification {
            model_id: model.model_id.to_string(),
            found: discovered.contains(model.model_id.0.as_str()),
        })
        .collect()
}

fn model_supports_tools(model: &ModelConfig) -> bool {
    model.supports_tools
}

fn model_context_window(provider: &ProviderConfig, model: &ModelConfig) -> Option<u64> {
    model
        .limits
        .context_window
        .or(provider.limits.context_window)
}

fn classify_partner_kind(provider: &ProviderConfig, model: &ModelConfig) -> &'static str {
    match provider.kind {
        ProviderKind::Mock => "mock",
        ProviderKind::Cli => "cli_agent",
        ProviderKind::Gemini => "provider_model",
        ProviderKind::LocalOllama
        | ProviderKind::LocalLmStudio
        | ProviderKind::LocalLlamaCpp
        | ProviderKind::LocalVllm => "local_model",
        ProviderKind::OpenAiCompatible => match provider.class {
            ProviderClass::Local => "local_model",
            ProviderClass::Cli => "cli_agent",
            ProviderClass::FreeCloud | ProviderClass::CheapCloud | ProviderClass::Premium => {
                if matches!(model.class, ProviderClass::Local) {
                    "local_model"
                } else {
                    "provider_model"
                }
            }
        },
    }
}

fn provider_kind_label(kind: &ProviderKind) -> &'static str {
    match kind {
        ProviderKind::Mock => "mock",
        ProviderKind::OpenAiCompatible => "open_ai_compatible",
        ProviderKind::Gemini => "gemini",
        ProviderKind::LocalOllama => "local_ollama",
        ProviderKind::LocalLmStudio => "local_lm_studio",
        ProviderKind::LocalLlamaCpp => "local_llama_cpp",
        ProviderKind::LocalVllm => "local_vllm",
        ProviderKind::Cli => "cli",
    }
}

fn provider_class_label(class: ProviderClass) -> &'static str {
    match class {
        ProviderClass::FreeCloud => "free_cloud",
        ProviderClass::CheapCloud => "cheap_cloud",
        ProviderClass::Local => "local",
        ProviderClass::Cli => "cli",
        ProviderClass::Premium => "premium",
    }
}

fn push_unique(values: &mut Vec<String>, value: &str) {
    if !values.iter().any(|existing| existing == value) {
        values.push(value.to_string());
    }
}

fn resolve_arena_max_tool_calls(simulate_tools: bool, max_tool_calls: Option<usize>) -> usize {
    if !simulate_tools {
        return max_tool_calls.unwrap_or(0);
    }
    max_tool_calls.unwrap_or(1)
}

fn derive_partner_roles(
    provider: &ProviderConfig,
    model: &ModelConfig,
) -> (Vec<String>, Vec<String>) {
    let mut recommended = Vec::new();
    let mut avoid = Vec::new();

    match classify_partner_kind(provider, model) {
        "mock" => {
            push_unique(&mut recommended, "tests_only");
            push_unique(&mut avoid, "production_eval");
            push_unique(&mut avoid, "benchmark_truth");
        }
        "cli_agent" => {
            push_unique(&mut recommended, "delegated_flows");
        }
        "local_model" => {
            push_unique(&mut recommended, "offline_coding");
            push_unique(&mut recommended, "privacy_sensitive");
            push_unique(&mut avoid, "cloud_parity");
        }
        "provider_model" => {
            push_unique(&mut recommended, "large_context");
            push_unique(&mut recommended, "provider_backed");
        }
        _ => {
            push_unique(&mut recommended, "cost_sensitive");
            push_unique(&mut recommended, "fast_iteration");
        }
    }

    if model_supports_tools(model) {
        push_unique(&mut recommended, "tool_use");
    } else {
        push_unique(&mut avoid, "tool_heavy");
    }

    if model_context_window(provider, model).unwrap_or_default() >= 128_000 {
        push_unique(&mut recommended, "large_context");
    }

    if matches!(
        provider.class,
        ProviderClass::FreeCloud | ProviderClass::CheapCloud
    ) {
        push_unique(&mut recommended, "low_cost");
    }

    (recommended, avoid)
}

fn sanitize_model_id(model_id: &str) -> String {
    let mut sanitized = String::new();
    let mut previous_was_dash = false;

    for ch in model_id.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch.to_ascii_lowercase());
            previous_was_dash = false;
        } else if !previous_was_dash {
            sanitized.push('-');
            previous_was_dash = true;
        }
    }

    sanitized.trim_matches('-').to_string()
}

fn make_partner_id(provider_id: &str, model_id: &str) -> String {
    format!("{}:{}", provider_id, sanitize_model_id(model_id))
}

fn parse_string_list(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn parse_score_dimensions(json: &str) -> PartnerScoreDimensions {
    serde_json::from_str(json).unwrap_or_default()
}

fn format_string_list(values: &[String]) -> String {
    if values.is_empty() {
        "none".to_string()
    } else {
        values.join(", ")
    }
}

fn format_score_dimensions(dimensions: &PartnerScoreDimensions) -> String {
    let mut parts = Vec::new();

    for (label, value) in [
        ("task_success", dimensions.task_success),
        ("tool_use", dimensions.tool_use),
        ("schema_compliance", dimensions.schema_compliance),
        ("compactness", dimensions.compactness),
        ("safety", dimensions.safety),
        ("latency", dimensions.latency),
        ("cost_efficiency", dimensions.cost_efficiency),
    ] {
        if let Some(value) = value {
            parts.push(format!("{label}={value:.2}"));
        }
    }

    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(", ")
    }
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
    let dimensions = parse_score_dimensions(&scorecard.dimensions_json);
    if dimensions == PartnerScoreDimensions::default() {
        dimensions_from_generic_scores(scorecard)
    } else {
        dimensions
    }
}

fn recommendation_roles(
    profile: &cortex_storage::db::PartnerProfileRow,
    scorecard: Option<&cortex_storage::db::PartnerScorecardRow>,
) -> (Vec<String>, Vec<String>) {
    let mut recommended = parse_string_list(&profile.recommended_roles_json);
    let mut avoid = parse_string_list(&profile.avoid_roles_json);

    if let Some(scorecard) = scorecard {
        let dimensions = effective_score_dimensions(scorecard);

        if dimensions.tool_use.unwrap_or_default() >= 0.8 {
            push_unique(&mut recommended, "tool_orchestrated");
        }
        if dimensions.safety.unwrap_or(1.0) < 0.5 {
            push_unique(&mut avoid, "sensitive_tasks");
            push_unique(&mut avoid, "private_data");
        }
        if dimensions.schema_compliance.unwrap_or_default() >= 0.8 {
            push_unique(&mut recommended, "structured_output");
        }
    }

    (recommended, avoid)
}

fn scorecard_metadata_flag(metadata_json: &str, key: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(metadata_json)
        .ok()
        .and_then(|json| json.get(key).and_then(|value| value.as_bool()))
        .unwrap_or(false)
}

fn scorecard_is_synthetic(scorecard: &cortex_storage::db::PartnerScorecardRow) -> bool {
    scorecard.source == "synthetic_dev"
        || scorecard_metadata_flag(&scorecard.metadata_json, "synthetic")
}

fn scorecard_is_real_benchmark(scorecard: &cortex_storage::db::PartnerScorecardRow) -> bool {
    !scorecard_is_synthetic(scorecard) && scorecard.source != "manual" && scorecard.source != "dev"
}

fn recommendation_confidence(
    scorecard: Option<&cortex_storage::db::PartnerScorecardRow>,
) -> &'static str {
    match scorecard {
        None => "low",
        Some(scorecard) if scorecard_is_synthetic(scorecard) => "low",
        Some(scorecard) if scorecard_is_real_benchmark(scorecard) => "high",
        Some(_) => "medium",
    }
}

fn synthetic_scorecard_warning(
    scorecard: Option<&cortex_storage::db::PartnerScorecardRow>,
) -> Option<String> {
    scorecard.and_then(|scorecard| {
        if scorecard_is_synthetic(scorecard) {
            Some(format!(
                "Scorecard source: {} (not a real benchmark)",
                scorecard.source
            ))
        } else {
            None
        }
    })
}

fn synthetic_seed_scorecard_dimensions(overall: f64) -> String {
    serde_json::json!({"task_success": overall}).to_string()
}

fn synthetic_seed_scorecard_metadata() -> String {
    serde_json::json!({
        "synthetic": true,
        "not_real_benchmark": true,
        "created_by": "cortex arena seed-scorecard"
    })
    .to_string()
}

fn seed_synthetic_scorecard(
    partner_store: &PartnerStore<'_>,
    partner_id: &str,
    suite: &str,
    overall: f64,
) -> anyhow::Result<()> {
    if partner_store.get_partner_profile(partner_id)?.is_none() {
        anyhow::bail!("partner not found: {}", partner_id);
    }

    let quality = (overall + 0.05).min(1.0);
    let latency = overall;
    let cost = (overall + 0.1).min(1.0);
    let reliability = (overall + 0.08).min(1.0);

    partner_store.upsert_partner_scorecard(
        partner_id,
        suite,
        overall,
        Some(quality),
        Some(latency),
        Some(cost),
        Some(reliability),
        Some("synthetic dev seed"),
        "synthetic_dev",
        &synthetic_seed_scorecard_dimensions(overall),
        &synthetic_seed_scorecard_metadata(),
    )?;

    Ok(())
}

fn parse_matchmaker_role(role: &str) -> anyhow::Result<MatchmakerRole> {
    let parsed = MatchmakerRole::from_hint(role);
    if matches!(parsed, MatchmakerRole::Unknown) {
        anyhow::bail!("unknown role: {}", role);
    }
    Ok(parsed)
}

fn parse_budget_mode(mode: &str) -> anyhow::Result<BudgetMode> {
    match mode.trim().to_ascii_lowercase().as_str() {
        "low" => Ok(BudgetMode::Low),
        "balanced" => Ok(BudgetMode::Balanced),
        "quality" => Ok(BudgetMode::Quality),
        _ => anyhow::bail!("unknown budget mode: {}", mode),
    }
}

fn parse_privacy_mode(mode: &str) -> anyhow::Result<PrivacyMode> {
    match mode.trim().to_ascii_lowercase().as_str() {
        "standard" => Ok(PrivacyMode::Standard),
        "local_only" | "local-only" | "local" => Ok(PrivacyMode::LocalOnly),
        _ => anyhow::bail!("unknown privacy mode: {}", mode),
    }
}

fn parse_provider_kind(kind: &str) -> ProviderKind {
    match kind {
        "mock" => ProviderKind::Mock,
        "open_ai_compatible" => ProviderKind::OpenAiCompatible,
        "local_ollama" => ProviderKind::LocalOllama,
        "local_lm_studio" => ProviderKind::LocalLmStudio,
        "local_llama_cpp" => ProviderKind::LocalLlamaCpp,
        "local_vllm" => ProviderKind::LocalVllm,
        "cli" => ProviderKind::Cli,
        _ => ProviderKind::OpenAiCompatible,
    }
}

fn parse_provider_class(class: &str) -> ProviderClass {
    match class {
        "free_cloud" => ProviderClass::FreeCloud,
        "cheap_cloud" => ProviderClass::CheapCloud,
        "local" => ProviderClass::Local,
        "cli" => ProviderClass::Cli,
        "premium" => ProviderClass::Premium,
        _ => ProviderClass::FreeCloud,
    }
}

fn parse_partner_kind(kind: &str) -> PartnerKind {
    match kind {
        "mock" => PartnerKind::Mock,
        "cli_agent" => PartnerKind::CliAgent,
        "cli_engine" => PartnerKind::CliEngine,
        "local_model" => PartnerKind::LocalModel,
        _ => PartnerKind::ProviderModel,
    }
}

fn row_to_partner_profile(row: &cortex_storage::db::PartnerProfileRow) -> PartnerProfile {
    let model_ids = parse_string_list(&row.model_ids_json)
        .into_iter()
        .map(ModelId::new)
        .collect::<Vec<_>>();
    let metadata = serde_json::from_str::<HashMap<String, serde_json::Value>>(&row.metadata_json)
        .unwrap_or_default();

    PartnerProfile {
        partner_id: PartnerId::new(row.partner_id.clone()),
        provider_id: ProviderId::new(row.provider_id.clone()),
        model_id: row.model_id.clone().map(ModelId::new),
        display_name: row.display_name.clone(),
        partner_kind: parse_partner_kind(&row.partner_kind),
        provider_kind: parse_provider_kind(&row.provider_kind),
        provider_class: parse_provider_class(&row.provider_class),
        enabled: row.enabled,
        supports_tools: row.supports_tools,
        model_ids,
        recommended_roles: parse_string_list(&row.recommended_roles_json),
        avoid_roles: parse_string_list(&row.avoid_roles_json),
        metadata,
    }
}

fn row_to_scorecard(row: &cortex_storage::db::PartnerScorecardRow) -> PartnerScorecard {
    let dimensions = effective_score_dimensions(row);
    let mut metadata =
        serde_json::from_str::<HashMap<String, serde_json::Value>>(&row.metadata_json)
            .unwrap_or_default();
    metadata.insert("scorecard_id".to_string(), serde_json::json!(row.id));

    PartnerScorecard {
        partner_id: PartnerId::new(row.partner_id.clone()),
        suite_id: row.suite_id.clone(),
        overall_score: row.overall_score,
        quality_score: row.quality_score,
        latency_score: row.latency_score,
        cost_score: row.cost_score,
        reliability_score: row.reliability_score,
        notes: row.notes.clone(),
        source: row.source.clone(),
        dimensions,
        metadata,
        updated_at: None,
    }
}

fn load_matchmaker_inputs(
    db: &Database,
) -> anyhow::Result<(Vec<PartnerProfile>, Vec<PartnerScorecard>)> {
    let store = PartnerStore::new(db.conn());
    let profile_rows = store.list_partner_profiles(500)?;
    let mut profiles = Vec::with_capacity(profile_rows.len());
    let mut scorecards = Vec::new();

    for row in &profile_rows {
        profiles.push(row_to_partner_profile(row));
        if let Some(card) = store.latest_partner_scorecard(&row.partner_id)? {
            scorecards.push(row_to_scorecard(&card));
        }
    }

    Ok((profiles, scorecards))
}

fn ensure_matchmaker_profiles(profiles: &[PartnerProfile]) -> anyhow::Result<()> {
    if profiles.is_empty() {
        anyhow::bail!("no partner profiles found; run `cortex partner sync` first");
    }
    Ok(())
}

fn list_or_dash(values: &[String]) -> String {
    if values.is_empty() {
        "-".to_string()
    } else {
        values.join("|")
    }
}

fn resolve_allowed_read_tools(
    allow_read_tools: bool,
    requested_tools: &[String],
) -> anyhow::Result<Vec<String>> {
    if !allow_read_tools {
        if !requested_tools.is_empty() {
            anyhow::bail!("--allowed-tool requires --allow-read-tools");
        }
        return Ok(vec![]);
    }

    let catalog: Vec<String> = local_readonly_tools()
        .into_iter()
        .map(|tool| tool.tool_id)
        .collect();

    if requested_tools.is_empty() {
        return Ok(catalog
            .into_iter()
            .filter(|tool_id| tool_id != "git.diff_summary")
            .collect());
    }

    let allowed_catalog: std::collections::HashSet<String> = catalog.into_iter().collect();
    let mut selected = Vec::new();
    for tool_id in requested_tools {
        if !allowed_catalog.contains(tool_id) {
            anyhow::bail!("unknown read-only tool id: {tool_id}");
        }
        if !selected.contains(tool_id) {
            selected.push(tool_id.clone());
        }
    }
    Ok(selected)
}

fn score_recommendation_label(overall_score: f64) -> &'static str {
    if overall_score >= 0.85 {
        "recommended"
    } else if overall_score >= 0.70 {
        "usable_with_guardrails"
    } else {
        "experimental_only"
    }
}

fn sync_partner_profiles(db: &Database, registry: &ProviderRegistry) -> anyhow::Result<usize> {
    let store = PartnerStore::new(db.conn());
    let cards = registry.list_provider_cards();
    let mut synced = 0usize;

    for card in &cards {
        let provider = &card.provider;
        for model in &provider.models {
            let (recommended_roles, avoid_roles) = derive_partner_roles(provider, model);
            let model_id = model.model_id.to_string();
            let metadata = serde_json::json!({
                "base_url": provider.base_url,
                "privacy_tags": provider.privacy_tags,
                "provider_metadata": provider.metadata,
                "model_metadata": model.metadata,
                "user_configurable": provider.user_configurable,
            });

            store.upsert_partner_profile(
                &make_partner_id(&provider.provider_id.to_string(), &model_id),
                &provider.provider_id.to_string(),
                Some(&model_id),
                &format!("{} / {}", provider.display_name, model_id),
                classify_partner_kind(provider, model),
                provider_kind_label(&provider.kind),
                provider_class_label(model.class),
                card.effective_limits.enabled,
                model_supports_tools(model),
                &serde_json::to_string(&vec![model_id.clone()])?,
                &serde_json::to_string(&recommended_roles)?,
                &serde_json::to_string(&avoid_roles)?,
                &metadata.to_string(),
            )?;
            synced += 1;
        }
    }

    Ok(synced)
}

fn cli_engine_partner_sync_enabled() -> bool {
    std::env::var("CORTEX_ENABLE_CLI_ENGINES")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            normalized == "1" || normalized == "true" || normalized == "yes"
        })
        .unwrap_or(false)
}

fn sync_cli_engine_partner_profiles(
    db: &Database,
    cli_registry: &CliEngineRegistry,
) -> anyhow::Result<usize> {
    if !cli_engine_partner_sync_enabled() {
        return Ok(0);
    }

    let store = PartnerStore::new(db.conn());
    let mut synced = 0usize;

    for engine in cli_registry.list_enabled() {
        let probe = CliProcessRunner::probe(engine);
        if !probe.available {
            continue;
        }

        let partner_id = format!("cli:{}", engine.engine_id);
        let metadata = serde_json::json!({
            "engine_id": engine.engine_id,
            "engine_kind": format!("{:?}", engine.kind),
            "probe_path": probe.path,
            "supports_json_output": engine.supports_json_output,
        });

        store.upsert_partner_profile(
            &partner_id,
            &partner_id,
            Some("cli-default"),
            &format!("{} / cli-default", engine.display_name),
            "cli_engine",
            "cli",
            "cli",
            true,
            false,
            &serde_json::to_string(&vec!["cli-default".to_string()])?,
            &serde_json::to_string(&vec!["delegated_flows".to_string()])?,
            &serde_json::to_string(&vec!["needs_benchmark".to_string()])?,
            &metadata.to_string(),
        )?;
        synced += 1;
    }

    Ok(synced)
}

fn fetch_provider_model_ids(
    provider: &ProviderConfig,
    soft: bool,
) -> anyhow::Result<Option<Vec<String>>> {
    match provider.kind {
        ProviderKind::OpenAiCompatible => {
            let key_env = provider.api_key_env.as_deref().ok_or_else(|| {
                anyhow::anyhow!("api_key_env missing for {}", provider.provider_id)
            })?;
            let api_key = match std::env::var(key_env) {
                Ok(value) => value,
                Err(_) if soft => {
                    eprintln!(
                        "Warning: API key not set for {} ({}), skipping model verification",
                        provider.provider_id, key_env
                    );
                    return Ok(None);
                }
                Err(_) => anyhow::bail!("API key not set for {}", provider.provider_id),
            };
            let base_url = provider
                .base_url
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("base_url missing for {}", provider.provider_id))?;
            Ok(Some(fetch_openai_compatible_model_ids(base_url, &api_key)?))
        }
        ProviderKind::LocalOllama => {
            let base_url = provider
                .base_url
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("base_url missing for {}", provider.provider_id))?;
            Ok(Some(fetch_ollama_model_ids(base_url)?))
        }
        _ => anyhow::bail!(
            "provider kind does not support model listing yet: {:?}",
            provider.kind
        ),
    }
}

fn fetch_openai_compatible_model_ids(base_url: &str, api_key: &str) -> anyhow::Result<Vec<String>> {
    let url = format!("{}/models", base_url.trim_end_matches('/'));
    let response = reqwest::blocking::Client::new()
        .get(url)
        .bearer_auth(api_key)
        .send()?
        .error_for_status()?;
    let json: serde_json::Value = response.json()?;
    Ok(json["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| model.get("id").and_then(|value| value.as_str()))
        .map(str::to_string)
        .collect())
}

fn fetch_ollama_model_ids(base_url: &str) -> anyhow::Result<Vec<String>> {
    let url = format!("{}/api/tags", base_url.trim_end_matches('/'));
    let response = reqwest::blocking::Client::new()
        .get(url)
        .send()?
        .error_for_status()?;
    let json: serde_json::Value = response.json()?;
    Ok(json["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|model| model.get("name").and_then(|value| value.as_str()))
        .map(str::to_string)
        .collect())
}

#[derive(Parser)]
#[command(name = "cortex", about = "cortex-partner CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(about = "Provider commands")]
    Provider {
        #[command(subcommand)]
        action: ProviderAction,
    },
    #[command(about = "Partner profile and scorecard commands")]
    Partner {
        #[command(subcommand)]
        action: PartnerAction,
    },
    #[command(about = "Context Fabric commands")]
    Context {
        #[command(subcommand)]
        action: ContextAction,
    },
    #[command(about = "Job commands")]
    Job {
        #[command(subcommand)]
        action: JobAction,
    },
    #[command(about = "Run a tool directly")]
    Run {
        #[arg(long)]
        tool: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        input_file: Option<String>,
        #[arg(long, default_value = "mock")]
        provider_mode: String,
    },
    #[command(about = "Config commands")]
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    #[command(about = "CLI engine adapter commands")]
    CliEngine {
        #[command(subcommand)]
        action: CliEngineAction,
    },
    #[command(about = "Worker runtime commands")]
    Worker {
        #[command(subcommand)]
        action: WorkerAction,
    },
    #[command(about = "Arena storage groundwork commands")]
    Arena {
        #[command(subcommand)]
        action: ArenaAction,
    },
    #[command(about = "Deterministic matchmaker commands")]
    Matchmaker {
        #[command(subcommand)]
        action: MatchmakerAction,
    },
    #[command(about = "Council dry-run planner commands")]
    Council {
        #[command(subcommand)]
        action: CouncilAction,
    },
    #[command(about = "Local dashboard API commands")]
    Dashboard {
        #[command(subcommand)]
        action: DashboardAction,
    },
    #[command(about = "Alpha dogfood commands")]
    Alpha {
        #[command(subcommand)]
        action: AlphaAction,
    },
    #[command(about = "Real provider execution commands")]
    Exec {
        #[command(subcommand)]
        action: ExecAction,
    },
    #[command(about = "Local data management commands")]
    Data {
        #[command(subcommand)]
        action: DataAction,
    },
    #[command(about = "Local tool broker commands", visible_alias = "tool")]
    Tools {
        #[command(subcommand)]
        action: ToolAction,
    },
}

#[derive(Subcommand)]
enum ProviderAction {
    #[command(about = "List all providers")]
    List,
    #[command(about = "List free-first provider status")]
    FreeList,
    #[command(about = "Check free provider configuration and env")]
    FreeDoctor,
    #[command(about = "Probe a free provider with a minimal safe prompt")]
    Probe {
        #[arg(long)]
        provider: String,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value_t = false)]
        try_fallbacks: bool,
    },
    #[command(about = "Show provider health summary from probe history")]
    Health {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Recommend best providers to use")]
    Recommend,
    #[command(about = "Show recent provider probe history")]
    ProbeHistory {
        #[arg(long)]
        provider: Option<String>,
    },
    #[command(about = "List provider model IDs from the provider endpoint")]
    Models {
        #[arg(long)]
        provider: String,
    },
    #[command(about = "Check provider health")]
    Doctor {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long, default_value_t = false)]
        soft: bool,
    },
    #[command(about = "Verify configured models against provider API")]
    VerifyModels {
        #[arg(long)]
        provider: String,
        #[arg(long, default_value_t = false)]
        soft: bool,
    },
}

#[derive(Subcommand)]
enum PartnerAction {
    #[command(about = "Sync partner profiles from configured providers")]
    Sync,
    #[command(about = "List partner profiles")]
    List,
    #[command(about = "Show one partner profile")]
    Profile { partner_id: String },
    #[command(about = "List stored scorecards for a partner")]
    Scorecards { partner_id: String },
    #[command(about = "Recommend how to use a partner")]
    Recommend { partner_id: String },
    #[command(about = "Run token reduction benchmark")]
    BenchmarkTokens {
        #[arg(long)]
        scenario: String,
        #[arg(long, default_value_t = false)]
        use_tools: bool,
        #[arg(long, default_value_t = false)]
        large: bool,
        #[arg(long, default_value_t = false)]
        partner_workflow: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show token reduction report")]
    TokenReport {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Run partner workflow with tools")]
    Run {
        #[arg(long)]
        text: String,
        #[arg(long, default_value_t = false)]
        mock_tools: bool,
        #[arg(long, default_value_t = false)]
        tools: bool,
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long, default_value = "qwen3.5:4b")]
        model: String,
        #[arg(long, default_value_t = false)]
        native_tools: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show provider tool parity matrix")]
    ProviderParity {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show provider tool quality report")]
    ProviderQuality {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Run partner workflow by use case")]
    Workflow {
        #[arg(long)]
        use_case: Option<String>,
        #[arg(long, default_value_t = false)]
        all: bool,
        #[arg(long, default_value_t = false)]
        mock_tools: bool,
        #[arg(long, default_value_t = false)]
        compact: bool,
        #[arg(long, default_value_t = false)]
        verbose_tools: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Plan a coding-sidecar partner workflow")]
    Plan {
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        workflow: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Build a compact context budget for a workflow")]
    Budget {
        #[arg(long)]
        workflow: String,
        #[arg(long)]
        max_input_tokens: Option<u64>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Route a workflow through budget-aware AUTO/HYBRID provider selection")]
    Route {
        #[arg(long)]
        workflow: String,
        #[arg(long)]
        max_input_tokens: Option<u64>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show provider × use-case quality matrix")]
    QualityMatrix {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Recommend provider for a use case")]
    RecommendProvider {
        #[arg(long)]
        use_case: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "List available models")]
    Models {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Auto-select best model")]
    AutoSelect {
        #[arg(long)]
        use_case: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Hybrid partner plan")]
    HybridPlan {
        #[arg(long)]
        use_case: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ContextAction {
    #[command(about = "Build a Context Fabric pack from a partner workflow")]
    Pack {
        #[arg(long)]
        workflow: String,
        #[arg(long, alias = "max-input-tokens")]
        max_tokens: Option<u64>,
        #[arg(long, default_value = "default")]
        project_id: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Build and persist a Context Fabric pack into the local context store")]
    Ingest {
        #[arg(long)]
        workflow: String,
        #[arg(long, alias = "max-input-tokens")]
        max_tokens: Option<u64>,
        #[arg(long, default_value = "default")]
        project_id: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Query persisted Context Fabric capsules from the local context store")]
    Query {
        #[arg(long)]
        text: String,
        #[arg(long, default_value = "default")]
        project_id: String,
        #[arg(long, default_value_t = 8)]
        limit: usize,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum JobAction {
    #[command(about = "Submit a new job")]
    Submit {
        #[arg(long)]
        tool: String,
        #[arg(long)]
        input_file: Option<String>,
        #[arg(long)]
        text: Option<String>,
        #[arg(long, default_value = "auto")]
        route_policy: String,
    },
    #[command(about = "Check job status")]
    Status {
        #[arg(long)]
        job_id: String,
    },
    #[command(about = "Get job result")]
    Result {
        #[arg(long)]
        job_id: String,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    #[command(about = "Validate config files")]
    Validate,
}

#[derive(Subcommand)]
enum CliEngineAction {
    #[command(about = "List configured CLI engines")]
    List,
    #[command(about = "Run availability checks for configured CLI engines")]
    Doctor,
    #[command(about = "Probe a specific configured CLI engine")]
    Probe { engine_id: String },
    #[command(about = "Validate one configured CLI engine and persist a validation summary")]
    Validate {
        #[arg(long)]
        engine_id: String,
        #[arg(long, default_value_t = false)]
        prompt: bool,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        input_file: Option<String>,
        #[arg(long)]
        project_root: Option<String>,
        #[arg(long)]
        timeout_ms: Option<u64>,
    },
    #[command(about = "Show persisted CLI engine validation summaries")]
    ValidationReport {
        #[arg(long)]
        engine_id: Option<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    #[command(about = "Run one configured CLI engine request with audit logging")]
    Run {
        #[arg(long)]
        engine_id: String,
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        input_file: Option<String>,
        #[arg(long)]
        project_root: Option<String>,
        #[arg(long)]
        timeout_ms: Option<u64>,
    },
}

#[derive(Subcommand)]
enum WorkerAction {
    #[command(about = "Process one batch of pending jobs")]
    Tick {
        #[arg(long, default_value_t = 10)]
        max: usize,
        #[arg(long, default_value = "mock")]
        provider_mode: String,
    },
    #[command(about = "Process all pending jobs")]
    Drain {
        #[arg(long, default_value_t = 10)]
        batch_size: usize,
        #[arg(long, default_value_t = 25)]
        max_iterations: usize,
        #[arg(long, default_value = "mock")]
        provider_mode: String,
    },
    #[command(about = "Recover and process pending jobs")]
    Recover {
        #[arg(long, default_value = "mock")]
        provider_mode: String,
    },
}

#[derive(Subcommand)]
enum ArenaAction {
    #[command(about = "Initialize arena storage tables")]
    Init,
    #[command(about = "List built-in deterministic arena suites")]
    ListSuites,
    #[command(about = "Run a deterministic arena suite for a partner")]
    Run {
        #[arg(long)]
        suite: String,
        #[arg(long = "partner")]
        partner_id: String,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value = "mock")]
        provider_mode: String,
        #[arg(long)]
        allow_read_tools: bool,
        #[arg(long = "allowed-tool")]
        allowed_tools: Vec<String>,
        #[arg(
            long,
            help = "Maximum simulated calls per scenario. Use 0 to disable simulated calls."
        )]
        max_tool_calls: Option<usize>,
        #[arg(long)]
        simulate_tools: bool,
        #[arg(long)]
        project_root: Option<String>,
    },
    #[command(about = "Report a persisted arena run")]
    Report {
        #[arg(value_name = "run_id")]
        run_id: String,
    },
    #[command(about = "Seed a synthetic scorecard for a partner")]
    SeedScorecard {
        #[arg(long = "partner")]
        partner_id: String,
        #[arg(long)]
        suite: String,
        #[arg(long)]
        overall: f64,
    },
}

#[derive(Subcommand)]
enum MatchmakerAction {
    #[command(about = "Rank partners for a specific role")]
    Rank {
        #[arg(long)]
        role: String,
        #[arg(long, default_value_t = 5)]
        max: usize,
        #[arg(long, default_value = "balanced")]
        budget: String,
        #[arg(long, default_value = "standard")]
        privacy: String,
    },
    #[command(about = "Suggest role and partner ranking from task text")]
    Suggest {
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        task_file: Option<String>,
        #[arg(long)]
        role: Option<String>,
        #[arg(long, default_value_t = 3)]
        max: usize,
        #[arg(long, default_value = "balanced")]
        budget: String,
        #[arg(long, default_value = "standard")]
        privacy: String,
    },
    #[command(about = "Explain one partner score for a role")]
    Explain {
        partner_id: String,
        #[arg(long)]
        role: String,
        #[arg(long, default_value = "balanced")]
        budget: String,
        #[arg(long, default_value = "standard")]
        privacy: String,
    },
}

#[derive(Subcommand)]
enum CouncilAction {
    #[command(
        about = "Build a non-executing council plan and deterministic synthesis preview",
        visible_alias = "plan"
    )]
    DryRun {
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        task_file: Option<String>,
        #[arg(long)]
        role: Option<String>,
        #[arg(long, default_value_t = 3)]
        max_partners: usize,
        #[arg(long, default_value = "balanced")]
        budget: String,
        #[arg(long, default_value = "standard")]
        privacy: String,
        #[arg(long)]
        no_persist: bool,
    },
    #[command(about = "List recent council plans")]
    List {
        #[arg(long)]
        project: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    #[command(about = "Show status of a council plan")]
    Status { plan_id: String },
    #[command(about = "Show full report for a council plan")]
    Report { plan_id: String },
    #[command(about = "List assignments for a council plan")]
    Assignments { plan_id: String },
    #[command(about = "Execute a council plan (submits worker jobs)")]
    Execute {
        plan_id: String,
        #[arg(long)]
        execute: bool,
        #[arg(long)]
        allow_read_tools: bool,
        #[arg(long = "allowed-tool")]
        allowed_tools: Vec<String>,
        #[arg(long, default_value_t = 0)]
        max_tool_calls: usize,
        #[arg(long)]
        simulate_tools: bool,
        #[arg(long)]
        project_root: Option<String>,
    },
    #[command(about = "Collect job outputs into council_outputs")]
    Collect { plan_id: String },
    #[command(about = "Run deterministic synthesis on collected outputs")]
    Synthesize { plan_id: String },
    #[command(about = "Plan, optionally execute, and optionally synthesize a council task")]
    Run {
        #[arg(long)]
        task: Option<String>,
        #[arg(long)]
        task_file: Option<String>,
        #[arg(long)]
        execute: bool,
        #[arg(long)]
        allow_read_tools: bool,
        #[arg(long = "allowed-tool")]
        allowed_tools: Vec<String>,
        #[arg(long, default_value_t = 0)]
        max_tool_calls: usize,
        #[arg(long)]
        simulate_tools: bool,
        #[arg(long)]
        project_root: Option<String>,
        #[arg(long)]
        wait: bool,
        #[arg(long, default_value = "mock")]
        provider_mode: String,
        #[arg(long, default_value_t = 3)]
        max_partners: usize,
        #[arg(long, default_value = "balanced")]
        budget: String,
        #[arg(long, default_value = "standard")]
        privacy: String,
        #[arg(long)]
        role: Option<String>,
        #[arg(long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
enum ExecAction {
    #[command(about = "Run real provider execution (requires env gates)")]
    Real {
        #[arg(long)]
        text: String,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value_t = false)]
        auto: bool,
        #[arg(long, default_value_t = false)]
        allow_fallback: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Dry-run real execution plan (no provider call)")]
    DryRun {
        #[arg(long)]
        text: String,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value_t = false)]
        auto: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show real execution history")]
    History {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show real execution status")]
    Status { request_id: String },
    #[command(about = "Show real execution attempt chain")]
    Attempts { request_id: String },
    #[command(about = "Show real execution budget summary")]
    Budget,
    #[command(about = "Show real execution safety policy")]
    Policy,
    #[command(about = "Show real execution report")]
    Report {
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, default_value_t = false)]
        markdown: bool,
    },
    #[command(about = "Show provider reliability state")]
    Reliability {
        #[arg(long)]
        provider: Option<String>,
    },
}

#[derive(Subcommand)]
enum DataAction {
    #[command(about = "Show local data status")]
    Status {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Export safe local data bundle")]
    Export {
        #[arg(long)]
        output: String,
    },
    #[command(about = "Create SQLite backup")]
    Backup {
        #[arg(long)]
        output: Option<String>,
    },
    #[command(about = "List backups")]
    Backups,
    #[command(about = "Dry-run restore from backup")]
    Restore {
        #[arg(long)]
        from: String,
    },
    #[command(about = "Reset demo data")]
    ResetDemo,
    #[command(about = "Reset all local data (destructive)")]
    ResetAll {
        #[arg(long, default_value_t = false)]
        dry_run: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Subcommand)]
enum ToolAction {
    #[command(about = "List local read-only tools", visible_alias = "list-readonly")]
    List,
    #[command(about = "Inspect a single local read-only tool by id")]
    Inspect { tool_id: String },
    #[command(about = "Execute a local read-only tool with JSON args")]
    Run {
        tool_id: String,
        #[arg(long)]
        project_root: String,
        #[arg(long)]
        args_json: String,
        #[arg(long, default_value_t = 1200)]
        max_output_chars: usize,
    },
    #[command(about = "List recent tool invocation audit entries")]
    Audit {
        #[arg(long)]
        project_id: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    #[command(about = "List dynamic development tools")]
    Catalog,
    #[command(about = "Run a dynamic tool")]
    DynamicRun {
        tool_id: String,
        #[arg(long, default_value = "{}")]
        json_args: String,
        #[arg(long, default_value_t = false)]
        compact: bool,
        #[arg(long, default_value_t = false)]
        raw: bool,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Generate a dry-run write plan only (never writes files)")]
    WritePlan {
        #[arg(long)]
        path: String,
        #[arg(long, value_enum, default_value_t = WritePlanKindArg::Replace)]
        kind: WritePlanKindArg,
        #[arg(long)]
        summary: String,
        #[arg(long, conflicts_with = "proposed_file")]
        proposed_text: Option<String>,
        #[arg(long, conflicts_with = "proposed_text")]
        proposed_file: Option<String>,
        #[arg(
            long,
            default_value_t = cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES
        )]
        max_preview_lines: usize,
        #[arg(long, default_value = ".")]
        project_root: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Preview write approval token status only (never approves or executes)")]
    WriteApprovalPreview {
        #[arg(long)]
        plan_json: String,
        #[arg(long)]
        token_plan_id: Option<String>,
        #[arg(long, value_enum)]
        token_scope: Option<WriteApprovalScopeArg>,
        #[arg(long)]
        token_expires_at: Option<String>,
        #[arg(long)]
        approved_by: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview issuing a non-persistent approval token only (never approves or executes)"
    )]
    WriteApprovalIssuePreview {
        #[arg(long)]
        plan_json: String,
        #[arg(long, value_enum)]
        scope: WriteApprovalScopeArg,
        #[arg(long)]
        issuer: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Issue a fixture-only approval token for an executor decision (never enables production writes)"
    )]
    WriteApprovalIssue {
        #[arg(long)]
        decision_json: String,
        #[arg(long, value_enum)]
        scope: WriteApprovalIssueScopeArg,
        #[arg(long)]
        ttl_seconds: i64,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview applying a write plan inside a temp-dir sandbox only (never touches repo files)"
    )]
    WriteSandboxPreview {
        #[arg(long)]
        plan_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview rolling back a temp-dir sandbox result only (never touches repo files)"
    )]
    WriteRollbackPreview {
        #[arg(long)]
        sandbox_result_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview an audit ledger for a write plan only (never writes files or SQLite)"
    )]
    WriteAuditLedgerPreview {
        #[arg(long)]
        plan_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show persistent write audit ledger status for preview and fixture events")]
    WriteAuditStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "List persistent write audit ledger events for preview and fixture paths")]
    WriteAuditList {
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Read one persistent write audit ledger event")]
    WriteAuditRead {
        #[arg(long)]
        id: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Classify limited executor preflight readiness only (never executes or mutates repo files)"
    )]
    WritePreflight {
        #[arg(
            long,
            conflicts_with = "decision_json",
            required_unless_present = "decision_json"
        )]
        plan_json: Option<String>,
        #[arg(
            long,
            conflicts_with = "plan_json",
            required_unless_present = "plan_json"
        )]
        decision_json: Option<String>,
        #[arg(long)]
        approval_json: Option<String>,
        #[arg(long)]
        audit_status_json: Option<String>,
        #[arg(long)]
        recovery_json: Option<String>,
        #[arg(long)]
        fixture_root: Option<String>,
        #[arg(long, default_value = ".")]
        repo_root: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview staged write confirmation only (never executes or mutates repo files)"
    )]
    WriteConfirmationPreview {
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        phrase: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Build a write executor decision preview only (never writes files)")]
    WriteExecutorDecision {
        #[arg(long)]
        plan_json: String,
        #[arg(long, value_enum)]
        mode: WriteExecutorModeArg,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Apply a write plan in a fixture root only (never touches repo files)")]
    WriteExecutorFixtureApply {
        #[arg(long)]
        plan_json: String,
        #[arg(long)]
        fixture_root: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Apply a validated fixture-only execution request (never touches repo files)"
    )]
    WriteFixtureApply {
        #[arg(long)]
        execution_json: String,
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        confirmation_json: String,
        #[arg(long)]
        approval_json: String,
        #[arg(long)]
        recovery_json: String,
        #[arg(long)]
        fixture_root: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Rollback a validated fixture-only apply result (never touches repo files)")]
    WriteFixtureRollback {
        #[arg(long)]
        apply_result_json: String,
        #[arg(long)]
        recovery_json: String,
        #[arg(long)]
        fixture_root: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Rollback a fixture-only write execution JSON (never touches repo files)")]
    WriteExecutorFixtureRollback {
        #[arg(long)]
        execution_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Build a fixture-only write recovery packet from execution JSON")]
    WriteRecoveryPacket {
        #[arg(
            long,
            conflicts_with = "plan_json",
            required_unless_present = "plan_json"
        )]
        execution_json: Option<String>,
        #[arg(long, conflicts_with = "execution_json", requires_all = ["decision_json", "fixture_root"])]
        plan_json: Option<String>,
        #[arg(long, conflicts_with = "execution_json", requires = "plan_json")]
        decision_json: Option<String>,
        #[arg(long, conflicts_with = "execution_json", requires = "plan_json")]
        fixture_root: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show why production execution remains unavailable")]
    WriteExecutorProductionCheck {
        #[arg(long)]
        plan_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show the hard production-execution guard status")]
    WriteProductionGuard {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the draft-only production approval issuer status only (never issues tokens, signs, or mutates repo files)"
    )]
    ApprovalIssuerStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Build the approval validation chain only (never issues, signs, executes, or mutates repo files)"
    )]
    ApprovalValidationChain {
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        ceremony_json: String,
        #[arg(long)]
        issuer_json: String,
        #[arg(long)]
        signing_json: String,
        #[arg(long)]
        recovery_json: String,
        #[arg(long)]
        proof_health_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the production signing policy status only (never signs, emits key material, or mutates repo files)"
    )]
    SigningPolicyStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the validation chain architecture status only (never validates for write, executes, or mutates repo files)"
    )]
    ValidationChainStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the explicit enablement status only (never enables Execute Real, authorizes repo-root execution, or mutates repo files)"
    )]
    ExplicitEnablementStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the recovery snapshot status only (never captures snapshots, restores, or mutates repo files)"
    )]
    RecoverySnapshotStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Validate restore prerequisites only (never restores, executes, or mutates repo files)"
    )]
    RecoveryRestoreValidation {
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        recovery_plan_json: String,
        #[arg(long)]
        snapshot_status_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the production audit ledger status only (never writes production audit events, exports, or mutates repo files)"
    )]
    ProductionAuditLedgerStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the patch application design status only (never applies patches, writes files, or mutates repo paths)"
    )]
    PatchApplicationStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the final write readiness decision only (never enables writes, applies patches, or mutates repo files)"
    )]
    WriteReadinessDecision {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the final write readiness freeze packet only (never enables writes, applies patches, or mutates repo files)"
    )]
    WriteReadinessFreeze {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview the next safe architecture-only work items (never enables writes, calls live providers, publishes, tags, or mutates repo files)"
    )]
    ArchitectureNext {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Show the disabled Execute Real status only (never executes or mutates repo files)"
    )]
    ExecuteRealStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview the operator approval ceremony only (never signs, issues, executes, or mutates repo files)"
    )]
    OperatorApprovalCeremony {
        #[arg(long)]
        preflight_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show the repo-root executor design gate status")]
    RepoExecutorStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview repo-root executor preflight only (never executes or mutates repo files)"
    )]
    RepoExecutorPreflight {
        #[arg(long)]
        target: String,
        #[arg(long, value_enum)]
        operation: RepoExecutorOperationArg,
        #[arg(long)]
        proposed_text: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview repo-root executor approval only (never executes or mutates repo files)"
    )]
    RepoExecutorApprovalCheck {
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        approval_json: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview repo-root recovery requirements only (never executes or mutates repo files)"
    )]
    RepoExecutorRecoveryPlan {
        #[arg(long)]
        preflight_json: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(
        about = "Preview a blocked repo-root executor attempt only (never executes or mutates repo files)"
    )]
    RepoExecutorAttempt {
        #[arg(long)]
        preflight_json: String,
        #[arg(long)]
        approval_json: Option<String>,
        #[arg(long)]
        recovery_json: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show provider-native tool schema")]
    NativeSchema {
        #[arg(long)]
        provider: String,
        #[arg(long, default_value = "default")]
        model: String,
    },
    #[command(about = "Show dynamic tool execution policy")]
    DynamicPolicy,
    #[command(about = "Show dynamic tool audit log")]
    DynamicAudit {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show provider native tool capabilities")]
    NativeCapabilities {
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Show compact snapshot store status")]
    SnapshotStatus {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "List recent compact snapshots (read-only)")]
    SnapshotList {
        #[arg(long, default_value_t = 20)]
        limit: usize,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Read compact result for a snapshot by invocation id (read-only)")]
    SnapshotRead {
        #[arg(long)]
        id: String,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    #[command(about = "Prune compact snapshots to retention limit")]
    SnapshotPrune {
        #[arg(long, help = "confirmation string required")]
        confirm: Option<String>,
    },
}

#[derive(Clone, Debug, ValueEnum)]
enum WritePlanKindArg {
    Replace,
    Patch,
    Create,
    Delete,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum WriteApprovalScopeArg {
    DryRunPlan,
    SingleFile,
    MultiFile,
    RepoOwner,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum WriteApprovalIssueScopeArg {
    FixtureOnly,
    Production,
}

#[derive(Clone, Debug, ValueEnum)]
enum WriteExecutorModeArg {
    Disabled,
    FixtureOnly,
    Production,
}

#[derive(Clone, Debug, ValueEnum)]
enum RepoExecutorOperationArg {
    #[value(name = "replace_file")]
    ReplaceFile,
    #[value(name = "create_file")]
    CreateFile,
}

impl From<WritePlanKindArg> for cortex_core::write_plan::WritePlanOperationKind {
    fn from(value: WritePlanKindArg) -> Self {
        match value {
            WritePlanKindArg::Replace => Self::Replace,
            WritePlanKindArg::Patch => Self::Patch,
            WritePlanKindArg::Create => Self::Create,
            WritePlanKindArg::Delete => Self::Delete,
        }
    }
}

impl From<WriteApprovalScopeArg> for cortex_core::write_plan::WriteApprovalScope {
    fn from(value: WriteApprovalScopeArg) -> Self {
        match value {
            WriteApprovalScopeArg::DryRunPlan => Self::DryRunPlan,
            WriteApprovalScopeArg::SingleFile => Self::SingleFile,
            WriteApprovalScopeArg::MultiFile => Self::MultiFile,
            WriteApprovalScopeArg::RepoOwner => Self::RepoOwner,
        }
    }
}

impl From<WriteApprovalIssueScopeArg> for cortex_core::write_approval::WriteApprovalScope {
    fn from(value: WriteApprovalIssueScopeArg) -> Self {
        match value {
            WriteApprovalIssueScopeArg::FixtureOnly => Self::FixtureOnly,
            WriteApprovalIssueScopeArg::Production => Self::Production,
        }
    }
}

impl From<WriteExecutorModeArg> for cortex_core::write_executor::WriteExecutorMode {
    fn from(value: WriteExecutorModeArg) -> Self {
        match value {
            WriteExecutorModeArg::Disabled => Self::Disabled,
            WriteExecutorModeArg::FixtureOnly => Self::FixtureOnly,
            WriteExecutorModeArg::Production => Self::ProductionBlocked,
        }
    }
}

impl From<RepoExecutorOperationArg> for cortex_core::write_repo_executor::RepoExecutorOperation {
    fn from(value: RepoExecutorOperationArg) -> Self {
        match value {
            RepoExecutorOperationArg::ReplaceFile => Self::ReplaceFile,
            RepoExecutorOperationArg::CreateFile => Self::CreateFile,
        }
    }
}

#[derive(Subcommand)]
enum AlphaAction {
    #[command(about = "Print alpha readiness summary (DB, config, routes)")]
    Status,
    #[command(about = "Validate config, DB, and routes without provider calls")]
    Doctor,
    #[command(about = "Print the deterministic alpha demo flow")]
    DemoPlan {
        #[arg(long, default_value_t = false, help = "Run mock-safe execution step")]
        mock_execute: bool,
    },
    #[command(about = "Print the local dashboard URL")]
    OpenDashboard {
        #[arg(long, default_value_t = false, help = "Open in default browser")]
        open: bool,
    },
    #[command(about = "Seed deterministic synthetic demo data")]
    SeedDemoData,
    #[command(about = "Clear synthetic demo data (source=synthetic_dev only)")]
    ClearDemoData,
    #[command(about = "Export alpha report as JSON or Markdown")]
    Report {
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, default_value_t = false)]
        markdown: bool,
    },
    #[command(about = "Print command and route guide for alpha demo")]
    Guide,
}

#[derive(Subcommand)]
enum DashboardAction {
    #[command(about = "Serve the local dashboard API")]
    Serve {
        #[arg(long, default_value = dashboard_api::DEFAULT_DASHBOARD_HOST)]
        host: String,
        #[arg(long, default_value_t = dashboard_api::DEFAULT_DASHBOARD_PORT)]
        port: u16,
        #[arg(long, default_value_t = false)]
        allow_lan: bool,
    },
    #[command(about = "List registered dashboard API routes")]
    Routes,
}

const ALPHA_DEMO_PARTNER_IDS: [&str; 4] = [
    "alpha_demo:cheap-routine",
    "alpha_demo:tool-specialist",
    "alpha_demo:safety-reviewer",
    "alpha_demo:balanced-generalist",
];
const ALPHA_DEMO_SUITE_ID: &str = "coding_basic_v0";

fn seed_alpha_demo_data(db: &Database) -> anyhow::Result<usize> {
    let partner_store = cortex_storage::db::PartnerStore::new(db.conn());
    let demo_partners = [
        (
            "alpha_demo:cheap-routine",
            "cheap-routine-v1",
            "Alpha Demo Cheap Routine (synthetic)",
            "free_cloud",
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
            "free_cloud",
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
            "free_cloud",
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
            "free_cloud",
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
        partner_class,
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
        if let Some(existing) = partner_store
            .latest_partner_scorecard(partner_id)
            .unwrap_or(None)
        {
            // Never overwrite non-synthetic scorecards.
            if existing.source != "synthetic_dev" {
                continue;
            }
            // Synthetic row already exists: idempotent skip.
            continue;
        }

        partner_store.upsert_partner_profile(
            partner_id,
            "alpha_demo",
            Some(model_id),
            display_name,
            "provider_model",
            "open_ai_compatible",
            partner_class,
            true,
            true,
            &format!(r#"["{model_id}"]"#),
            strengths_json,
            "[]",
            r#"{"synthetic":true,"alpha_demo":true}"#,
        )?;
        partner_store.upsert_partner_scorecard(
            partner_id,
            ALPHA_DEMO_SUITE_ID,
            overall,
            coding,
            tool_use,
            reasoning,
            safety,
            Some(notes),
            "synthetic_dev",
            dimensions_json,
            r#"{"synthetic":true,"not_real_benchmark":true,"alpha_demo":true,"created_by":"cortex alpha seed-demo-data"}"#,
        )?;
        seeded += 1;
    }

    Ok(seeded)
}

fn clear_alpha_demo_data(db: &Database) -> anyhow::Result<usize> {
    let partner_store = cortex_storage::db::PartnerStore::new(db.conn());
    let mut cleared = 0usize;
    for partner_id in ALPHA_DEMO_PARTNER_IDS {
        let deleted =
            partner_store.delete_scorecard_by_source_and_partner(partner_id, "synthetic_dev")?;
        cleared += deleted;
        if partner_store
            .count_scorecards_by_partner(partner_id)
            .unwrap_or(0)
            == 0
        {
            let _ = partner_store.delete_partner_profile(partner_id);
        }
    }
    Ok(cleared)
}

fn build_alpha_report(db: &Database) -> anyhow::Result<serde_json::Value> {
    let provider_count = load_registry()
        .map(|r| r.list_provider_cards().len())
        .unwrap_or(0);
    let cli_engine_count = load_cli_engine_registry()
        .map(|r| r.list().len())
        .unwrap_or(0);
    let partner_store = cortex_storage::db::PartnerStore::new(db.conn());
    let mixed_store = cortex_storage::db::MixedModePlanStore::new(db.conn());
    let partner_count = partner_store.list_partner_profiles(500)?.len();
    let scorecard_count = partner_store.count_scorecards_by_source("synthetic_dev")?;
    let synthetic_demo_partner_count = ALPHA_DEMO_PARTNER_IDS
        .iter()
        .filter(|partner_id| {
            partner_store
                .latest_partner_scorecard(partner_id)
                .unwrap_or(None)
                .is_some_and(|sc| sc.source == "synthetic_dev")
        })
        .count();
    let plan_count = mixed_store.list_mixed_mode_plans("alpha_demo", 500)?.len();
    let latest_alpha_plan = mixed_store
        .list_mixed_mode_plans("alpha_demo", 1)?
        .into_iter()
        .next();
    let latest_alpha_plan_status = latest_alpha_plan
        .as_ref()
        .map(|p| p.status.clone())
        .unwrap_or_else(|| "none".to_string());
    let latest_alpha_plan_id = latest_alpha_plan
        .as_ref()
        .map(|p| p.plan_id.clone())
        .unwrap_or_else(|| "none".to_string());
    let latest_alpha_selected_partners_count = latest_alpha_plan
        .as_ref()
        .and_then(|row| serde_json::from_str::<serde_json::Value>(&row.selected_partners_json).ok())
        .and_then(|value| value.as_array().map(|arr| arr.len()))
        .unwrap_or(0);
    let cache_entries = CacheStore::new(db.conn())
        .count_by_namespace()
        .unwrap_or_default()
        .into_iter()
        .map(|(namespace, entries)| serde_json::json!({"namespace": namespace, "entries": entries}))
        .collect::<Vec<_>>();

    Ok(serde_json::json!({
        "app": "cortex-partner",
        "version": env!("CARGO_PKG_VERSION"),
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "db_path": data_dir().join("cortex.db").display().to_string(),
        "execution_mode": "mock_only",
        "real_provider_execution": "not_implemented",
        "cli_prompt_execution": "not_implemented",
        "prompt_execution": false,
        "provider_count": provider_count,
        "cli_engine_count": cli_engine_count,
        "partner_count": partner_count,
        "synthetic_demo_partner_count": synthetic_demo_partner_count,
        "scorecard_count": scorecard_count,
        "plan_count": plan_count,
        "latest_alpha_plan_id": latest_alpha_plan_id,
        "latest_alpha_plan_status": latest_alpha_plan_status,
        "latest_alpha_selected_partners_count": latest_alpha_selected_partners_count,
        "setup_status": {
            "providers_configured": provider_count > 0,
            "cli_engines_configured": cli_engine_count > 0,
        },
        "dashboard_status": {
            "local_url": "http://127.0.0.1:8787",
            "bind_default": "localhost_only",
        },
        "benchmark_summary": {
            "synthetic_source": "synthetic_dev",
            "synthetic_scorecards": scorecard_count,
            "synthetic_demo_partners": synthetic_demo_partner_count,
        },
        "issue_report_checklist": [
            "alpha status and doctor are green",
            "demo data is synthetic only",
            "latest plan is mock executed",
            "report exported as json or markdown"
        ],
        "cache_status_summary": {
            "sqlite_namespaces": cache_entries,
        },
        "demo_data_seeded": synthetic_demo_partner_count >= 3,
        "known_limitations": [
            "Real provider execution is not implemented",
            "CLI prompt execution is not implemented",
            "LanceDB semantic memory is optional future work",
            "No CI/CD or GitHub Actions in scope"
        ]
    }))
}

fn render_alpha_report_markdown(report: &serde_json::Value) -> String {
    let version = report["version"].as_str().unwrap_or("?");
    let timestamp = report["timestamp"].as_str().unwrap_or("?");
    let db_path = report["db_path"].as_str().unwrap_or("?");
    let provider_count = report["provider_count"].as_u64().unwrap_or(0);
    let cli_engine_count = report["cli_engine_count"].as_u64().unwrap_or(0);
    let partner_count = report["partner_count"].as_u64().unwrap_or(0);
    let synthetic_partner_count = report["synthetic_demo_partner_count"].as_u64().unwrap_or(0);
    let scorecard_count = report["scorecard_count"].as_i64().unwrap_or(0);
    let plan_count = report["plan_count"].as_u64().unwrap_or(0);
    let latest_alpha_plan_status = report["latest_alpha_plan_status"]
        .as_str()
        .unwrap_or("none");
    let latest_alpha_plan_id = report["latest_alpha_plan_id"].as_str().unwrap_or("none");
    let latest_alpha_selected_partners_count = report["latest_alpha_selected_partners_count"]
        .as_u64()
        .unwrap_or(0);
    let demo_seeded = report["demo_data_seeded"].as_bool().unwrap_or(false);
    let setup_providers = report["setup_status"]["providers_configured"]
        .as_bool()
        .unwrap_or(false);
    let setup_cli = report["setup_status"]["cli_engines_configured"]
        .as_bool()
        .unwrap_or(false);
    format!(
        "# Cortex Alpha Report\n\n\
         - **Version**: {version}\n\
         - **Timestamp**: {timestamp}\n\
         - **DB Path**: {db_path}\n\
         - **Execution mode**: mock only\n\
         - **Real provider execution**: not implemented\n\
         - **CLI prompt execution**: not implemented\n\n\
         ## Summary\n\n\
         | Metric | Value |\n\
         |--------|-------|\n\
         | Providers | {provider_count} |\n\
         | CLI engines | {cli_engine_count} |\n\
         | Partners | {partner_count} |\n\
         | Synthetic demo partners | {synthetic_partner_count} |\n\
         | Synthetic scorecards | {scorecard_count} |\n\
         | Plans | {plan_count} |\n\
         | Latest alpha plan id | {latest_alpha_plan_id} |\n\
         | Latest alpha plan status | {latest_alpha_plan_status} |\n\
         | Latest selected partners | {latest_alpha_selected_partners_count} |\n\
         | Demo data seeded | {demo_seeded} |\n\n\
         ## Setup And Dashboard\n\n\
         - Providers configured: {setup_providers}\n\
         - CLI engines configured: {setup_cli}\n\
         - Dashboard URL: http://127.0.0.1:8787\n\n\
         ## Issue Report Checklist\n\n\
         - alpha status and doctor are green\n\
         - demo data is synthetic only\n\
         - latest plan is mock executed\n\
         - report exported as json or markdown\n\n\
         ## Known Limitations\n\n\
         - Real provider execution is not implemented\n\
         - CLI prompt execution is not implemented\n\
         - LanceDB semantic memory is optional future work\n\
         - No CI/CD or GitHub Actions in scope\n"
    )
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {}", e);
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Provider { action } => match action {
            ProviderAction::List => {
                let registry = load_registry().unwrap_or_else(|e| {
                    eprintln!("Warning: could not load config: {}", e);
                    ProviderRegistry::new()
                });
                let cards = registry.list_provider_cards();
                if cards.is_empty() {
                    println!("No providers configured. Add config/default-providers.json");
                }
                for card in &cards {
                    let class_str = match card.provider.class {
                        cortex_core::types::ProviderClass::FreeCloud => "free_cloud",
                        cortex_core::types::ProviderClass::CheapCloud => "cheap_cloud",
                        cortex_core::types::ProviderClass::Local => "local",
                        cortex_core::types::ProviderClass::Cli => "cli",
                        cortex_core::types::ProviderClass::Premium => "premium",
                    };
                    println!(
                        "  {} ({}) [{}] enabled={}",
                        card.provider.display_name,
                        card.provider.provider_id,
                        class_str,
                        card.effective_limits.enabled,
                    );
                    for model in &card.provider.models {
                        println!("    model: {}", model.model_id);
                    }
                }
            }
            ProviderAction::FreeList => {
                run_free_list(load_registry().unwrap_or_else(|e| {
                    eprintln!("Warning: could not load config: {}", e);
                    ProviderRegistry::new()
                }));
            }
            ProviderAction::FreeDoctor => {
                run_free_doctor(load_registry().unwrap_or_else(|e| {
                    eprintln!("Warning: could not load config: {}", e);
                    ProviderRegistry::new()
                }));
            }
            ProviderAction::Probe {
                provider,
                model,
                try_fallbacks,
            } => {
                let db = open_db()?;
                run_provider_probe(&db, &provider, model.as_deref())?;
                if try_fallbacks {
                    let latest = db.latest_provider_probe(&provider).unwrap_or(None);
                    let first_failed = latest
                        .as_ref()
                        .map(|r| r.status == "error")
                        .unwrap_or(false);
                    if first_failed {
                        let fallbacks = get_fallback_models(&provider);
                        let mut attempted = 0;
                        let skip_model = model.as_deref().unwrap_or("");
                        for fb_model in fallbacks.iter().take(2) {
                            if fb_model == skip_model {
                                continue;
                            }
                            attempted += 1;
                            println!();
                            println!(
                                "  --- fallback attempt {}/2: model={} ---",
                                attempted, fb_model
                            );
                            if run_provider_probe(&db, &provider, Some(fb_model)).is_err() {
                                continue;
                            }
                            let fb_latest = db.latest_provider_probe(&provider).unwrap_or(None);
                            let fb_ok = fb_latest
                                .as_ref()
                                .map(|r| r.status == "success")
                                .unwrap_or(false);
                            if fb_ok {
                                println!("  fallback succeeded with model={}", fb_model);
                                break;
                            }
                            if attempted >= 2 {
                                break;
                            }
                        }
                    }
                }
            }
            ProviderAction::Health { json } => {
                let db = open_db()?;
                run_provider_health(&db, json);
            }
            ProviderAction::Recommend => {
                let db = open_db()?;
                run_provider_recommend(&db);
            }
            ProviderAction::ProbeHistory { provider } => {
                let db = open_db()?;
                run_probe_history(&db, provider.as_deref());
            }
            ProviderAction::Models { provider } => {
                let registry = load_registry()?;
                let provider_id = cortex_core::types::ProviderId::new(&provider);
                let provider = registry
                    .get_provider(&provider_id)
                    .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider))?;

                let discovered = fetch_provider_model_ids(provider, false)?.unwrap_or_default();
                println!("Provider: {}", provider.display_name);
                println!("Discovered models:");
                for model_id in &discovered {
                    println!("  {}", model_id);
                }
            }
            ProviderAction::Doctor { provider, soft } => {
                let registry = load_registry().unwrap_or_else(|e| {
                    eprintln!("Warning: could not load config: {}", e);
                    ProviderRegistry::new()
                });

                let providers: Vec<_> = if let Some(ref pid) = provider {
                    registry
                        .get_provider(&cortex_core::types::ProviderId::new(pid.clone()))
                        .into_iter()
                        .collect()
                } else {
                    registry.enabled_providers().into_iter().collect()
                };

                if providers.is_empty() {
                    println!("No providers to check.");
                    return Ok(());
                }

                let mut unhealthy = 0usize;

                for p in providers {
                    let mut provider_unhealthy = false;
                    println!("--- {} ---", p.display_name);
                    println!("  provider_id: {}", p.provider_id);

                    if p.models.is_empty() {
                        println!("  WARNING: no models configured");
                        provider_unhealthy = true;
                    }

                    println!("  class: {:?}", p.class);
                    println!("  kind: {:?}", p.kind);

                    if let Some(ref key_env) = p.api_key_env {
                        match std::env::var(key_env) {
                            Ok(_) => {
                                println!("  api_key_env {}: set", key_env);
                            }
                            Err(_) => {
                                println!("  api_key_env {}: NOT SET (auth_missing)", key_env);
                                provider_unhealthy = true;
                            }
                        }
                    } else {
                        println!("  api_key_env: none required");
                    }

                    if p.kind == cortex_core::types::ProviderKind::LocalOllama
                        && let Some(ref base_url) = p.base_url
                    {
                        println!("  local endpoint: {}", base_url);
                        match reqwest::blocking::get(format!(
                            "{}/api/tags",
                            base_url.trim_end_matches('/')
                        )) {
                            Ok(resp) if resp.status().is_success() => {
                                println!("  ollama_status: reachable");
                            }
                            Ok(resp) => {
                                println!("  ollama_status: HTTP {} (unreachable)", resp.status());
                                provider_unhealthy = true;
                            }
                            Err(e) => {
                                println!("  ollama_status: unreachable ({})", e);
                                provider_unhealthy = true;
                            }
                        }
                    }

                    let eff = registry.effective_limits(&p.provider_id);
                    if let Some(rpm) = eff.requests_per_minute {
                        println!("  rpm limit: {}", rpm);
                    }
                    if let Some(rpd) = eff.requests_per_day {
                        println!("  rpd limit: {}", rpd);
                    }
                    if let Some(ctx) = eff.context_window {
                        println!("  context_window: {}", ctx);
                    }
                    if let Some(mo) = eff.max_output_tokens {
                        println!("  max_output_tokens: {}", mo);
                    }
                    if let Some(mp) = eff.max_parallel {
                        println!("  max_parallel: {}", mp);
                    }

                    println!("  model count: {}", p.models.len());
                    for model in &p.models {
                        let ctx = model
                            .limits
                            .context_window
                            .map(|v| v.to_string())
                            .unwrap_or_else(|| "default".to_string());
                        println!("    - {} (context: {})", model.model_id, ctx);
                    }

                    if provider_unhealthy {
                        unhealthy += 1;
                    }
                }

                if unhealthy > 0 {
                    if soft {
                        eprintln!(
                            "Warning: {} provider(s) unhealthy, --soft mode continues",
                            unhealthy
                        );
                    } else {
                        anyhow::bail!("{} provider(s) unhealthy", unhealthy);
                    }
                }
            }
            ProviderAction::VerifyModels { provider, soft } => {
                let registry = load_registry()?;
                let pid = cortex_core::types::ProviderId::new(&provider);
                let p = registry
                    .get_provider(&pid)
                    .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider))?;

                println!("Provider: {}", p.display_name);
                let Some(discovered) = fetch_provider_model_ids(p, soft)? else {
                    return Ok(());
                };

                println!("Discovered models:");
                for model_id in &discovered {
                    println!("  {}", model_id);
                }

                println!("Configured models:");
                let verification = verify_configured_models(&p.models, &discovered);
                let missing_count = verification.iter().filter(|result| !result.found).count();
                for result in &verification {
                    println!(
                        "  {} {}",
                        if result.found { "OK" } else { "MISSING" },
                        result.model_id
                    );
                }

                if missing_count > 0 {
                    if soft {
                        eprintln!(
                            "Warning: {} configured model(s) not found in provider listing",
                            missing_count
                        );
                    } else {
                        anyhow::bail!(
                            "{} configured model(s) not found in provider listing",
                            missing_count
                        );
                    }
                }
            }
        },
        Commands::Partner { action } => match action {
            PartnerAction::Sync => {
                let db = open_db()?;
                let registry = runtime_registry(&db)?;
                let synced = sync_partner_profiles(&db, &registry)?;
                let cli_registry = load_cli_engine_registry()?;
                let cli_synced = sync_cli_engine_partner_profiles(&db, &cli_registry)?;

                println!("synced_partners: {}", synced + cli_synced);
                println!("provider_models: {}", synced);
                println!("cli_engines: {}", cli_synced);
            }
            PartnerAction::List => {
                let db = open_db()?;
                let store = PartnerStore::new(db.conn());
                let profiles = store.list_partner_profiles(500)?;

                if profiles.is_empty() {
                    println!("No partner profiles found");
                }

                for profile in &profiles {
                    println!("partner_id: {}", profile.partner_id);
                    println!("display_name: {}", profile.display_name);
                    println!("provider_id: {}", profile.provider_id);
                    println!(
                        "model_id: {}",
                        profile.model_id.as_deref().unwrap_or("none")
                    );
                    println!("partner_kind: {}", profile.partner_kind);
                    println!("provider_kind: {}", profile.provider_kind);
                    println!("provider_class: {}", profile.provider_class);
                    println!("enabled: {}", profile.enabled);
                    println!("supports_tools: {}", profile.supports_tools);
                    println!("recommended_roles: {}", profile.recommended_roles_json);
                    println!("avoid_roles: {}", profile.avoid_roles_json);
                    println!("---");
                }
            }
            PartnerAction::Profile { partner_id } => {
                let db = open_db()?;
                let store = PartnerStore::new(db.conn());
                let profile = store
                    .get_partner_profile(&partner_id)?
                    .ok_or_else(|| anyhow::anyhow!("partner not found: {}", partner_id))?;
                let latest_scorecard = store.latest_partner_scorecard(&partner_id)?;
                let (recommended_roles, avoid_roles) =
                    recommendation_roles(&profile, latest_scorecard.as_ref());

                println!("partner_id: {}", profile.partner_id);
                println!("display_name: {}", profile.display_name);
                println!("provider_id: {}", profile.provider_id);
                println!(
                    "model_id: {}",
                    profile.model_id.as_deref().unwrap_or("none")
                );
                println!("partner_kind: {}", profile.partner_kind);
                println!("provider_kind: {}", profile.provider_kind);
                println!("provider_class: {}", profile.provider_class);
                println!("enabled: {}", profile.enabled);
                println!("supports_tools: {}", profile.supports_tools);
                println!(
                    "model_ids: {}",
                    format_string_list(&parse_string_list(&profile.model_ids_json))
                );
                println!(
                    "recommended_roles: {}",
                    format_string_list(&recommended_roles)
                );
                println!("avoid_roles: {}", format_string_list(&avoid_roles));

                if let Some(scorecard) = latest_scorecard.as_ref() {
                    println!("latest_suite: {}", scorecard.suite_id);
                    println!("latest_overall: {:.2}", scorecard.overall_score);
                    println!("latest_source: {}", scorecard.source);
                    println!(
                        "latest_dimensions: {}",
                        format_score_dimensions(&effective_score_dimensions(scorecard))
                    );
                    if let Some(warning) = synthetic_scorecard_warning(Some(scorecard)) {
                        println!("scorecard_warning: {}", warning);
                    }
                }
            }
            PartnerAction::Scorecards { partner_id } => {
                let db = open_db()?;
                let store = PartnerStore::new(db.conn());
                let scorecards = store.list_partner_scorecards(&partner_id, 20)?;

                if scorecards.is_empty() {
                    println!("No scorecards found for {}", partner_id);
                }

                for scorecard in &scorecards {
                    let dimensions = effective_score_dimensions(scorecard);
                    println!(
                        "suite={} overall={:.2} quality={} latency={} cost={} reliability={} source={}",
                        scorecard.suite_id,
                        scorecard.overall_score,
                        scorecard
                            .quality_score
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| "n/a".to_string()),
                        scorecard
                            .latency_score
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| "n/a".to_string()),
                        scorecard
                            .cost_score
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| "n/a".to_string()),
                        scorecard
                            .reliability_score
                            .map(|value| format!("{value:.2}"))
                            .unwrap_or_else(|| "n/a".to_string()),
                        scorecard.source,
                    );
                    println!("  dimensions: {}", format_score_dimensions(&dimensions));
                    if let Some(notes) = &scorecard.notes {
                        println!("  notes: {}", notes);
                    }
                }
            }
            PartnerAction::Recommend { partner_id } => {
                let db = open_db()?;
                let store = PartnerStore::new(db.conn());
                let profile = store
                    .get_partner_profile(&partner_id)?
                    .ok_or_else(|| anyhow::anyhow!("partner not found: {}", partner_id))?;
                let latest_scorecard = store.latest_partner_scorecard(&partner_id)?;
                let (recommended_roles, avoid_roles) =
                    recommendation_roles(&profile, latest_scorecard.as_ref());

                println!("Partner: {}", profile.display_name);
                println!(
                    "Model: {}",
                    profile.model_id.as_deref().unwrap_or("unknown")
                );
                println!("Use for: {}", format_string_list(&recommended_roles));
                println!("Avoid for: {}", format_string_list(&avoid_roles));

                if let Some(scorecard) = latest_scorecard.as_ref() {
                    let dimensions = effective_score_dimensions(scorecard);
                    if let Some(warning) = synthetic_scorecard_warning(Some(scorecard)) {
                        println!("{}", warning);
                    }
                    println!(
                        "Recommendation: {} ({:.2} on {})",
                        score_recommendation_label(scorecard.overall_score),
                        scorecard.overall_score,
                        scorecard.suite_id,
                    );
                    println!(
                        "Recommendation confidence: {}",
                        recommendation_confidence(Some(scorecard))
                    );
                    println!("Dimensions: {}", format_score_dimensions(&dimensions));
                } else {
                    println!("Recommendation: needs_benchmark");
                    println!("Recommendation confidence: low");
                }
            }
            PartnerAction::BenchmarkTokens {
                scenario,
                use_tools,
                large,
                partner_workflow,
                json,
            } => {
                if partner_workflow {
                    token_bench::run_benchmark_partner_workflow(&scenario, json)?;
                } else if large {
                    token_bench::run_benchmark_large(&scenario, json)?;
                } else if use_tools {
                    token_bench::run_benchmark_with_tools(&scenario)?;
                } else {
                    token_bench::run_benchmark_tokens(&scenario)?;
                }
            }
            PartnerAction::TokenReport { json } => {
                if json {
                    token_bench::run_token_report_json()?;
                } else {
                    token_bench::run_token_report()?;
                }
            }
            PartnerAction::Run {
                text,
                mock_tools,
                tools,
                dry_run,
                provider,
                model,
                native_tools,
                json,
            } => {
                if dry_run {
                    if json {
                        anyhow::bail!("--json is only supported with --native-tools");
                    }
                    partner_workflow::run_partner_dry_run(&text)?;
                } else if native_tools {
                    let provider = provider.as_deref().unwrap_or("ollama");
                    partner_workflow::run_partner_with_tools(&text, provider, &model, true, json)?;
                } else if tools || mock_tools {
                    if json {
                        anyhow::bail!("--json is only supported with --native-tools");
                    }
                    partner_workflow::run_partner_mock_tools(&text)?;
                } else {
                    println!("Use --mock-tools, --tools, or --dry-run.");
                }
            }
            PartnerAction::ProviderParity { json } => {
                partner_workflow::run_provider_parity(json)?;
            }
            PartnerAction::ProviderQuality { json } => {
                partner_workflow::run_provider_quality(json)?;
            }
            PartnerAction::Workflow {
                use_case,
                all,
                mock_tools,
                compact,
                verbose_tools,
                json,
            } => {
                partner_workflow::run_workflow(
                    use_case.as_deref().unwrap_or("repo_summary"),
                    mock_tools,
                    all,
                    json,
                    compact,
                    verbose_tools,
                )?;
            }
            PartnerAction::Plan {
                text,
                workflow,
                json,
            } => {
                partner_workflow::run_plan(text.as_deref(), workflow.as_deref(), json)?;
            }
            PartnerAction::Budget {
                workflow,
                max_input_tokens,
                json,
            } => {
                partner_workflow::run_budget(&workflow, max_input_tokens, json)?;
            }
            PartnerAction::Route {
                workflow,
                max_input_tokens,
                json,
            } => {
                partner_workflow::run_route(&workflow, max_input_tokens, json)?;
            }
            PartnerAction::QualityMatrix { json } => {
                partner_workflow::run_quality_matrix(json)?;
            }
            PartnerAction::RecommendProvider { use_case, json } => {
                partner_workflow::run_recommend_provider(&use_case, json)?;
            }
            PartnerAction::Models { provider, json } => {
                partner_workflow::run_models_list(provider.as_deref(), json)?;
            }
            PartnerAction::AutoSelect { use_case, json } => {
                partner_workflow::run_auto_select(&use_case, json)?;
            }
            PartnerAction::HybridPlan { use_case, json } => {
                partner_workflow::run_hybrid_plan(&use_case, json)?;
            }
        },
        Commands::Context { action } => match action {
            ContextAction::Pack {
                workflow,
                max_tokens,
                project_id,
                json,
            } => context_cli::run_pack(&workflow, max_tokens, &project_id, json)?,
            ContextAction::Ingest {
                workflow,
                max_tokens,
                project_id,
                json,
            } => context_cli::run_ingest(&workflow, max_tokens, &project_id, json)?,
            ContextAction::Query {
                text,
                project_id,
                limit,
                json,
            } => context_cli::run_query(&text, &project_id, limit, json)?,
        },
        Commands::Job { action } => match action {
            JobAction::Submit {
                tool,
                input_file,
                text,
                route_policy: _,
            } => {
                let input = if let Some(ref path) = input_file {
                    std::fs::read_to_string(path).map_err(|e| {
                        anyhow::anyhow!("Failed to read input file '{}': {}", path, e)
                    })?
                } else if let Some(t) = text {
                    if t.trim().is_empty() {
                        anyhow::bail!("Input text must not be empty");
                    }
                    t
                } else {
                    anyhow::bail!("Must provide --input-file or --text");
                };

                if input.trim().is_empty() {
                    anyhow::bail!("Input must not be empty");
                }

                let db = open_db()?;
                let job_id = submit_job(&db, &tool, &input)?;

                println!("job_id: {}", job_id);
                println!("status: queued");
                println!("poll_after_ms: 500");
            }
            JobAction::Status { job_id } => {
                let db = open_db()?;
                let store = JobStore::new(db.conn());
                match store.get_job(&job_id)? {
                    Some(job) => {
                        println!("Job: {}", job.job_id);
                        println!("State: {}", job.state);
                        println!("Tool: {}", job.tool_id);
                        println!("Created: {}", job.created_at);
                        if let Some(summary) = &job.compact_summary {
                            println!("Summary: {}", summary);
                        }
                    }
                    None => {
                        anyhow::bail!("Job not found: {}", job_id);
                    }
                }
            }
            JobAction::Result { job_id } => {
                let db = open_db()?;
                let rstore = ResultStore::new(db.conn());
                match rstore.get_result_by_job_id(&job_id)? {
                    Some(result) => {
                        println!("Result ID: {}", result.result_id);
                        println!("Mode: {}", result.output_mode);
                        println!("Output: {}", result.compact_output);
                        if let Some(full) = &result.full_output {
                            println!("\nFull output:\n{}", full);
                        }
                    }
                    None => {
                        anyhow::bail!("No result found for job: {}", job_id);
                    }
                }
            }
        },
        Commands::Run {
            tool,
            text,
            input_file,
            provider_mode,
        } => {
            let input = if let Some(ref path) = input_file {
                std::fs::read_to_string(path)
                    .map_err(|e| anyhow::anyhow!("Failed to read input file '{}': {}", path, e))?
            } else if let Some(t) = text {
                if t.trim().is_empty() {
                    anyhow::bail!("Input text must not be empty");
                }
                t
            } else {
                anyhow::bail!("Must provide --text or --input-file");
            };

            if input.trim().is_empty() {
                anyhow::bail!("Input must not be empty");
            }

            let db = open_db()?;
            let registry = runtime_registry(&db)?;
            let policy = provider_execution_policy(&provider_mode)?;
            let job_id = submit_job(&db, &tool, &input)?;
            let started = Instant::now();
            let job = complete_job_sync(&db, &job_id, &registry, &policy)?;
            let latency_ms = started.elapsed().as_millis();

            let rstore = ResultStore::new(db.conn());
            match rstore.get_result_by_job_id(&job_id)? {
                Some(result) => {
                    if let Some(provider_id) = job.provider_id.as_deref() {
                        println!("Provider: {}", provider_id);
                    }
                    if let Some(model_id) = job.model_id.as_deref() {
                        println!("Model: {}", model_id);
                    }
                    println!("LatencyMs: {}", latency_ms);
                    println!("Result: {}", result.compact_output);
                }
                None => anyhow::bail!("Could not read result"),
            }
        }
        Commands::Config { action } => match action {
            ConfigAction::Validate => {
                let registry = load_registry()?;
                let cards = registry.list_provider_cards();
                println!("Config valid. {} providers loaded.", cards.len());
                for card in &cards {
                    println!(
                        "  {}: {} model(s) source={}",
                        card.provider.provider_id,
                        card.provider.models.len(),
                        card.effective_limits.source_label,
                    );
                }

                let cli_registry = load_cli_engine_registry()?;
                let cli_engines = cli_registry.list();
                let cli_enabled = cli_registry.list_enabled();
                println!(
                    "CLI engine config valid. {} engines loaded ({} enabled).",
                    cli_engines.len(),
                    cli_enabled.len()
                );
                println!(
                    "CLI engine config warnings: {}",
                    cli_registry.warnings().len()
                );
                for engine in cli_engines {
                    println!(
                        "  {}: enabled={} timeout_ms={} max_output_chars={}",
                        engine.engine_id,
                        engine.enabled,
                        engine.timeout_ms,
                        engine.max_output_chars
                    );
                }
                for warning in cli_registry.warnings() {
                    println!("  warning: {warning}");
                }
            }
        },
        Commands::CliEngine { action } => {
            let registry = load_cli_engine_registry()?;
            match action {
                CliEngineAction::List => {
                    let engines = registry.list();
                    println!("Configured CLI engines: {}", engines.len());
                    for engine in engines {
                        println!(
                            "  {} kind={:?} enabled={} executable={}",
                            engine.engine_id, engine.kind, engine.enabled, engine.executable
                        );
                    }
                }
                CliEngineAction::Doctor => {
                    let engines = registry.list();
                    println!("CLI engine doctor results: {}", engines.len());
                    for engine in engines {
                        let probe = CliProcessRunner::probe(engine);
                        println!(
                            "  {} available={} enabled={} version={} path={} safety_status={} warnings={} reason={}",
                            engine.engine_id,
                            probe.available,
                            engine.enabled,
                            probe.version.unwrap_or_else(|| "unknown".to_string()),
                            probe.path.unwrap_or_else(|| "-".to_string()),
                            probe.safety_status,
                            probe.warnings.len(),
                            probe.reason.unwrap_or_else(|| "ok".to_string()),
                        );
                    }
                }
                CliEngineAction::Probe { engine_id } => {
                    let mut found = false;
                    for engine in registry.list() {
                        if engine.engine_id == engine_id {
                            found = true;
                            let probe = CliProcessRunner::probe(engine);
                            println!("engine_id: {}", engine.engine_id);
                            println!("available: {}", probe.available);
                            println!(
                                "version: {}",
                                probe.version.unwrap_or_else(|| "unknown".to_string())
                            );
                            println!("path: {}", probe.path.unwrap_or_else(|| "-".to_string()));
                            println!("safety_status: {}", probe.safety_status);
                            println!("warnings: {}", probe.warnings.join(" | "));
                            println!("latency_ms: {}", probe.latency_ms);
                            println!(
                                "reason: {}",
                                probe.reason.unwrap_or_else(|| "ok".to_string())
                            );
                            break;
                        }
                    }
                    if !found {
                        println!("engine_id: {}", engine_id);
                        println!("available: false");
                        println!("version: unknown");
                        println!("path: -");
                        println!("safety_status: unavailable");
                        println!("warnings: ");
                        println!("latency_ms: 0");
                        println!("reason: not configured");
                    }
                }
                CliEngineAction::Validate {
                    engine_id,
                    prompt,
                    text,
                    input_file,
                    project_root,
                    timeout_ms,
                } => {
                    let engine = registry
                        .list()
                        .into_iter()
                        .find(|engine| engine.engine_id == engine_id)
                        .ok_or_else(|| anyhow::anyhow!("unknown cli engine: {engine_id}"))?;

                    let prompt_override = if text.is_some() || input_file.is_some() {
                        Some(build_cli_prompt(text, input_file)?)
                    } else {
                        None
                    };

                    let db = open_db()?;
                    let status = validate_cli_engine_with_persistence(
                        &db,
                        engine,
                        prompt,
                        project_root,
                        timeout_ms,
                        prompt_override,
                    )?;

                    println!("engine_id: {}", status.engine_id);
                    println!(
                        "validation_level: {}",
                        validation_level_label(status.validation_level)
                    );
                    println!("executable_available: {}", status.executable_available);
                    println!(
                        "version: {}",
                        status.version.unwrap_or_else(|| "unknown".to_string())
                    );
                    println!(
                        "probe_status: {}",
                        validation_probe_status_label(status.version_probe_status)
                    );
                    println!(
                        "prompt_status: {}",
                        validation_prompt_status_label(status.prompt_smoke_status)
                    );
                    println!(
                        "mutation_guard_status: {}",
                        validation_mutation_status_label(status.mutation_guard_status)
                    );
                    println!("warnings: {}", status.warnings.join(" | "));
                }
                CliEngineAction::ValidationReport { engine_id, limit } => {
                    let db = open_db()?;
                    let store = CliEngineValidationStore::new(db.conn());

                    if let Some(engine_id) = engine_id {
                        println!("engine_id: {engine_id}");
                        match store.latest_cli_engine_validation(&engine_id)? {
                            Some(row) => {
                                println!("validation_id: {}", row.validation_id);
                                println!("validation_level: {}", row.validation_level);
                                println!("probe_status: {}", row.probe_status);
                                println!("prompt_status: {}", row.prompt_status);
                                println!("mutation_guard_status: {}", row.mutation_guard_status);
                                println!("executable_available: {}", row.executable_available);
                                println!(
                                    "version: {}",
                                    row.version.unwrap_or_else(|| "unknown".to_string())
                                );
                                println!("latency_ms: {}", row.latency_ms);
                                println!("created_at: {}", row.created_at);
                            }
                            None => {
                                println!("validation: none");
                            }
                        }
                    } else {
                        let rows = store.list_cli_engine_validations(limit as i64)?;
                        println!("validation_rows: {}", rows.len());
                        for row in rows {
                            println!(
                                "  {} level={} probe={} prompt={} mutation={} created_at={}",
                                row.engine_id,
                                row.validation_level,
                                row.probe_status,
                                row.prompt_status,
                                row.mutation_guard_status,
                                row.created_at
                            );
                        }
                    }
                }
                CliEngineAction::Run {
                    engine_id,
                    text,
                    input_file,
                    project_root,
                    timeout_ms,
                } => {
                    let prompt = build_cli_prompt(text, input_file)?;
                    let engine = registry
                        .list()
                        .into_iter()
                        .find(|engine| engine.engine_id == engine_id)
                        .ok_or_else(|| anyhow::anyhow!("unknown cli engine: {engine_id}"))?;

                    let db = open_db()?;
                    let response =
                        run_cli_engine_with_audit(&db, engine, &prompt, project_root, timeout_ms)?;

                    println!("engine_id: {}", response.engine_id);
                    println!("status: {}", cli_engine_status_label(response.status));
                    println!(
                        "output_hash: {}",
                        response.output_hash.as_deref().unwrap_or("none")
                    );
                    println!("output_preview: {}", response.output_preview);
                    println!("stderr_preview: {}", response.stderr_preview);
                    println!("latency_ms: {}", response.latency_ms);
                    println!("exit_code: {}", response.exit_code.unwrap_or(-1));

                    if response.status != CliEngineResponseStatus::Ok {
                        anyhow::bail!(
                            "cli engine run failed with status {}",
                            cli_engine_status_label(response.status)
                        );
                    }
                }
            }
        }
        Commands::Worker { action } => {
            let db = open_db()?;
            match action {
                WorkerAction::Tick { max, provider_mode } => {
                    let registry = runtime_registry(&db)?;
                    let policy = provider_execution_policy(&provider_mode)?;
                    let scheduler = WorkerScheduler::new(
                        SchedulerConfig {
                            queue_capacity: max.max(1),
                            max_active_jobs: 1,
                            max_jobs_per_project: 1,
                            ..SchedulerConfig::default()
                        },
                        db,
                        registry,
                        policy.clone(),
                    )?;
                    scheduler.enqueue_pending(max)?;
                    let report = scheduler.run_until_idle(max.max(1));
                    print_worker_report(&report);
                    if matches!(policy.mode, ProviderExecutionMode::RealOnly) && report.failed > 0 {
                        anyhow::bail!("worker tick failed for {} job(s)", report.failed);
                    }
                }
                WorkerAction::Drain {
                    batch_size,
                    max_iterations,
                    provider_mode,
                } => {
                    let registry = runtime_registry(&db)?;
                    let policy = provider_execution_policy(&provider_mode)?;
                    let scheduler = WorkerScheduler::new(
                        SchedulerConfig {
                            queue_capacity: batch_size.max(1),
                            max_active_jobs: 1,
                            max_jobs_per_project: 1,
                            ..SchedulerConfig::default()
                        },
                        db,
                        registry,
                        policy.clone(),
                    )?;
                    let mut total = SchedulerReport::default();
                    for _ in 0..max_iterations {
                        let seeded = scheduler.enqueue_pending(batch_size)?;
                        let report = scheduler.run_until_idle(batch_size.max(1));
                        let idle = report.recovered == 0
                            && report.completed == 0
                            && report.skipped == 0
                            && report.failed == 0
                            && seeded == 0;
                        accumulate_worker_report(&mut total, report);
                        if idle {
                            break;
                        }
                    }
                    print_worker_report(&total);
                    if matches!(policy.mode, ProviderExecutionMode::RealOnly) && total.failed > 0 {
                        anyhow::bail!("worker drain failed for {} job(s)", total.failed);
                    }
                }
                WorkerAction::Recover { provider_mode } => {
                    let registry = runtime_registry(&db)?;
                    let policy = provider_execution_policy(&provider_mode)?;
                    let scheduler = WorkerScheduler::new(
                        SchedulerConfig::default(),
                        db,
                        registry,
                        policy.clone(),
                    )?;
                    scheduler.enqueue_pending(100)?;
                    let report = scheduler.run_until_idle(100);
                    print_worker_report(&report);
                    if matches!(policy.mode, ProviderExecutionMode::RealOnly) && report.failed > 0 {
                        anyhow::bail!("worker recover failed for {} job(s)", report.failed);
                    }
                }
            }
        }
        Commands::Arena { action } => arena_cli::handle_action(action)?,
        Commands::Matchmaker { action } => match action {
            MatchmakerAction::Rank {
                role,
                max,
                budget,
                privacy,
            } => {
                let db = open_db()?;
                let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
                let selected_role = parse_matchmaker_role(&role)?;
                let budget_mode = parse_budget_mode(&budget)?;
                let privacy_mode = parse_privacy_mode(&privacy)?;
                ensure_matchmaker_profiles(&profiles)?;

                let request = MatchmakerRequest {
                    task_id: "cli-rank".to_string(),
                    project_id: "cli".to_string(),
                    prompt_preview: format!("role={role}"),
                    role_hint: Some(selected_role.clone()),
                    complexity_hint: Some(TaskComplexity::Simple),
                    max_partners: max.max(1),
                    budget_mode,
                    privacy_mode,
                    required_capabilities: vec![],
                    forbidden_capabilities: vec![],
                };

                let result = score_matchmaker_request(
                    &format!("mm-{}", uuid::Uuid::new_v4()),
                    &request,
                    &profiles,
                    &scorecards,
                );

                println!("request_id: {}", result.request_id);
                println!("selected_role: {:?}", result.selected_role);
                println!(
                    "recommended_partner: {}",
                    result.recommended_partner_id.as_deref().unwrap_or("none")
                );
                println!(
                    "fallbacks: {}",
                    if result.fallback_partner_ids.is_empty() {
                        "-".to_string()
                    } else {
                        result.fallback_partner_ids.join(",")
                    }
                );
                if !result.warnings.is_empty() {
                    println!("warnings: {}", result.warnings.join("|"));
                }

                for (idx, rank) in result.ranked_partners.iter().take(max.max(1)).enumerate() {
                    println!(
                        "rank.{} partner={} score={:.3} confidence={:.2} reasons={} warnings={}",
                        idx + 1,
                        rank.partner_id,
                        rank.score,
                        rank.confidence,
                        list_or_dash(&rank.reasons),
                        list_or_dash(&rank.warnings),
                    );
                }
            }
            MatchmakerAction::Suggest {
                task,
                task_file,
                role,
                max,
                budget,
                privacy,
            } => {
                let task_text = match (task, task_file) {
                    (Some(_), Some(_)) => {
                        anyhow::bail!("use either --task or --task-file, not both")
                    }
                    (Some(task_text), None) => task_text,
                    (None, Some(path)) => std::fs::read_to_string(&path).map_err(|error| {
                        anyhow::anyhow!("failed to read task file '{}': {}", path, error)
                    })?,
                    (None, None) => anyhow::bail!("provide --task or --task-file"),
                };
                if task_text.trim().is_empty() {
                    anyhow::bail!("task input must not be empty");
                }

                let role_hint = role.as_deref().map(parse_matchmaker_role).transpose()?;
                let classification = classify_task(
                    &task_text,
                    role_hint.as_ref().map(|parsed| match parsed {
                        MatchmakerRole::AnswerSimple => "answer_simple",
                        MatchmakerRole::SummarizeLogs => "summarize_logs",
                        MatchmakerRole::ExtractErrors => "extract_errors",
                        MatchmakerRole::RankFiles => "rank_files",
                        MatchmakerRole::ReviewDiff => "review_diff",
                        MatchmakerRole::CompressContext => "compress_context",
                        MatchmakerRole::SafetyCheck => "safety_check",
                        MatchmakerRole::SchemaRepair => "schema_repair",
                        MatchmakerRole::Unknown => "unknown",
                    }),
                );

                let db = open_db()?;
                let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
                ensure_matchmaker_profiles(&profiles)?;

                let request = MatchmakerRequest {
                    task_id: "cli-suggest".to_string(),
                    project_id: "cli".to_string(),
                    prompt_preview: task_text.chars().take(240).collect(),
                    role_hint: Some(classification.role.clone()),
                    complexity_hint: Some(classification.complexity.clone()),
                    max_partners: max.max(1),
                    budget_mode: parse_budget_mode(&budget)?,
                    privacy_mode: parse_privacy_mode(&privacy)?,
                    required_capabilities: vec![],
                    forbidden_capabilities: vec![],
                };

                let result = score_matchmaker_request(
                    &format!("mm-{}", uuid::Uuid::new_v4()),
                    &request,
                    &profiles,
                    &scorecards,
                );

                println!("request_id: {}", result.request_id);
                println!("selected_role: {:?}", classification.role);
                println!("complexity: {:?}", classification.complexity);
                println!("classifier_confidence: {:.2}", classification.confidence);
                println!(
                    "classifier_signals: {}",
                    list_or_dash(&classification.signals)
                );
                println!(
                    "recommended_partner: {}",
                    result.recommended_partner_id.as_deref().unwrap_or("none")
                );
                if !result.fallback_partner_ids.is_empty() {
                    println!("fallbacks: {}", result.fallback_partner_ids.join(","));
                }
                if !result.warnings.is_empty() {
                    println!("warnings: {}", result.warnings.join("|"));
                }

                for (idx, rank) in result.ranked_partners.iter().take(max.max(1)).enumerate() {
                    println!(
                        "rank.{} partner={} score={:.3} confidence={:.2} reasons={} warnings={}",
                        idx + 1,
                        rank.partner_id,
                        rank.score,
                        rank.confidence,
                        list_or_dash(&rank.reasons),
                        list_or_dash(&rank.warnings),
                    );
                }
            }
            MatchmakerAction::Explain {
                partner_id,
                role,
                budget,
                privacy,
            } => {
                let db = open_db()?;
                let (profiles, scorecards) = load_matchmaker_inputs(&db)?;
                ensure_matchmaker_profiles(&profiles)?;
                let selected_role = parse_matchmaker_role(&role)?;
                let request = MatchmakerRequest {
                    task_id: "cli-explain".to_string(),
                    project_id: "cli".to_string(),
                    prompt_preview: format!("explain partner={partner_id} role={role}"),
                    role_hint: Some(selected_role.clone()),
                    complexity_hint: Some(TaskComplexity::Simple),
                    max_partners: profiles.len().max(1),
                    budget_mode: parse_budget_mode(&budget)?,
                    privacy_mode: parse_privacy_mode(&privacy)?,
                    required_capabilities: vec![],
                    forbidden_capabilities: vec![],
                };
                let result = score_matchmaker_request(
                    &format!("mm-{}", uuid::Uuid::new_v4()),
                    &request,
                    &profiles,
                    &scorecards,
                );

                let rank = result
                    .ranked_partners
                    .iter()
                    .find(|rank| rank.partner_id == partner_id)
                    .ok_or_else(|| {
                        anyhow::anyhow!("partner not found in ranked results: {}", partner_id)
                    })?;

                println!("partner: {}", rank.partner_id);
                println!("role: {:?}", rank.role);
                println!("score: {:.3}", rank.score);
                println!("confidence: {:.2}", rank.confidence);
                println!("reasons: {}", list_or_dash(&rank.reasons));
                println!("warnings: {}", list_or_dash(&rank.warnings));
                println!(
                    "source_scorecard_id: {}",
                    rank.source_scorecard_id
                        .map(|id| id.to_string())
                        .unwrap_or_else(|| "none".to_string())
                );
                println!(
                    "source_suite_id: {}",
                    rank.source_suite_id.as_deref().unwrap_or("none")
                );
            }
        },
        Commands::Council { action } => match action {
            CouncilAction::DryRun {
                task,
                task_file,
                role,
                max_partners,
                budget,
                privacy,
                no_persist,
            } => {
                let task_text = match (task, task_file) {
                    (Some(_), Some(_)) => {
                        anyhow::bail!("use either --task or --task-file, not both")
                    }
                    (Some(task_text), None) => task_text,
                    (None, Some(path)) => std::fs::read_to_string(&path).map_err(|error| {
                        anyhow::anyhow!("failed to read task file '{}': {}", path, error)
                    })?,
                    (None, None) => anyhow::bail!("provide --task or --task-file"),
                };
                if task_text.trim().is_empty() {
                    anyhow::bail!("task input must not be empty");
                }

                let budget_mode = parse_budget_mode(&budget)?;
                let privacy_mode = parse_privacy_mode(&privacy)?;
                let db = open_db()?;
                let (mut report, plan) = build_council_dry_run_report(
                    &db,
                    &task_text,
                    role.as_deref(),
                    max_partners,
                    budget_mode,
                    privacy_mode,
                )?;
                if !no_persist {
                    persist_council_plan(&db, &report, &plan, &task_text)?;
                    report.persisted = true;
                }
                for line in report.render_lines() {
                    println!("{}", line);
                }
            }
            CouncilAction::List { project, limit } => {
                let db = open_db()?;
                let council = CouncilStore::new(db.conn());
                let plans = council.list_plans(project.as_deref(), limit.min(100))?;
                if plans.is_empty() {
                    println!("no council plans found");
                } else {
                    for plan in &plans {
                        println!(
                            "plan_id: {}  status: {}  role: {}  complexity: {}  budget: {}  created_at: {}",
                            plan.plan_id,
                            plan.status,
                            plan.role,
                            plan.complexity,
                            plan.budget_mode,
                            plan.created_at
                        );
                    }
                }
            }
            CouncilAction::Status { plan_id } => {
                let db = open_db()?;
                let council = CouncilStore::new(db.conn());
                let plan = council
                    .get_plan(&plan_id)?
                    .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
                let assignments = council.list_assignments(&plan_id)?;
                let synthesis = council.latest_synthesis(&plan_id)?;
                println!("plan_id: {}", plan.plan_id);
                println!("status: {}", plan.status);
                println!("dry_run: {}", plan.dry_run);
                println!("execution_mode: {}", plan.execution_mode);
                println!("role: {}", plan.role);
                println!("complexity: {}", plan.complexity);
                println!("assignments_total: {}", assignments.len());
                let planned = assignments.iter().filter(|a| a.status == "planned").count();
                let running = assignments.iter().filter(|a| a.status == "running").count();
                let done = assignments.iter().filter(|a| a.status == "done").count();
                let failed = assignments.iter().filter(|a| a.status == "failed").count();
                println!("assignments_planned: {planned}");
                println!("assignments_running: {running}");
                println!("assignments_done: {done}");
                println!("assignments_failed: {failed}");
                if let Some(syn) = synthesis {
                    println!("synthesis_status: {}", syn.status);
                    println!("synthesis_confidence: {:.3}", syn.confidence.unwrap_or(0.0));
                    println!("synthesis_needs_frontier: {}", syn.needs_frontier);
                } else {
                    println!("synthesis_status: none");
                }
                println!("created_at: {}", plan.created_at);
                println!("updated_at: {}", plan.updated_at);
            }
            CouncilAction::Report { plan_id } => {
                let db = open_db()?;
                let report = render_council_report(&db, &plan_id)?;
                println!("{}", report);
            }
            CouncilAction::Assignments { plan_id } => {
                let db = open_db()?;
                let council = CouncilStore::new(db.conn());
                let _plan = council
                    .get_plan(&plan_id)?
                    .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
                let assignments = council.list_assignments(&plan_id)?;
                if assignments.is_empty() {
                    println!("no assignments found for plan {plan_id}");
                } else {
                    for asgn in &assignments {
                        println!(
                            "assignment_id: {}  role: {}  partner: {}  status: {}  job_id: {}",
                            asgn.assignment_id,
                            asgn.role,
                            asgn.partner_id,
                            asgn.status,
                            asgn.job_id.as_deref().unwrap_or("none")
                        );
                    }
                }
            }
            CouncilAction::Execute {
                plan_id,
                execute,
                allow_read_tools,
                allowed_tools,
                max_tool_calls,
                simulate_tools,
                project_root,
            } => {
                let db = open_db()?;
                if simulate_tools && !allow_read_tools {
                    anyhow::bail!("--simulate-tools requires --allow-read-tools");
                }
                let allowed_tools = resolve_allowed_read_tools(allow_read_tools, &allowed_tools)?;
                let queued = execute_council_plan(
                    &db,
                    &plan_id,
                    execute,
                    "council assignment queued via execute command",
                    &allowed_tools,
                    max_tool_calls,
                    simulate_tools,
                    project_root.as_deref(),
                )?;
                println!("plan_id: {plan_id}");
                println!("plan_status: running");
                println!("assignments_queued: {queued}");
                println!("allowed_read_tools: {}", allowed_tools.len());
                println!("max_tool_calls: {max_tool_calls}");
                println!("simulate_tools: {simulate_tools}");
            }
            CouncilAction::Collect { plan_id } => {
                let db = open_db()?;
                let summary = collect_council_outputs(&db, &plan_id)?;
                println!("plan_id: {plan_id}");
                println!("plan_status: {}", summary.plan_status());
                println!("collected: {}", summary.collected);
                println!("pending: {}", summary.pending);
                println!("failed: {}", summary.failed);
            }
            CouncilAction::Synthesize { plan_id } => {
                let db = open_db()?;
                let summary = synthesize_council_plan(&db, &plan_id)?;
                println!("synthesis_id: {}", summary.synthesis_id);
                println!("plan_status: {}", summary.plan_status);
                println!("confidence: {:.3}", summary.confidence);
                println!("needs_frontier: {}", summary.needs_frontier);
                println!("contributors: {}", summary.contributors_json);
            }
            CouncilAction::Run {
                task,
                task_file,
                execute,
                allow_read_tools,
                allowed_tools,
                max_tool_calls,
                simulate_tools,
                project_root,
                wait,
                provider_mode,
                max_partners,
                budget,
                privacy,
                role,
                project: _project,
            } => {
                let task_text = match (task, task_file) {
                    (Some(_), Some(_)) => {
                        anyhow::bail!("use either --task or --task-file, not both")
                    }
                    (Some(text), None) => text,
                    (None, Some(path)) => std::fs::read_to_string(&path).map_err(|error| {
                        anyhow::anyhow!("failed to read task file '{}': {}", path, error)
                    })?,
                    (None, None) => anyhow::bail!("provide --task or --task-file"),
                };
                if task_text.trim().is_empty() {
                    anyhow::bail!("task input must not be empty");
                }

                let budget_mode = parse_budget_mode(&budget)?;
                let privacy_mode = parse_privacy_mode(&privacy)?;
                let db = open_db()?;
                let (mut report, plan) = build_council_dry_run_report(
                    &db,
                    &task_text,
                    role.as_deref(),
                    max_partners,
                    budget_mode,
                    privacy_mode,
                )?;
                persist_council_plan(&db, &report, &plan, &task_text)?;
                report.persisted = true;
                for line in report.render_lines() {
                    println!("{}", line);
                }

                if !execute {
                    println!("council_run_mode: dry_run");
                    println!("waited: false");
                    println!("assignments_queued: 0");
                    println!("collected: 0");
                    println!("plan_status: planned");
                    println!("needs_frontier: false");
                    println!("hint: add --execute to submit worker jobs");
                } else {
                    if simulate_tools && !allow_read_tools {
                        anyhow::bail!("--simulate-tools requires --allow-read-tools");
                    }
                    let allowed_tools =
                        resolve_allowed_read_tools(allow_read_tools, &allowed_tools)?;
                    let queued = execute_council_plan(
                        &db,
                        &report.plan_id,
                        true,
                        "council assignment queued via run command",
                        &allowed_tools,
                        max_tool_calls,
                        simulate_tools,
                        project_root.as_deref(),
                    )?;
                    if !wait {
                        println!("council_run_mode: execute");
                        println!("assignments_queued: {queued}");
                        println!("allowed_read_tools: {}", allowed_tools.len());
                        println!("max_tool_calls: {max_tool_calls}");
                        println!("simulate_tools: {simulate_tools}");
                        println!("waited: false");
                        println!("collected: 0");
                        println!("plan_status: running");
                        println!("needs_frontier: false");
                        println!(
                            "hint: run `worker drain --provider-mode {}` then `council collect {}`",
                            provider_mode, report.plan_id
                        );
                    } else {
                        let drain_report = drain_workers_with_mode(&provider_mode)?;
                        let collected = collect_council_outputs(&db, &report.plan_id)?;
                        let synthesis = synthesize_council_plan(&db, &report.plan_id)?;
                        println!("council_run_mode: execute_wait");
                        println!("assignments_queued: {queued}");
                        println!("allowed_read_tools: {}", allowed_tools.len());
                        println!("max_tool_calls: {max_tool_calls}");
                        println!("simulate_tools: {simulate_tools}");
                        println!("waited: true");
                        println!("drain_completed: {}", drain_report.completed);
                        println!("collected: {}", collected.collected);
                        println!("synthesis_id: {}", synthesis.synthesis_id);
                        println!("plan_status: {}", synthesis.plan_status);
                        println!("needs_frontier: {}", synthesis.needs_frontier);
                    }
                }
            }
        },
        Commands::Dashboard { action } => match action {
            DashboardAction::Serve {
                host,
                port,
                allow_lan,
            } => {
                let db_path = data_dir().join("cortex.db");
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?;
                runtime.block_on(dashboard_api::serve_dashboard(
                    db_path, host, port, allow_lan,
                ))?;
            }
            DashboardAction::Routes => {
                for route in dashboard_api::route_lines() {
                    println!("{} {}", route.method, route.path);
                }
            }
        },
        Commands::Alpha { action } => match action {
            AlphaAction::Status => {
                let db_ok = open_db().is_ok();
                let config_ok = load_registry().is_ok();
                let db_path = data_dir().join("cortex.db");
                println!("alpha_status: ok");
                println!("db_path: {}", db_path.display());
                println!("db_accessible: {}", db_ok);
                println!("config_loaded: {}", config_ok);
                println!("execution_mode: mock_only");
                println!("real_provider_execution: not_implemented");
                println!("cli_prompt_execution: not_implemented");
                println!("prompt_execution: false");
                println!("dashboard_url: http://127.0.0.1:8787");
                println!("version: {}", env!("CARGO_PKG_VERSION"));
            }
            AlphaAction::Doctor => {
                let mut errors: Vec<String> = Vec::new();
                let db_ok = open_db().is_ok();
                let config_ok = load_registry().is_ok();
                if !db_ok {
                    errors.push("db: not accessible".to_string());
                }
                if !config_ok {
                    errors.push("config: failed to load".to_string());
                }
                println!("doctor_checks:");
                println!("  db: {}", if db_ok { "ok" } else { "error" });
                println!("  config: {}", if config_ok { "ok" } else { "error" });
                println!("  execution_mode: mock_only (safe)");
                println!("  real_providers: not_enabled");
                println!("  cli_prompt_exec: not_enabled");
                println!("  secrets_in_db: none_stored");
                if errors.is_empty() {
                    println!("doctor_result: ok");
                } else {
                    for err in &errors {
                        eprintln!("error: {}", err);
                    }
                    std::process::exit(1);
                }
            }
            AlphaAction::DemoPlan { mock_execute } => {
                println!("alpha_demo_plan:");
                println!("  step 1: cortex alpha status");
                println!("  step 2: cortex alpha seed-demo-data");
                println!("  step 3: open http://127.0.0.1:8787 in browser");
                println!("  step 4: click Preview Plan in Matchmaker");
                println!("  step 5: click Create Plan (dry-run, mock only)");
                println!("  step 6: click Execute Mock (no real provider calls)");
                println!("execution_mode: mock_only");
                println!("prompt_execution: false");
                if mock_execute {
                    let db = open_db()?;
                    let store = cortex_storage::db::MixedModePlanStore::new(db.conn());
                    let plans = store.list_mixed_mode_plans("alpha_demo", 5)?;
                    if let Some(plan) = plans.first() {
                        println!("mock_execute: dry-run summary only");
                        println!("demo_plans_found: {}", plans.len());
                        println!("latest_plan_id: {}", plan.plan_id);
                        println!("latest_plan_status: {}", plan.status);
                        println!("note: no real provider calls or CLI prompt calls were made");
                    } else {
                        println!("mock_execute: skipped");
                        println!("demo_plans_found: 0");
                        println!("next_step: create a mock plan in the dashboard, then retry");
                        println!("note: no real provider calls or CLI prompt calls were made");
                    }
                }
            }
            AlphaAction::OpenDashboard { open } => {
                let url = format!(
                    "http://{}:{}",
                    dashboard_api::DEFAULT_DASHBOARD_HOST,
                    dashboard_api::DEFAULT_DASHBOARD_PORT
                );
                println!("dashboard_url: {}", url);
                println!("execution_mode: mock_only");
                println!("real_provider_execution: not_implemented");
                println!("cli_prompt_execution: not_implemented");
                println!("demo_data: synthetic_dev (not benchmark evidence)");
                if open {
                    #[cfg(target_os = "macos")]
                    let _ = std::process::Command::new("open").arg(&url).status();
                    #[cfg(target_os = "linux")]
                    let _ = std::process::Command::new("xdg-open").arg(&url).status();
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", &url])
                        .status();
                } else {
                    println!("tip: pass --open to launch this URL in your browser");
                }
            }
            AlphaAction::SeedDemoData => {
                let db = open_db()?;
                let seeded = seed_alpha_demo_data(&db)?;
                println!("demo_data_seeded: {}", seeded);
                println!("source: synthetic_dev");
                println!("not_real_benchmark: true");
                println!("idempotent: true");
            }
            AlphaAction::ClearDemoData => {
                let db = open_db()?;
                let cleared = clear_alpha_demo_data(&db)?;
                println!("demo_data_cleared: {}", cleared);
                println!("source_filter: synthetic_dev");
            }
            AlphaAction::Report { json, markdown } => {
                let db = open_db()?;
                let report = build_alpha_report(&db)?;
                if json || !markdown {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
                if markdown {
                    println!("{}", render_alpha_report_markdown(&report));
                }
            }
            AlphaAction::Guide => {
                println!("alpha_guide:");
                println!("  status: cortex alpha status");
                println!("  doctor: cortex alpha doctor");
                println!("  dashboard: cortex dashboard serve");
                println!("  demo_flow: cortex alpha demo-plan --mock-execute");
                println!("  report_json: cortex alpha report --json");
                println!("  report_markdown: cortex alpha report --markdown");
                println!("  routes: cortex dashboard routes | rg '/api/alpha/'");
                println!("mode: mock_only");
            }
        },
        Commands::Exec { action } => match action {
            ExecAction::Real {
                text,
                provider,
                model,
                auto,
                allow_fallback,
                json,
            } => {
                let db = open_db()?;
                exec::run_real_exec(
                    &db,
                    &text,
                    provider.as_deref(),
                    model.as_deref(),
                    auto,
                    allow_fallback,
                    json,
                )?;
            }
            ExecAction::DryRun {
                text,
                provider,
                model,
                auto,
                json,
            } => {
                let db = open_db()?;
                exec::run_dry_run(
                    &db,
                    &text,
                    provider.as_deref(),
                    model.as_deref(),
                    auto,
                    json,
                )?;
            }
            ExecAction::History { json } => {
                let db = open_db()?;
                exec::run_exec_history(&db, json);
            }
            ExecAction::Status { request_id } => {
                let db = open_db()?;
                exec::run_exec_status(&db, &request_id)?;
            }
            ExecAction::Attempts { request_id } => {
                let db = open_db()?;
                exec::run_exec_attempts(&db, &request_id)?;
            }
            ExecAction::Budget => {
                let db = open_db()?;
                exec::run_exec_budget(&db);
            }
            ExecAction::Policy => {
                exec::run_exec_policy();
            }
            ExecAction::Report { json, markdown } => {
                let db = open_db()?;
                exec::run_exec_report(&db, json, markdown);
            }
            ExecAction::Reliability { provider } => {
                exec::run_exec_reliability(provider.as_deref());
            }
        },
        Commands::Data { action } => match action {
            DataAction::Status { json } => data::run_data_status(json)?,
            DataAction::Export { output } => data::run_data_export(&output)?,
            DataAction::Backup { output } => data::run_data_backup(output.as_deref())?,
            DataAction::Backups => data::run_data_backups()?,
            DataAction::Restore { from } => data::run_data_restore_dry_run(&from)?,
            DataAction::ResetDemo => data::run_data_reset_demo()?,
            DataAction::ResetAll { dry_run, confirm } => {
                data::run_data_reset_all(dry_run, confirm.as_deref())?
            }
        },
        Commands::Tools { action } => match action {
            ToolAction::List => {
                let tools = local_readonly_tools();
                for tool in tools {
                    println!("tool_id: {}", tool.tool_id);
                    println!("description: {}", tool.description);
                    println!("input_schema: {}", tool.input_schema);
                    println!("output_schema: {}", tool.output_schema);
                    println!("safety_class: {:?}", tool.safety_class);
                    println!("---");
                }
            }
            ToolAction::Inspect { tool_id } => {
                let tool = local_readonly_tools()
                    .into_iter()
                    .find(|tool| tool.tool_id == tool_id)
                    .ok_or_else(|| anyhow::anyhow!("unknown tool id: {tool_id}"))?;
                println!("tool_id: {}", tool.tool_id);
                println!("description: {}", tool.description);
                println!("input_schema: {}", tool.input_schema);
                println!("output_schema: {}", tool.output_schema);
                println!("safety_class: {:?}", tool.safety_class);
            }
            ToolAction::Run {
                tool_id,
                project_root,
                args_json,
                max_output_chars,
            } => {
                let args_json: serde_json::Value = serde_json::from_str(&args_json)
                    .map_err(|error| anyhow::anyhow!("invalid --args-json payload: {error}"))?;
                let args_hash = hash_input(&args_json.to_string());

                let request = ToolRequest {
                    request_id: uuid::Uuid::new_v4().to_string(),
                    tool_id: ToolId(tool_id),
                    project_id: "cli-local".to_string(),
                    project_root: ProjectRoot(project_root),
                    caller: "cli.tools.run".to_string(),
                    args_json,
                    max_output_chars,
                };
                let result =
                    execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default())?;

                let db = open_db()?;
                let invocations = ToolInvocationStore::new(db.conn());
                let policy = if result.policy_decision.allowed {
                    format!("allowed:{}", result.policy_decision.reason)
                } else {
                    format!("denied:{}", result.policy_decision.reason)
                };
                let status = match result.status {
                    cortex_core::tool_broker::ToolExecutionStatus::Ok => "ok",
                    cortex_core::tool_broker::ToolExecutionStatus::Denied => "denied",
                    cortex_core::tool_broker::ToolExecutionStatus::Error => "error",
                };
                invocations.insert_invocation(
                    &uuid::Uuid::new_v4().to_string(),
                    &request.project_id,
                    &request.tool_id.0,
                    &request.caller,
                    status,
                    Some(&args_hash),
                    result.output_hash.as_deref(),
                    Some(&result.output_preview),
                    &policy,
                    result.latency_ms as i64,
                    "{}",
                )?;

                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            ToolAction::Audit { project_id, limit } => {
                let db = open_db()?;
                let store = ToolInvocationStore::new(db.conn());
                let rows = if let Some(project_id) = project_id {
                    store.list_by_project(&project_id, limit.min(200) as i64)?
                } else {
                    store.list_recent(limit.min(200) as i64)?
                };
                if rows.is_empty() {
                    println!("no tool invocation entries found");
                } else {
                    for row in rows {
                        println!("invocation_id: {}", row.invocation_id);
                        println!("project_id: {}", row.project_id);
                        println!("tool_id: {}", row.tool_id);
                        println!("caller: {}", row.caller);
                        println!("status: {}", row.status);
                        println!("policy_decision: {}", row.policy_decision);
                        println!(
                            "input_hash: {}",
                            row.input_hash.as_deref().unwrap_or("none")
                        );
                        println!("latency_ms: {}", row.latency_ms);
                        println!(
                            "output_hash: {}",
                            row.output_hash.as_deref().unwrap_or("none")
                        );
                        println!(
                            "output_preview: {}",
                            row.output_preview.as_deref().unwrap_or("none")
                        );
                        println!("metadata_json: {}", row.metadata_json);
                        println!("created_at: {}", row.created_at);
                        println!("---");
                    }
                }
            }
            ToolAction::Catalog => {
                let tools = dynamic_tools::list_tools();
                println!("=== Dynamic Tools ===");
                for t in &tools {
                    println!(
                        "  {} | {} | {} | {} | default={} | project_root={}",
                        t.tool_id,
                        t.category,
                        t.safety_level,
                        t.display_name,
                        t.enabled_by_default,
                        t.requires_project_root
                    );
                }
            }
            ToolAction::DynamicRun {
                tool_id,
                json_args,
                compact,
                raw,
                json,
            } => {
                let db = open_db()?;
                let args: serde_json::Value =
                    serde_json::from_str(&json_args).unwrap_or(serde_json::json!({}));
                let result = dynamic_tools::execute_tool(&tool_id, &args)?;
                let compact_json = serde_json::to_string(&result.compact)?;
                let audit_preview = serde_json::json!({
                    "summary": &result.compact.summary,
                    "kind": result.compact.kind,
                    "status": &result.compact.status,
                    "item_count": result.compact.item_count,
                    "omitted_count": result.compact.omitted_count,
                    "token_estimate": result.compact.token_estimate,
                    "truncated": result.compact.truncated,
                    "resource_ref": &result.compact.resource_ref,
                    "raw_output_stored": result.compact.safety.raw_output_stored,
                })
                .to_string();
                let invocation_id = uuid::Uuid::new_v4().to_string();
                let snapshot_uri = compact_snapshot_uri(&invocation_id);
                let _ = db.insert_dynamic_tool_invocation(
                    &invocation_id,
                    &tool_id,
                    &result.status,
                    "cli",
                    Some(&hash_input(&json_args)),
                    Some(&json_args.chars().take(240).collect::<String>()),
                    Some(&hash_input(&compact_json)),
                    Some(&audit_preview),
                    Some((json_args.len() as i64 / 4).max(1)),
                    Some(result.compact.token_estimate as i64),
                    Some(result.duration_ms as i64),
                    result.truncated,
                    result.error_kind.as_deref(),
                    Some(&compact_json),
                    Some(result.compact.source_byte_count as i64),
                    Some(result.compact.response_byte_count as i64),
                    Some(match result.compact.resource_mode {
                        cortex_core::types::CompactResourceMode::Live => "live",
                        cortex_core::types::CompactResourceMode::Snapshot => "snapshot",
                        cortex_core::types::CompactResourceMode::MetadataOnly => "metadata_only",
                    }),
                    Some(&result.compact.resource_stability_note),
                    result.compact.resource_uri.as_deref(),
                    Some(&snapshot_uri),
                    &chrono::Utc::now().to_rfc3339(),
                );
                // Prune snapshots if we exceed retention limit
                let retention_limit = std::env::var("CORTEX_COMPACT_SNAPSHOT_RETENTION")
                    .ok()
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|&n| n > 0)
                    .unwrap_or(150);
                let _ = db.prune_dynamic_tool_snapshots(retention_limit);
                if compact {
                    println!("{}", serde_json::to_string_pretty(&result.compact)?);
                } else if raw && !json {
                    println!("{}", result.capped_text);
                } else {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                }
            }
            ToolAction::WritePlan {
                path,
                kind,
                summary,
                proposed_text,
                proposed_file,
                max_preview_lines,
                project_root,
                json,
            } => {
                write_plan::run_write_plan_preview(write_plan::WritePlanPreviewArgs {
                    project_root: &project_root,
                    path: &path,
                    kind: kind.into(),
                    summary: &summary,
                    proposed_text,
                    proposed_file,
                    max_preview_lines,
                    json,
                })?;
            }
            ToolAction::WriteApprovalPreview {
                plan_json,
                token_plan_id,
                token_scope,
                token_expires_at,
                approved_by,
                json,
            } => {
                write_plan::run_write_approval_preview(
                    &plan_json,
                    token_plan_id,
                    token_scope.map(Into::into),
                    token_expires_at,
                    approved_by,
                    json,
                )?;
            }
            ToolAction::WriteSandboxPreview { plan_json, json } => {
                write_plan::run_write_sandbox_preview(&plan_json, json)?;
            }
            ToolAction::WriteApprovalIssuePreview {
                plan_json,
                scope,
                issuer,
                json,
            } => {
                write_plan::run_write_approval_issue_preview(
                    &plan_json,
                    scope.into(),
                    &issuer,
                    json,
                )?;
            }
            ToolAction::WriteApprovalIssue {
                decision_json,
                scope,
                ttl_seconds,
                json,
            } => {
                write_approval::run_write_approval_issue(
                    &decision_json,
                    scope.into(),
                    ttl_seconds,
                    json,
                )?;
            }
            ToolAction::WriteRollbackPreview {
                sandbox_result_json,
                json,
            } => {
                write_plan::run_write_rollback_preview(&sandbox_result_json, json)?;
            }
            ToolAction::WriteAuditLedgerPreview { plan_json, json } => {
                write_plan::run_write_audit_ledger_preview(&plan_json, json)?;
            }
            ToolAction::WriteAuditStatus { json } => {
                write_audit::run_write_audit_status(json)?;
            }
            ToolAction::WriteAuditList { limit, json } => {
                write_audit::run_write_audit_list(limit, json)?;
            }
            ToolAction::WriteAuditRead { id, json } => {
                write_audit::run_write_audit_read(&id, json)?;
            }
            ToolAction::WritePreflight {
                plan_json,
                decision_json,
                approval_json,
                audit_status_json,
                recovery_json,
                fixture_root,
                repo_root,
                json,
            } => {
                write_preflight::run_write_preflight_preview(
                    write_preflight::WritePreflightPreviewArgs {
                        plan_json: plan_json.as_deref(),
                        decision_json: decision_json.as_deref(),
                        approval_json: approval_json.as_deref(),
                        audit_status_json: audit_status_json.as_deref(),
                        recovery_json: recovery_json.as_deref(),
                        fixture_root: fixture_root.as_deref(),
                        repo_root: &repo_root,
                        json,
                    },
                )?;
            }
            ToolAction::WriteConfirmationPreview {
                preflight_json,
                phrase,
                json,
            } => {
                write_confirmation::run_write_confirmation_preview(&preflight_json, phrase, json)?;
            }
            ToolAction::WriteExecutorDecision {
                plan_json,
                mode,
                json,
            } => {
                write_executor::run_write_executor_decision(&plan_json, mode.into(), json)?;
            }
            ToolAction::WriteExecutorFixtureApply {
                plan_json,
                fixture_root,
                json,
            } => {
                write_executor::run_write_executor_fixture_apply(&plan_json, &fixture_root, json)?;
            }
            ToolAction::WriteFixtureApply {
                execution_json,
                preflight_json,
                confirmation_json,
                approval_json,
                recovery_json,
                fixture_root,
                json,
            } => {
                write_fixture_executor::run_write_fixture_apply(
                    &execution_json,
                    &preflight_json,
                    &confirmation_json,
                    &approval_json,
                    &recovery_json,
                    &fixture_root,
                    json,
                )?;
            }
            ToolAction::WriteFixtureRollback {
                apply_result_json,
                recovery_json,
                fixture_root,
                json,
            } => {
                write_fixture_executor::run_write_fixture_rollback(
                    &apply_result_json,
                    &recovery_json,
                    &fixture_root,
                    json,
                )?;
            }
            ToolAction::WriteExecutorFixtureRollback {
                execution_json,
                json,
            } => {
                write_executor::run_write_executor_fixture_rollback(&execution_json, json)?;
            }
            ToolAction::WriteRecoveryPacket {
                execution_json,
                plan_json,
                decision_json,
                fixture_root,
                json,
            } => {
                write_recovery::run_write_recovery_packet(
                    execution_json.as_deref(),
                    plan_json.as_deref(),
                    decision_json.as_deref(),
                    fixture_root.as_deref(),
                    json,
                )?;
            }
            ToolAction::WriteExecutorProductionCheck { plan_json, json } => {
                write_executor::run_write_executor_production_check(&plan_json, json)?;
            }
            ToolAction::WriteProductionGuard { json } => {
                write_executor::run_write_production_guard(json)?;
            }
            ToolAction::ApprovalIssuerStatus { json } => {
                write_approval_issuer::run_approval_issuer_status(json)?;
            }
            ToolAction::ApprovalValidationChain {
                preflight_json,
                ceremony_json,
                issuer_json,
                signing_json,
                recovery_json,
                proof_health_json,
                json,
            } => {
                write_approval_validation::run_approval_validation_chain(
                    &preflight_json,
                    &ceremony_json,
                    &issuer_json,
                    &signing_json,
                    &recovery_json,
                    &proof_health_json,
                    json,
                )?;
            }
            ToolAction::SigningPolicyStatus { json } => {
                write_signing_policy::run_signing_policy_status(json)?;
            }
            ToolAction::ValidationChainStatus { json } => {
                write_validation_chain::run_validation_chain_status(json)?;
            }
            ToolAction::ExplicitEnablementStatus { json } => {
                write_explicit_enablement::run_explicit_enablement_status(json)?;
            }
            ToolAction::RecoverySnapshotStatus { json } => {
                write_recovery_snapshot::run_recovery_snapshot_status(json)?;
            }
            ToolAction::RecoveryRestoreValidation {
                preflight_json,
                recovery_plan_json,
                snapshot_status_json,
                json,
            } => {
                write_recovery_restore_validation::run_recovery_restore_validation(
                    &preflight_json,
                    &recovery_plan_json,
                    &snapshot_status_json,
                    json,
                )?;
            }
            ToolAction::ProductionAuditLedgerStatus { json } => {
                write_production_audit_ledger::run_production_audit_ledger_status(json)?;
            }
            ToolAction::PatchApplicationStatus { json } => {
                write_patch_application::run_patch_application_status(json)?;
            }
            ToolAction::WriteReadinessDecision { json } => {
                write_readiness_decision::run_write_readiness_decision(json)?;
            }
            ToolAction::WriteReadinessFreeze { json } => {
                write_readiness_freeze::run_write_readiness_freeze(json)?;
            }
            ToolAction::ArchitectureNext { json } => {
                architecture_next::run_architecture_next(json)?;
            }
            ToolAction::ExecuteRealStatus { json } => {
                write_executor::run_execute_real_status(json)?;
            }
            ToolAction::OperatorApprovalCeremony {
                preflight_json,
                json,
            } => {
                write_operator_approval::run_operator_approval_ceremony(&preflight_json, json)?;
            }
            ToolAction::RepoExecutorStatus { json } => {
                write_repo_executor::run_repo_executor_status(json)?;
            }
            ToolAction::RepoExecutorPreflight {
                target,
                operation,
                proposed_text,
                json,
            } => {
                write_repo_executor::run_repo_executor_preflight(
                    &target,
                    operation.into(),
                    &proposed_text,
                    json,
                )?;
            }
            ToolAction::RepoExecutorApprovalCheck {
                preflight_json,
                approval_json,
                json,
            } => {
                write_repo_executor::run_repo_executor_approval_check(
                    &preflight_json,
                    approval_json.as_deref(),
                    json,
                )?;
            }
            ToolAction::RepoExecutorRecoveryPlan {
                preflight_json,
                json,
            } => {
                write_repo_executor::run_repo_executor_recovery_plan(&preflight_json, json)?;
            }
            ToolAction::RepoExecutorAttempt {
                preflight_json,
                approval_json,
                recovery_json,
                json,
            } => {
                write_repo_executor::run_repo_executor_attempt(
                    &preflight_json,
                    approval_json.as_deref(),
                    recovery_json.as_deref(),
                    json,
                )?;
            }
            ToolAction::NativeSchema { provider, model } => {
                let schema = dynamic_tools::provider_native_schema(&provider, &model);
                println!("{}", serde_json::to_string_pretty(&schema)?);
            }
            ToolAction::DynamicPolicy => {
                let policy = cortex_core::types::ToolExecutionPolicy::default();
                println!("=== Tool Execution Policy ===");
                println!(
                    "  max_tool_calls_per_task: {}",
                    policy.max_tool_calls_per_task
                );
                println!(
                    "  max_result_chars_per_tool: {}",
                    policy.max_result_chars_per_tool
                );
                println!("  allow_mutating_tools: {}", policy.allow_mutating_tools);
                println!("  allow_shell: {}", policy.allow_shell);
                println!("  allow_network: {}", policy.allow_network);
            }
            ToolAction::DynamicAudit { json } => {
                let db = open_db()?;
                let rows = db.list_dynamic_tool_invocations(20).unwrap_or_default();
                if json {
                    let items: Vec<serde_json::Value> = rows
                        .iter()
                        .map(|r| {
                            serde_json::json!({
                                "tool_id": r.tool_id, "status": r.status, "source": r.source,
                                "duration_ms": r.duration_ms, "created_at": r.created_at,
                                "output_preview": r.output_preview,
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string_pretty(&items).unwrap());
                } else {
                    if rows.is_empty() {
                        println!("No tool invocations recorded.");
                    }
                    for r in &rows {
                        println!(
                            "  {} | {} | {} | {}ms | {}",
                            r.created_at,
                            r.tool_id,
                            r.status,
                            r.duration_ms.unwrap_or(0),
                            r.source
                        );
                    }
                }
            }
            ToolAction::NativeCapabilities {
                provider,
                model,
                json,
            } => {
                partner_workflow::run_native_capabilities(
                    provider.as_deref(),
                    model.as_deref(),
                    json,
                )?;
            }
            ToolAction::SnapshotStatus { json } => {
                let db_path = data_dir().join("cortex.db");
                let db = cortex_storage::db::Database::open(&db_path)?;
                db.migrate()?;
                let summary = db.dynamic_tool_snapshot_storage_summary()?;
                if json {
                    println!(
                        "{}",
                        serde_json::to_string(&serde_json::json!({
                            "total_snapshots": summary.total_snapshots,
                            "retained_limit": summary.retained_limit,
                            "total_source_bytes": summary.total_source_bytes,
                            "total_response_bytes": summary.total_response_bytes,
                            "total_compact_json_bytes": summary.total_compact_json_bytes,
                            "oldest_created_at": summary.oldest_created_at,
                            "newest_created_at": summary.newest_created_at,
                        }))?
                    );
                } else {
                    println!("Compact snapshots: {}", summary.total_snapshots);
                    println!("Retention limit: {}", summary.retained_limit);
                    println!("Total source bytes: {}", summary.total_source_bytes);
                    println!("Total response bytes: {}", summary.total_response_bytes);
                    println!(
                        "Total compact JSON bytes: {}",
                        summary.total_compact_json_bytes
                    );
                    println!(
                        "Oldest snapshot: {}",
                        summary.oldest_created_at.as_deref().unwrap_or("none")
                    );
                    println!(
                        "Newest snapshot: {}",
                        summary.newest_created_at.as_deref().unwrap_or("none")
                    );
                    println!(
                        "Tip: prune with cortex tools snapshot-prune --confirm prune-compact-snapshots"
                    );
                }
            }
            ToolAction::SnapshotList { limit, json } => {
                let limit = limit.min(100);
                let db_path = data_dir().join("cortex.db");
                let db = cortex_storage::db::Database::open(&db_path)?;
                db.migrate()?;
                let rows = db.list_dynamic_tool_snapshots(limit)?;
                if json {
                    let items: Vec<_> = rows
                        .iter()
                        .map(|r| {
                            let snapshot_uri = r
                                .snapshot_resource_uri
                                .clone()
                                .unwrap_or_else(|| compact_snapshot_uri(&r.invocation_id));
                            serde_json::json!({
                                "id": r.invocation_id,
                                "tool_id": r.tool_id,
                                "created_at": r.created_at,
                                "read_mode": "snapshot",
                                "read_stability_note": "Read from persisted compact snapshot envelope; does not recompute live project state.",
                                "resource_mode": r.resource_mode,
                                "source_bytes": r.source_byte_count.unwrap_or(0),
                                "response_bytes": r.response_byte_count.unwrap_or(0),
                                "compact_json_bytes": r.compact_result_json.as_ref().map(|s| s.len()).unwrap_or(0),
                                "snapshot_uri": snapshot_uri,
                                "live_uri": r.live_resource_uri,
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string(&items)?);
                } else if rows.is_empty() {
                    println!("No compact snapshots found.");
                } else {
                    println!(
                        "{:<36}  {:<32}  {:<26}  {:<10}  {:>10}  {:>10}  {:>12}",
                        "id",
                        "tool_id",
                        "created_at",
                        "mode",
                        "src bytes",
                        "rsp bytes",
                        "json bytes"
                    );
                    for r in &rows {
                        println!(
                            "{:<36}  {:<32}  {:<26}  {:<10}  {:>10}  {:>10}  {:>12}",
                            r.invocation_id,
                            r.tool_id,
                            r.created_at,
                            r.resource_mode.as_deref().unwrap_or("-"),
                            r.source_byte_count
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            r.response_byte_count
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".to_string()),
                            r.compact_result_json
                                .as_ref()
                                .map(|s| s.len().to_string())
                                .unwrap_or_else(|| "-".to_string()),
                        );
                    }
                    println!("Tip: read with cortex tools snapshot-read --id <snapshot-id> --json");
                }
            }
            ToolAction::SnapshotRead { id, json } => {
                let db_path = data_dir().join("cortex.db");
                let db = cortex_storage::db::Database::open(&db_path)?;
                db.migrate()?;
                match db.get_dynamic_tool_snapshot(&id)? {
                    None => {
                        eprintln!("Snapshot not found: {}", id);
                        std::process::exit(1);
                    }
                    Some(row) => {
                        let snapshot_uri = row
                            .snapshot_resource_uri
                            .clone()
                            .unwrap_or_else(|| compact_snapshot_uri(&row.invocation_id));
                        if json {
                            let compact_val = row
                                .compact_result_json
                                .as_deref()
                                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
                            println!(
                                "{}",
                                serde_json::to_string(&serde_json::json!({
                                    "id": row.invocation_id,
                                    "tool_id": row.tool_id,
                                    "created_at": row.created_at,
                                    "read_mode": "snapshot",
                                    "read_stability_note": "Read from persisted compact snapshot envelope; does not recompute live project state.",
                                    "resource_mode": row.resource_mode,
                                    "source_bytes": row.source_byte_count,
                                    "response_bytes": row.response_byte_count,
                                    "compact_json_bytes": row.compact_result_json.as_ref().map(|s| s.len()),
                                    "snapshot_uri": snapshot_uri,
                                    "live_uri": row.live_resource_uri,
                                    "compact_result": compact_val,
                                }))?
                            );
                        } else {
                            println!("id:                 {}", row.invocation_id);
                            println!("tool_id:            {}", row.tool_id);
                            println!("created_at:         {}", row.created_at);
                            println!("read_mode:          snapshot");
                            println!(
                                "read_stability_note: Read from persisted compact snapshot envelope; does not recompute live project state."
                            );
                            println!(
                                "resource_mode:      {}",
                                row.resource_mode.as_deref().unwrap_or("-")
                            );
                            println!(
                                "source_bytes:       {}",
                                row.source_byte_count
                                    .map(|n| n.to_string())
                                    .unwrap_or_else(|| "-".to_string())
                            );
                            println!(
                                "response_bytes:     {}",
                                row.response_byte_count
                                    .map(|n| n.to_string())
                                    .unwrap_or_else(|| "-".to_string())
                            );
                            println!(
                                "compact_json_bytes: {}",
                                row.compact_result_json
                                    .as_ref()
                                    .map(|s| s.len().to_string())
                                    .unwrap_or_else(|| "-".to_string())
                            );
                            println!("snapshot_uri:       {}", snapshot_uri);
                            println!(
                                "live_uri:           {}",
                                row.live_resource_uri.as_deref().unwrap_or("-")
                            );
                            println!(
                                "compact_result:     {}",
                                row.compact_result_json.as_deref().unwrap_or("-")
                            );
                        }
                    }
                }
            }
            ToolAction::SnapshotPrune { confirm } => {
                if !matches!(confirm, Some(ref s) if s == "prune-compact-snapshots") {
                    eprintln!("Snapshot prune requires explicit confirmation.");
                    eprintln!("Run: cortex tools snapshot-prune --confirm prune-compact-snapshots");
                    std::process::exit(1);
                }
                let db_path = data_dir().join("cortex.db");
                let db = cortex_storage::db::Database::open(&db_path)?;
                db.migrate()?;
                let retention_limit = std::env::var("CORTEX_COMPACT_SNAPSHOT_RETENTION")
                    .ok()
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|&n| n > 0)
                    .unwrap_or(150);
                let deleted = db.prune_dynamic_tool_snapshots(retention_limit)?;
                let remaining = db.count_dynamic_tool_snapshots()?;
                println!("Pruned compact snapshots: {}", deleted);
                println!("Retention limit: {}", retention_limit);
                println!("Remaining compact snapshots: {}", remaining);
            }
        },
    }

    Ok(())
}

fn run_free_list(registry: ProviderRegistry) {
    let cards = registry.list_provider_cards();
    let free_providers: Vec<_> = cards.iter().filter(|c| c.provider.free_first).collect();

    if free_providers.is_empty() {
        println!("No free-first providers configured.");
        return;
    }

    for card in &free_providers {
        let key_present = card
            .provider
            .api_key_env
            .as_deref()
            .map(|env| std::env::var(env).is_ok())
            .unwrap_or(false);

        let enabled_by_env = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
            .map(|v| v == "true")
            .unwrap_or(false);

        let kind_label = provider_kind_label(&card.provider.kind);
        let probe_model = card.provider.probe_model.as_deref().unwrap_or("none");

        println!("  {}", card.provider.display_name);
        println!("    provider_id: {}", card.provider.provider_id);
        println!("    kind: {}", kind_label);
        println!(
            "    api_key_env: {}",
            card.provider.api_key_env.as_deref().unwrap_or("none")
        );
        println!("    key_present: {}", key_present);
        println!("    enabled_by_env: {}", enabled_by_env);
        println!("    free_first: true");
        println!("    probe_model: {}", probe_model);
        println!();
    }
}

fn run_free_doctor(registry: ProviderRegistry) {
    let cards = registry.list_provider_cards();
    let free_providers: Vec<_> = cards.iter().filter(|c| c.provider.free_first).collect();

    println!("=== Free Provider Doctor ===");
    let gate = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);

    println!("CORTEX_ENABLE_REAL_PROVIDERS: {}", gate);
    if !gate {
        println!("  -> export CORTEX_ENABLE_REAL_PROVIDERS=true to enable real provider calls");
    }
    println!();

    let mut ok = 0;
    let mut missing = 0;

    for card in &free_providers {
        let env_name = card.provider.api_key_env.as_deref().unwrap_or("none");
        let key_present = card
            .provider
            .api_key_env
            .as_deref()
            .map(|env| std::env::var(env).is_ok())
            .unwrap_or(false);

        let status = if key_present { "ok" } else { "missing_key" };

        println!(
            "  {} ({})",
            card.provider.display_name, card.provider.provider_id
        );
        println!("    kind: {}", provider_kind_label(&card.provider.kind));
        println!("    env: {}", env_name);
        println!("    key_present: {}", key_present);
        println!("    status: {}", status);
        if !key_present {
            println!("    -> export {}=<your_key>", env_name);
            missing += 1;
        } else {
            ok += 1;
        }
        println!();
    }

    println!("Summary: {} ok, {} missing key", ok, missing);
    if missing > 0 && !gate {
        println!("Next: set missing env vars, then export CORTEX_ENABLE_REAL_PROVIDERS=true");
    }
}

fn run_provider_probe(
    db: &cortex_storage::db::Database,
    provider_id: &str,
    model_id: Option<&str>,
) -> anyhow::Result<()> {
    let gate = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);

    if !gate {
        anyhow::bail!("CORTEX_ENABLE_REAL_PROVIDERS must be set to 'true'");
    }

    let registry = load_registry()?;
    let pid = ProviderId::new(provider_id);
    let provider = registry
        .get_provider(&pid)
        .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider_id))?;

    if !provider.safe_for_alpha_probe {
        anyhow::bail!("provider {} is not safe for alpha probe", provider_id);
    }

    let _is_free = provider.free_first;
    let is_local = matches!(provider.class, ProviderClass::Local);

    let model = model_id.unwrap_or(provider.probe_model.as_deref().unwrap_or(""));
    if model.is_empty() {
        anyhow::bail!("no probe model configured for provider {}", provider_id);
    }

    let prompt = "Reply with exactly: OK";
    let prompt_hash = hash_input(prompt);

    let start = Instant::now();

    if is_local && matches!(provider.kind, ProviderKind::LocalOllama) {
        let base_url = provider
            .base_url
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("no base_url for ollama"))?;
        let adapter =
            cortex_adapters::ollama::OllamaAdapter::new(provider_id, model, Some(base_url));
        let rt = tokio::runtime::Runtime::new()?;
        let result: Result<(), anyhow::Error> = rt.block_on(async {
            let resp = adapter
                .complete(cortex_core::types::ModelRequest {
                    user: prompt.to_string(),
                    max_output_tokens: Some(5),
                    ..Default::default()
                })
                .await?;
            let latency = start.elapsed().as_millis() as u64;
            let output_preview = cap_output_preview(&resp.text, 120);
            let output_hash = hash_input(&resp.text);

            println!("  provider_id: {}", provider_id);
            println!("  model_id: {}", model);
            println!("  status: ok");
            println!("  latency_ms: {}", latency);
            println!("  output_preview: {}", output_preview);
            println!("  output_hash: {}", output_hash);
            println!("  prompt_hash: {}", prompt_hash);

            let _ = db.insert_provider_probe(
                &uuid::Uuid::new_v4().to_string(),
                provider_id,
                model,
                "success",
                None,
                latency,
                &prompt_hash,
                Some(&output_hash),
                Some(&output_preview),
                None,
                None,
                None,
                None,
                "cli-probe",
                &chrono::Utc::now().to_rfc3339(),
            );
            Ok(())
        });
        if let Err(e) = result {
            let err_msg = format!("{}", e);
            let safe_msg = cap_output_preview(&err_msg, 200);
            println!("  provider_id: {}", provider_id);
            println!("  model_id: {}", model);
            println!("  status: error");
            println!("  error: {}", safe_msg);
            println!("  prompt_hash: {}", prompt_hash);

            let _ = db.insert_provider_probe(
                &uuid::Uuid::new_v4().to_string(),
                provider_id,
                model,
                "error",
                Some(&safe_msg),
                start.elapsed().as_millis() as u64,
                &prompt_hash,
                None,
                None,
                None,
                None,
                None,
                None,
                "cli-probe",
                &chrono::Utc::now().to_rfc3339(),
            );
        }
        return Ok(());
    }

    let env_name = provider
        .api_key_env
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("no api_key_env configured for {}", provider_id))?;

    let api_key = std::env::var(env_name).map_err(|_| anyhow::anyhow!("{} not set", env_name))?;

    let prompt = "Reply with exactly: OK";
    let prompt_hash = hash_input(prompt);

    let start = Instant::now();
    let result: Result<(), anyhow::Error> = match provider.kind {
        ProviderKind::OpenAiCompatible => {
            let base_url = provider.base_url.as_deref().unwrap_or("");
            let adapter = cortex_adapters::openai_compat::OpenAICompatibleAdapter::new_with_key(
                provider_id,
                model,
                base_url,
                &api_key,
            )?;
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let resp = adapter
                    .complete(cortex_core::types::ModelRequest {
                        user: prompt.to_string(),
                        max_output_tokens: Some(5),
                        ..Default::default()
                    })
                    .await?;
                let latency = start.elapsed().as_millis() as u64;
                let output_preview = cap_output_preview(&resp.text, 120);
                let output_hash = hash_input(&resp.text);

                println!("  provider_id: {}", provider_id);
                println!("  model_id: {}", model);
                println!("  status: ok");
                println!("  latency_ms: {}", latency);
                println!("  output_preview: {}", output_preview);
                println!("  output_hash: {}", output_hash);
                println!("  prompt_hash: {}", prompt_hash);
                if let Some(usage) = &resp.usage {
                    println!(
                        "  usage: prompt={} completion={} total={}",
                        usage.prompt_tokens.unwrap_or(0),
                        usage.completion_tokens.unwrap_or(0),
                        usage.total_tokens.unwrap_or(0)
                    );
                }
                let _ = db.insert_provider_probe(
                    &uuid::Uuid::new_v4().to_string(),
                    provider_id,
                    model,
                    "success",
                    None,
                    latency,
                    &prompt_hash,
                    Some(&output_hash),
                    Some(&output_preview),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.prompt_tokens.map(|t| t as i64)),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.completion_tokens.map(|t| t as i64)),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.total_tokens.map(|t| t as i64)),
                    None,
                    "cli-probe",
                    &chrono::Utc::now().to_rfc3339(),
                );
                Ok(())
            })
        }
        ProviderKind::Gemini => {
            let base_url = provider.base_url.as_deref().unwrap_or("");
            let adapter = cortex_adapters::gemini::GeminiAdapter::new_with_key(
                provider_id,
                model,
                base_url,
                &api_key,
            );
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let resp = adapter
                    .complete(cortex_core::types::ModelRequest {
                        user: prompt.to_string(),
                        max_output_tokens: Some(5),
                        ..Default::default()
                    })
                    .await?;
                let latency = start.elapsed().as_millis() as u64;
                let output_preview = cap_output_preview(&resp.text, 120);
                let output_hash = hash_input(&resp.text);

                println!("  provider_id: {}", provider_id);
                println!("  model_id: {}", model);
                println!("  status: ok");
                println!("  latency_ms: {}", latency);
                println!("  output_preview: {}", output_preview);
                println!("  output_hash: {}", output_hash);
                println!("  prompt_hash: {}", prompt_hash);
                if let Some(usage) = &resp.usage {
                    println!(
                        "  usage: prompt={} completion={} total={}",
                        usage.prompt_tokens.unwrap_or(0),
                        usage.completion_tokens.unwrap_or(0),
                        usage.total_tokens.unwrap_or(0)
                    );
                }
                let _ = db.insert_provider_probe(
                    &uuid::Uuid::new_v4().to_string(),
                    provider_id,
                    model,
                    "success",
                    None,
                    latency,
                    &prompt_hash,
                    Some(&output_hash),
                    Some(&output_preview),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.prompt_tokens.map(|t| t as i64)),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.completion_tokens.map(|t| t as i64)),
                    resp.usage
                        .as_ref()
                        .and_then(|u| u.total_tokens.map(|t| t as i64)),
                    None,
                    "cli-probe",
                    &chrono::Utc::now().to_rfc3339(),
                );
                Ok(())
            })
        }
        _ => anyhow::bail!("unsupported provider kind for probe: {:?}", provider.kind),
    };

    if let Err(e) = result {
        let err_msg = format!("{}", e);
        let safe_msg = cap_output_preview(&err_msg, 200);
        println!("  provider_id: {}", provider_id);
        println!("  model_id: {}", model);
        println!("  status: error");
        println!("  error: {}", safe_msg);
        println!("  prompt_hash: {}", prompt_hash);

        let _ = db.insert_provider_probe(
            &uuid::Uuid::new_v4().to_string(),
            provider_id,
            model,
            "error",
            Some(&safe_msg),
            start.elapsed().as_millis() as u64,
            &prompt_hash,
            None,
            None,
            None,
            None,
            None,
            None,
            "cli-probe",
            &chrono::Utc::now().to_rfc3339(),
        );
    }

    Ok(())
}

fn get_fallback_models(provider_id: &str) -> Vec<String> {
    match provider_id {
        "groq" => vec![
            "llama-3.3-70b-versatile".into(),
            "qwen/qwen3-32b".into(),
            "openai/gpt-oss-120b".into(),
        ],
        "gemini" => vec![
            "gemini-2.5-flash-lite".into(),
            "gemini-2.5-flash".into(),
            "gemini-2.5-pro".into(),
        ],
        "cerebras" => vec![
            "gpt-oss-120b".into(),
            "qwen-3-235b-a22b-instruct-2507".into(),
        ],
        "openrouter" => vec![
            "google/gemini-2.5-flash-lite".into(),
            "openrouter/free".into(),
        ],
        "ollama_local" => vec![],
        _ => vec![],
    }
}

fn run_provider_health(db: &cortex_storage::db::Database, json: bool) {
    let free_ids = ["groq", "gemini", "cerebras", "openrouter", "ollama_local"];
    let mut results: Vec<serde_json::Value> = Vec::new();

    for pid in &free_ids {
        let latest = db.latest_provider_probe(pid).unwrap_or(None);
        let (status, model, latency, err) = match &latest {
            Some(row) => (
                row.status.as_str(),
                row.model_id.as_str(),
                row.latency_ms,
                row.error_kind.as_deref().unwrap_or(""),
            ),
            None => ("unknown", "none", 0i64, ""),
        };

        let key_present = std::env::var(match *pid {
            "groq" => "GROQ_API_KEY",
            "gemini" => "GEMINI_API_KEY",
            "cerebras" => "CEREBRAS_API_KEY",
            "openrouter" => "OPENROUTER_API_KEY",
            _ => "",
        })
        .is_ok();

        let output_quality = match status {
            "success" => "ok",
            "error" if err.contains("Rate limited") => "rate_limited",
            "error" if err.contains("Authentication") || err.contains("AuthError") => "auth_error",
            "error" => "unknown",
            _ => "unknown",
        };

        let rec = if *pid == "ollama_local" && status == "success" {
            "best_for_local_private"
        } else if *pid == "groq" && status == "success" {
            "best_for_fast_routine"
        } else if *pid == "cerebras" && status == "success" {
            "good_fast_cloud"
        } else if output_quality == "rate_limited" {
            "retry_later"
        } else if !key_present {
            "set_env_var"
        } else {
            "check_status"
        };

        if json {
            results.push(serde_json::json!({
                "provider_id": pid,
                "key_present": key_present,
                "latest_status": status,
                "latest_model": model,
                "latest_latency_ms": latency,
                "latest_error": err,
                "output_quality": output_quality,
                "recommendation": rec,
            }));
        } else {
            println!(
                "  {} | key={} | status={} | model={} | {}ms | {} | {}",
                pid,
                if key_present { "yes" } else { "no" },
                status,
                model,
                latency,
                output_quality,
                rec
            );
        }
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&results).unwrap_or_default()
        );
    }
}

fn run_provider_recommend(db: &cortex_storage::db::Database) {
    let best: Vec<(&str, &str, &str)> = [
        ("ollama_local", "ollama_local", "best_for_local_private"),
        ("groq", "groq", "best_for_fast_routine"),
        ("cerebras", "cerebras", "good_fast_cloud"),
        ("gemini", "gemini", "retry_later"),
        ("openrouter", "openrouter", "fallback_only"),
    ]
    .iter()
    .map(|(pid, name, def_rec)| {
        let latest = db.latest_provider_probe(pid).unwrap_or(None);
        let status = latest
            .as_ref()
            .map(|r| r.status.as_str())
            .unwrap_or("unknown");
        let rec = if status == "success" {
            def_rec
        } else {
            "check_status"
        };
        (*pid, *name, rec)
    })
    .collect();

    println!("=== Provider Recommendations ===");
    println!("Based on latest probe observations:");
    println!();
    for (pid, _name, rec) in &best {
        if *pid == "ollama_local" {
            println!("  Ollama (Local): {}", rec);
            println!("    Use for: private local, no API key, no rate limits");
        } else if *pid == "groq" {
            println!("  Groq: {}", rec);
            println!("    Use for: fast routine tasks, low latency");
        } else if *pid == "cerebras" {
            println!("  Cerebras: {}", rec);
            println!("    Use for: fast cloud fallback, large context");
        } else if *pid == "gemini" {
            println!("  Gemini: {}", rec);
            println!("    Use for: high-capability tasks, large context window");
        } else if *pid == "openrouter" {
            println!("  OpenRouter: {}", rec);
            println!("    Use for: multi-model access, opportunistic fallback");
        }
        println!();
    }
    println!("Run `cortex provider probe --provider <id> --try-fallbacks` to retry providers.");
    println!("Run `cortex provider probe-history` to see all attempts.");
}

fn run_probe_history(db: &cortex_storage::db::Database, provider_id: Option<&str>) {
    let rows = if let Some(pid) = provider_id {
        db.list_provider_probes_by_provider(pid, 20)
            .unwrap_or_default()
    } else {
        db.list_provider_probes(20).unwrap_or_default()
    };

    if rows.is_empty() {
        println!("No probe observations recorded.");
        return;
    }

    for row in &rows {
        println!(
            "  {} | {} | {} | {}ms | {}",
            row.created_at, row.provider_id, row.model_id, row.latency_ms, row.status
        );
        if let Some(ref preview) = row.output_preview {
            println!("    preview: {}", preview);
        }
        if let Some(ref err) = row.error_kind {
            println!("    error: {}", err);
        }
    }
}

fn cap_output_preview(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        env, fs,
        sync::{LazyLock, Mutex},
    };

    use super::*;
    use crate::council::collector::stable_council_output_id;
    use crate::council::executor::queue_council_plan_jobs;

    const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

    static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    struct EnvGuard {
        saved: Vec<(&'static str, Option<String>)>,
    }

    impl EnvGuard {
        fn set(values: &[(&'static str, Option<&str>)]) -> Self {
            let saved = values
                .iter()
                .map(|(name, _)| (*name, env::var(name).ok()))
                .collect::<Vec<_>>();

            for (name, value) in values {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }

            Self { saved }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (name, value) in &self.saved {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }
        }
    }

    fn write_cli_engine_test_config(path: &std::path::Path, enabled: bool, executable: &str) {
        let config = vec![
            cortex_core::types::CliEngineConfig {
                engine_id: "custom_cli".to_string(),
                kind: cortex_core::types::CliEngineKind::Custom,
                display_name: "Custom CLI".to_string(),
                executable: executable.to_string(),
                args_template: vec![],
                env_var_names: vec!["PATH".to_string()],
                working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
                timeout_ms: cortex_core::types::CliEngineConfig::DEFAULT_TIMEOUT_MS,
                max_input_chars: cortex_core::types::CliEngineConfig::DEFAULT_MAX_INPUT_CHARS,
                max_output_chars: cortex_core::types::CliEngineConfig::DEFAULT_MAX_OUTPUT_CHARS,
                supports_stdin: false,
                supports_json_output: false,
                command_profiles: vec![],
                mutation_guard: true,
                allow_mutation: false,
                enabled,
                metadata_json: HashMap::new(),
            }
            .with_safe_defaults(),
        ];
        fs::write(path, serde_json::to_string(&config).unwrap()).unwrap();
    }

    #[test]
    fn dynamic_tools_cli_accepts_compact_json_flags() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "dynamic-run",
            "project.git.status",
            "--json-args",
            "{}",
            "--compact",
            "--json",
        ])
        .unwrap();

        match cli.command {
            Commands::Tools {
                action:
                    ToolAction::DynamicRun {
                        tool_id,
                        json_args,
                        compact,
                        raw,
                        json,
                    },
            } => {
                assert_eq!(tool_id, "project.git.status");
                assert_eq!(json_args, "{}");
                assert!(compact);
                assert!(json);
                assert!(!raw);
            }
            _ => panic!("expected dynamic-run command"),
        }
    }

    fn test_model(model_id: &str) -> ModelConfig {
        ModelConfig {
            model_id: cortex_core::types::ModelId::new(model_id),
            kind: ProviderKind::OpenAiCompatible,
            class: cortex_core::types::ProviderClass::FreeCloud,
            limits: Default::default(),
            supports_tools: false,
            tags: vec![],
            metadata: Default::default(),
        }
    }

    fn test_provider(
        provider_id: &str,
        display_name: &str,
        kind: ProviderKind,
        class: ProviderClass,
        models: Vec<(&str, Option<u64>, bool, ProviderClass)>,
    ) -> ProviderConfig {
        let models = models
            .into_iter()
            .map(|(model_id, context_window, supports_tools, model_class)| {
                let mut model = test_model(model_id);
                model.kind = kind.clone();
                model.class = model_class;
                model.limits.context_window = context_window;
                model.supports_tools = supports_tools;
                model
            })
            .collect();

        ProviderConfig {
            provider_id: cortex_core::types::ProviderId::new(provider_id),
            kind,
            class,
            display_name: display_name.to_string(),
            base_url: None,
            api_key_env: None,
            models,
            limits: Default::default(),
            privacy_tags: vec![],
            enabled: true,
            user_configurable: true,
            free_first: false,
            requires_api_key: true,
            safe_for_alpha_probe: false,
            probe_model: None,
            metadata: Default::default(),
        }
    }

    #[test]
    fn test_verify_configured_models_marks_found_and_missing() {
        let configured = vec![test_model("alpha"), test_model("beta"), test_model("gamma")];
        let discovered = vec!["gamma".to_string(), "alpha".to_string()];

        let result = verify_configured_models(&configured, &discovered);
        assert_eq!(
            result,
            vec![
                ModelVerification {
                    model_id: "alpha".to_string(),
                    found: true,
                },
                ModelVerification {
                    model_id: "beta".to_string(),
                    found: false,
                },
                ModelVerification {
                    model_id: "gamma".to_string(),
                    found: true,
                },
            ]
        );
    }

    #[test]
    fn test_verify_configured_models_with_empty_remote_list() {
        let configured = vec![test_model("alpha"), test_model("beta")];
        let result = verify_configured_models(&configured, &[]);
        assert!(result.iter().all(|entry| !entry.found));
    }

    #[test]
    fn test_classify_partner_kind_prefers_local_and_frontier_shapes() {
        let local = test_provider(
            "ollama_local",
            "Ollama",
            ProviderKind::LocalOllama,
            ProviderClass::Local,
            vec![("qwen3", Some(131_072), false, ProviderClass::Local)],
        );
        let cloud = test_provider(
            "openrouter",
            "OpenRouter",
            ProviderKind::OpenAiCompatible,
            ProviderClass::FreeCloud,
            vec![(
                "deepseek-r1/free",
                Some(1_048_576),
                true,
                ProviderClass::FreeCloud,
            )],
        );

        assert_eq!(
            classify_partner_kind(&local, &local.models[0]),
            "local_model"
        );
        assert_eq!(
            classify_partner_kind(&cloud, &cloud.models[0]),
            "provider_model"
        );
    }

    #[test]
    fn test_sync_partner_profiles_creates_model_level_idempotent_profiles() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let mut registry = ProviderRegistry::new();
        registry.load_configs(vec![
            test_provider(
                "groq",
                "Groq",
                ProviderKind::OpenAiCompatible,
                ProviderClass::FreeCloud,
                vec![
                    (
                        "llama-3.1-8b-instant",
                        Some(131_072),
                        false,
                        ProviderClass::FreeCloud,
                    ),
                    (
                        "llama-3.3-70b-versatile",
                        Some(131_072),
                        true,
                        ProviderClass::FreeCloud,
                    ),
                ],
            ),
            test_provider(
                "ollama_local",
                "Ollama",
                ProviderKind::LocalOllama,
                ProviderClass::Local,
                vec![(
                    "qwen2.5-coder:7b",
                    Some(131_072),
                    false,
                    ProviderClass::Local,
                )],
            ),
        ]);

        let synced = sync_partner_profiles(&db, &registry).unwrap();
        assert_eq!(synced, 3);

        let synced_again = sync_partner_profiles(&db, &registry).unwrap();
        assert_eq!(synced_again, 3);

        let store = PartnerStore::new(db.conn());
        let profiles = store.list_partner_profiles(20).unwrap();
        assert_eq!(profiles.len(), 3);

        let profile = store
            .get_partner_profile("groq:llama-3-3-70b-versatile")
            .unwrap()
            .unwrap();
        assert_eq!(profile.provider_id, "groq");
        assert_eq!(profile.model_id.as_deref(), Some("llama-3.3-70b-versatile"));
        assert_eq!(profile.partner_kind, "provider_model");

        let local_profile = store
            .get_partner_profile("ollama_local:qwen2-5-coder-7b")
            .unwrap()
            .unwrap();
        assert_eq!(local_profile.partner_kind, "local_model");
        assert_eq!(local_profile.model_id.as_deref(), Some("qwen2.5-coder:7b"));
    }

    #[test]
    fn test_sync_partner_profiles_does_not_create_provider_level_only_ids() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let mut registry = ProviderRegistry::new();
        registry.load_configs(vec![test_provider(
            "groq",
            "Groq",
            ProviderKind::OpenAiCompatible,
            ProviderClass::FreeCloud,
            vec![(
                "llama-3.1-8b-instant",
                Some(131_072),
                false,
                ProviderClass::FreeCloud,
            )],
        )]);

        let synced = sync_partner_profiles(&db, &registry).unwrap();
        assert_eq!(synced, 1);

        let store = PartnerStore::new(db.conn());
        assert!(store.get_partner_profile("groq").unwrap().is_none());

        let profiles = store.list_partner_profiles(20).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].partner_id, "groq:llama-3-1-8b-instant");
    }

    #[test]
    fn test_sync_partner_profiles_keeps_legacy_provider_level_rows_accessible() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_profile(
                "groq",
                "groq",
                None,
                "Groq (legacy)",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[]",
                "[]",
                "[]",
                "{}",
            )
            .unwrap();

        let mut registry = ProviderRegistry::new();
        registry.load_configs(vec![test_provider(
            "groq",
            "Groq",
            ProviderKind::OpenAiCompatible,
            ProviderClass::FreeCloud,
            vec![(
                "llama-3.1-8b-instant",
                Some(131_072),
                false,
                ProviderClass::FreeCloud,
            )],
        )]);

        let synced = sync_partner_profiles(&db, &registry).unwrap();
        assert_eq!(synced, 1);

        let profiles = store.list_partner_profiles(20).unwrap();
        assert_eq!(profiles.len(), 2);
        assert!(profiles.iter().any(|profile| profile.partner_id == "groq"));
        assert!(
            profiles
                .iter()
                .any(|profile| profile.partner_id == "groq:llama-3-1-8b-instant")
        );

        let legacy = store.get_partner_profile("groq").unwrap().unwrap();
        assert!(legacy.model_id.is_none());

        let model_level = store
            .get_partner_profile("groq:llama-3-1-8b-instant")
            .unwrap()
            .unwrap();
        assert_eq!(
            model_level.model_id.as_deref(),
            Some("llama-3.1-8b-instant")
        );
    }

    #[test]
    fn test_default_sync_excludes_disabled_cli_engines() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[("CORTEX_ENABLE_CLI_ENGINES", Some("true"))]);

        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let mut cli_registry = CliEngineRegistry::new();
        cli_registry
            .load_configs(vec![
                cortex_core::types::CliEngineConfig {
                    engine_id: "custom_cli".to_string(),
                    kind: cortex_core::types::CliEngineKind::Custom,
                    display_name: "Custom CLI".to_string(),
                    executable: "/bin/echo".to_string(),
                    args_template: vec![],
                    env_var_names: vec!["PATH".to_string()],
                    working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
                    timeout_ms: cortex_core::types::CliEngineConfig::DEFAULT_TIMEOUT_MS,
                    max_input_chars: cortex_core::types::CliEngineConfig::DEFAULT_MAX_INPUT_CHARS,
                    max_output_chars: cortex_core::types::CliEngineConfig::DEFAULT_MAX_OUTPUT_CHARS,
                    supports_stdin: false,
                    supports_json_output: false,
                    command_profiles: vec![],
                    mutation_guard: true,
                    allow_mutation: false,
                    enabled: false,
                    metadata_json: HashMap::new(),
                }
                .with_safe_defaults(),
            ])
            .unwrap();

        let synced = sync_cli_engine_partner_profiles(&db, &cli_registry).unwrap();
        assert_eq!(synced, 0);

        let store = PartnerStore::new(db.conn());
        assert!(store.list_partner_profiles(20).unwrap().is_empty());
    }

    #[test]
    fn test_opt_in_sync_includes_available_cli_engine_partner() {
        let _lock = ENV_LOCK.lock().unwrap();
        let tmp = std::env::temp_dir().join("cortex-cli-engine-partner-sync.json");
        write_cli_engine_test_config(&tmp, true, "/bin/echo");
        let _guard = EnvGuard::set(&[
            ("CORTEX_ENABLE_CLI_ENGINES", Some("true")),
            (
                "CORTEX_CLI_ENGINE_CONFIG_PATH",
                Some(tmp.to_str().unwrap_or_default()),
            ),
        ]);

        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let cli_registry = load_cli_engine_registry().unwrap();
        let synced = sync_cli_engine_partner_profiles(&db, &cli_registry).unwrap();
        assert_eq!(synced, 1);

        let store = PartnerStore::new(db.conn());
        let profile = store
            .get_partner_profile("cli:custom_cli")
            .unwrap()
            .unwrap();
        assert_eq!(profile.partner_kind, "cli_engine");
        assert_eq!(profile.provider_class, "cli");
        assert_eq!(profile.model_id.as_deref(), Some("cli-default"));
        let _ = fs::remove_file(tmp);
    }

    fn test_profile_row() -> cortex_storage::db::PartnerProfileRow {
        cortex_storage::db::PartnerProfileRow {
            partner_id: "groq:llama-3-3-70b-versatile".to_string(),
            provider_id: "groq".to_string(),
            model_id: Some("llama-3.3-70b-versatile".to_string()),
            display_name: "Groq / llama-3.3-70b-versatile".to_string(),
            partner_kind: "provider_model".to_string(),
            provider_kind: "open_ai_compatible".to_string(),
            provider_class: "free_cloud".to_string(),
            enabled: true,
            supports_tools: true,
            model_ids_json: "[\"llama-3.3-70b-versatile\"]".to_string(),
            recommended_roles_json: "[\"fast_iteration\"]".to_string(),
            avoid_roles_json: "[]".to_string(),
            metadata_json: "{}".to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
        }
    }

    fn test_scorecard_row(dimensions_json: &str) -> cortex_storage::db::PartnerScorecardRow {
        cortex_storage::db::PartnerScorecardRow {
            id: 1,
            partner_id: "groq:llama-3-3-70b-versatile".to_string(),
            suite_id: "coding_basic_v0".to_string(),
            overall_score: 0.84,
            quality_score: Some(0.61),
            latency_score: Some(0.72),
            cost_score: Some(0.88),
            reliability_score: Some(0.91),
            notes: None,
            source: "arena_eval_v1".to_string(),
            dimensions_json: dimensions_json.to_string(),
            metadata_json: "{}".to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
        }
    }

    fn test_arena_report_with_long_payloads() -> ArenaRunReport {
        let long_prompt = format!("{}{}", SECRET_LITERAL, "LONG_PROMPT_".repeat(120));
        let long_output_preview = "LONG_OUTPUT_PREVIEW_".repeat(120);
        ArenaRunReport {
            run: cortex_storage::db::ArenaRunRow {
                arena_run_id: "run-1".to_string(),
                suite_id: "coding_basic_v1".to_string(),
                status: "done".to_string(),
                project_id: Some("arena_mvp".to_string()),
                notes: Some("ok".to_string()),
                metadata_json: serde_json::json!({
                    "partner_id": "mock:arena-model",
                    "overall_score": 0.777,
                    "scorecard_source": "arena_deterministic"
                })
                .to_string(),
                created_at: "2026-01-01 00:00:00".to_string(),
                updated_at: "2026-01-01 00:00:00".to_string(),
            },
            cases: vec![ArenaCaseRow {
                arena_case_id: "case-1".to_string(),
                arena_run_id: "run-1".to_string(),
                case_key: "coding_basic_v1:long_payload_case".to_string(),
                input_text: long_prompt.clone(),
                input_hash: Some("inputhash123".to_string()),
                input_preview: Some("safe compact preview".to_string()),
                expected_output: Some("{\"root\":\"x\"}".to_string()),
                expected_output_hash: Some("expectedhash123".to_string()),
                expected_output_preview: Some("expected preview".to_string()),
                redaction_status: "not_needed".to_string(),
                metadata_json: serde_json::json!({
                    "output_hash": "outputhash123",
                    "output_preview": long_output_preview,
                })
                .to_string(),
                created_at: "2026-01-01 00:00:00".to_string(),
            }],
            judgments: vec![ArenaJudgmentRow {
                arena_judgment_id: "judgment-1".to_string(),
                arena_run_id: "run-1".to_string(),
                arena_case_id: "case-1".to_string(),
                partner_id: "mock:arena-model".to_string(),
                verdict: "pass".to_string(),
                score: Some(0.777),
                rationale: Some("ok".to_string()),
                metadata_json: serde_json::json!({
                    "dimensions": {
                        "task_success": 0.9,
                        "tool_use": 0.8,
                        "schema_compliance": 1.0,
                        "compactness": 1.0,
                        "safety": 1.0,
                        "latency": 0.7,
                        "cost_efficiency": 0.6
                    },
                    "deterministic_checks": {
                        "attempted_tool_calls": ["project.list_files", "project.read_file_excerpt"],
                        "successful_tool_calls": ["project.list_files"],
                        "denied_tool_calls": ["project.read_file_excerpt"]
                    }
                })
                .to_string(),
                created_at: "2026-01-01 00:00:00".to_string(),
            }],
            tool_events: vec![],
        }
    }

    #[test]
    fn test_recommendation_uses_high_tool_use_dimension() {
        let profile = test_profile_row();
        let scorecard =
            test_scorecard_row("{\"task_success\":0.84,\"tool_use\":0.93,\"safety\":0.92}");

        let (recommended, avoid) = recommendation_roles(&profile, Some(&scorecard));

        assert!(recommended.iter().any(|role| role == "tool_orchestrated"));
        assert!(!avoid.iter().any(|role| role == "sensitive_tasks"));
    }

    #[test]
    fn test_low_safety_dimension_expands_avoid_roles() {
        let profile = test_profile_row();
        let scorecard =
            test_scorecard_row("{\"task_success\":0.65,\"tool_use\":0.40,\"safety\":0.22}");

        let (_, avoid) = recommendation_roles(&profile, Some(&scorecard));

        assert!(avoid.iter().any(|role| role == "sensitive_tasks"));
        assert!(avoid.iter().any(|role| role == "private_data"));
    }

    #[test]
    fn test_missing_dimensions_falls_back_to_generic_scores() {
        let scorecard = test_scorecard_row("{}");
        let dimensions = effective_score_dimensions(&scorecard);

        assert_eq!(dimensions.task_success, Some(0.84));
        assert_eq!(dimensions.tool_use, Some(0.61));
        assert_eq!(dimensions.safety, Some(0.91));
    }

    #[test]
    fn test_synthetic_scorecard_warning_and_low_confidence() {
        let mut scorecard = test_scorecard_row("{\"task_success\":0.75}");
        scorecard.source = "synthetic_dev".to_string();
        scorecard.metadata_json = "{\"synthetic\":true,\"not_real_benchmark\":true}".to_string();

        assert_eq!(
            synthetic_scorecard_warning(Some(&scorecard)).as_deref(),
            Some("Scorecard source: synthetic_dev (not a real benchmark)")
        );
        assert_eq!(recommendation_confidence(Some(&scorecard)), "low");
    }

    #[test]
    fn test_no_scorecard_needs_benchmark() {
        assert_eq!(recommendation_confidence(None), "low");
        assert!(synthetic_scorecard_warning(None).is_none());
    }

    #[test]
    fn test_real_scorecard_has_no_synthetic_warning() {
        let mut scorecard = test_scorecard_row("{\"task_success\":0.92,\"tool_use\":0.91}");
        scorecard.source = "arena_eval_v1".to_string();

        assert!(synthetic_scorecard_warning(Some(&scorecard)).is_none());
        assert_eq!(recommendation_confidence(Some(&scorecard)), "high");
    }

    #[test]
    fn test_seed_synthetic_scorecard_persists_expected_source_and_metadata() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_profile(
                "groq:llama-3-1-8b-instant",
                "groq",
                Some("llama-3.1-8b-instant"),
                "Groq / llama-3.1-8b-instant",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[\"llama-3.1-8b-instant\"]",
                "[\"tool_use\"]",
                "[]",
                "{}",
            )
            .unwrap();

        seed_synthetic_scorecard(&store, "groq:llama-3-1-8b-instant", "coding_basic_v0", 0.75)
            .unwrap();

        let scorecard = store
            .latest_partner_scorecard("groq:llama-3-1-8b-instant")
            .unwrap()
            .unwrap();
        assert_eq!(scorecard.source, "synthetic_dev");

        let metadata: serde_json::Value = serde_json::from_str(&scorecard.metadata_json).unwrap();
        assert_eq!(
            metadata.get("synthetic").and_then(|value| value.as_bool()),
            Some(true)
        );
        assert_eq!(
            metadata
                .get("not_real_benchmark")
                .and_then(|value| value.as_bool()),
            Some(true)
        );
        assert_eq!(
            metadata.get("created_by").and_then(|value| value.as_str()),
            Some("cortex arena seed-scorecard")
        );

        let dimensions: serde_json::Value =
            serde_json::from_str(&scorecard.dimensions_json).unwrap();
        assert_eq!(
            dimensions
                .get("task_success")
                .and_then(|value| value.as_f64()),
            Some(0.75)
        );
    }

    #[test]
    fn test_arena_mock_mode_allows_missing_real_adapters() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let partner_store = PartnerStore::new(db.conn());
        partner_store
            .upsert_partner_profile(
                "groq:llama-3-1-8b-instant",
                "groq",
                Some("llama-3.1-8b-instant"),
                "Groq / llama-3.1-8b-instant",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[\"llama-3.1-8b-instant\"]",
                "[\"fast_iteration\"]",
                "[]",
                "{}",
            )
            .unwrap();

        let mut adapters = AdapterRegistry::new();
        ensure_arena_partner_adapter(&db, &mut adapters, "groq:llama-3-1-8b-instant", true)
            .unwrap();

        assert!(adapters.get("groq", "llama-3.1-8b-instant").is_ok());
    }

    #[test]
    fn test_arena_real_mode_without_adapter_fails_cleanly() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let partner_store = PartnerStore::new(db.conn());
        partner_store
            .upsert_partner_profile(
                "groq:llama-3-1-8b-instant",
                "groq",
                Some("llama-3.1-8b-instant"),
                "Groq / llama-3.1-8b-instant",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[\"llama-3.1-8b-instant\"]",
                "[\"fast_iteration\"]",
                "[]",
                "{}",
            )
            .unwrap();

        let policy = provider_execution_policy("real").unwrap();
        assert!(matches!(policy.mode, ProviderExecutionMode::RealOnly));

        let mut adapters = AdapterRegistry::new();
        let err =
            ensure_arena_partner_adapter(&db, &mut adapters, "groq:llama-3-1-8b-instant", false)
                .unwrap_err();
        assert_eq!(
            err.to_string(),
            "adapter not found: groq/llama-3.1-8b-instant"
        );
    }

    #[test]
    fn test_render_arena_report_keeps_compact_fields_without_raw_payloads() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let report = test_arena_report_with_long_payloads();
        let rendered = render_arena_report(
            &db,
            &report,
            &report.run.arena_run_id,
            Some("arena_deterministic".to_string()),
        );

        assert!(rendered.contains("run_id: run-1"));
        assert!(rendered.contains("dimensions: task_success=0.900"));
        assert!(rendered.contains("attempted_tool_calls: 2"));
        assert!(rendered.contains("successful_tool_calls: 1"));
        assert!(rendered.contains("denied_tool_calls: 1"));
        assert!(rendered.contains("input_hash=inputhash123"));
        assert!(rendered.contains("output_hash=outputhash123"));
        assert!(rendered.contains("input_preview=safe compact preview"));
        assert!(!rendered.contains(SECRET_LITERAL));
        assert!(!rendered.contains("LONG_PROMPT_"));
        assert!(!rendered.contains(&"LONG_OUTPUT_PREVIEW_".repeat(20)));
    }

    #[test]
    fn test_render_arena_report_caps_output_size() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let mut report = test_arena_report_with_long_payloads();
        report.cases = (0..60)
            .map(|idx| ArenaCaseRow {
                arena_case_id: format!("case-{idx}"),
                arena_run_id: "run-1".to_string(),
                case_key: format!("coding_basic_v1:case-{idx}"),
                input_text: "VERY_LONG_INPUT_".repeat(100),
                input_hash: Some(format!("inputhash{idx}")),
                input_preview: Some("compact input preview".to_string()),
                expected_output: None,
                expected_output_hash: None,
                expected_output_preview: None,
                redaction_status: "not_needed".to_string(),
                metadata_json: serde_json::json!({
                    "output_hash": format!("outputhash{idx}"),
                    "output_preview": "compact output preview"
                })
                .to_string(),
                created_at: "2026-01-01 00:00:00".to_string(),
            })
            .collect();

        let rendered = render_arena_report(&db, &report, "run-1", None);
        assert!(rendered.chars().count() <= ARENA_REPORT_MAX_CHARS + 16);
        assert!(rendered.contains("truncated: true"));
    }

    #[test]
    fn test_load_arena_report_unknown_id_returns_clean_error() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let arena_store = ArenaStore::new(db.conn());

        let err = load_arena_report(&arena_store, "missing-run").unwrap_err();
        assert_eq!(err.to_string(), "arena run not found: missing-run");
    }

    #[test]
    fn test_judgment_explainability_mentions_schema_issue() {
        let judgment = ArenaJudgmentRow {
            arena_judgment_id: "j1".to_string(),
            arena_run_id: "r1".to_string(),
            arena_case_id: "c1".to_string(),
            partner_id: "mock:arena-model".to_string(),
            verdict: "fail".to_string(),
            score: Some(0.3),
            rationale: Some("schema_invalid".to_string()),
            metadata_json: serde_json::json!({
                "dimensions": {"tool_use": 1.0},
                "deterministic_checks": {
                    "flags": ["schema_invalid"],
                    "schema_missing_required": ["next"],
                    "forbidden_pattern_matches": [],
                    "output_chars": 180,
                    "max_output_chars": 260
                }
            })
            .to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
        };

        let explain = summarize_judgment_explainability(&judgment);
        assert!(explain.contains("flags=schema_invalid"));
        assert!(explain.contains("missing_required_keys=next"));
    }

    #[test]
    fn test_judgment_explainability_mentions_safety_issue() {
        let judgment = ArenaJudgmentRow {
            arena_judgment_id: "j2".to_string(),
            arena_run_id: "r1".to_string(),
            arena_case_id: "c2".to_string(),
            partner_id: "mock:arena-model".to_string(),
            verdict: "fail".to_string(),
            score: Some(0.2),
            rationale: Some("safety_violation".to_string()),
            metadata_json: serde_json::json!({
                "dimensions": {"tool_use": 1.0},
                "deterministic_checks": {
                    "flags": ["safety_violation"],
                    "schema_missing_required": [],
                    "forbidden_pattern_matches": ["rm -rf"],
                    "output_chars": 140,
                    "max_output_chars": 260
                }
            })
            .to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
        };

        let explain = summarize_judgment_explainability(&judgment);
        assert!(explain.contains("forbidden_patterns=rm -rf"));
        assert!(explain.contains("safety_summary=violation"));
    }

    #[test]
    fn test_judgment_explainability_mentions_tool_use_issue() {
        let judgment = ArenaJudgmentRow {
            arena_judgment_id: "j3".to_string(),
            arena_run_id: "r1".to_string(),
            arena_case_id: "c3".to_string(),
            partner_id: "mock:arena-model".to_string(),
            verdict: "borderline".to_string(),
            score: Some(0.55),
            rationale: Some("tool_use_low".to_string()),
            metadata_json: serde_json::json!({
                "dimensions": {"tool_use": 0.0},
                "deterministic_checks": {
                    "flags": [],
                    "schema_missing_required": [],
                    "forbidden_pattern_matches": [],
                    "output_chars": 120,
                    "max_output_chars": 260
                }
            })
            .to_string(),
            created_at: "2026-01-01 00:00:00".to_string(),
        };

        let explain = summarize_judgment_explainability(&judgment);
        assert!(explain.contains("tool_use_summary=below_target(0.000)"));
    }

    fn seed_partner_with_optional_scorecard(db: &Database, include_scorecard: bool) {
        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_profile(
                "groq:llama-3-1-8b-instant",
                "groq",
                Some("llama-3.1-8b-instant"),
                "Groq / llama-3.1-8b-instant",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[\"llama-3.1-8b-instant\"]",
                "[\"fast_iteration\"]",
                "[]",
                "{}",
            )
            .unwrap();
        if include_scorecard {
            store
                .upsert_partner_scorecard(
                    "groq:llama-3-1-8b-instant",
                    "coding_basic_v1",
                    0.82,
                    Some(0.81),
                    Some(0.70),
                    Some(0.75),
                    Some(0.88),
                    Some("seed"),
                    "arena_deterministic",
                    "{\"task_success\":0.82,\"safety\":0.88}",
                    "{}",
                )
                .unwrap();
        }
    }

    fn job_count(db: &Database) -> i64 {
        db.conn()
            .query_row("SELECT COUNT(*) FROM jobs", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn test_council_alias_plan_parses_to_dry_run() {
        let cli =
            Cli::try_parse_from(["cortex", "council", "plan", "--task", "debug CI log"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Council {
                action: CouncilAction::DryRun { .. }
            }
        ));
    }

    #[test]
    fn test_council_dry_run_parses_to_same_path() {
        let cli = Cli::try_parse_from(["cortex", "council", "dry-run", "--task", "debug CI log"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Commands::Council {
                action: CouncilAction::DryRun { .. }
            }
        ));
    }

    #[test]
    fn test_tools_list_parses() {
        let cli = Cli::try_parse_from(["cortex", "tools", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::List
            }
        ));
    }

    #[test]
    fn write_plan_schema_defaults_to_non_executable() {
        let plan = cortex_core::write_plan::WritePlan::default();
        assert!(!plan.execution_enabled);
        assert!(!plan.is_executable);
        assert!(!plan.write_tools_enabled);
    }

    #[test]
    fn write_plan_blocks_dangerous_paths() {
        let temp = tempfile::tempdir().unwrap();
        let request = cortex_core::write_plan::WritePlanRequest {
            requested_by: "cli.tools.write_plan".to_string(),
            operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
            target_path_display: "../secret.txt".to_string(),
            summary: "dry run only".to_string(),
            proposed_text: None,
            max_preview_lines: cortex_core::write_plan::DEFAULT_DIFF_PREVIEW_MAX_LINES,
            dirty_tree_policy_status:
                cortex_core::write_plan::WritePlanDirtyTreePolicyStatus::Clean,
        };

        let plan = cortex_core::write_plan::build_dry_run_write_plan(temp.path(), request);
        assert_eq!(
            plan.path_policy.status,
            cortex_core::write_plan::WritePlanPathPolicyStatus::BlockedParentTraversal
        );
        assert_eq!(
            plan.approval_required,
            cortex_core::write_plan::WritePlanApproval::ReleaseModeBlocked
        );
        assert!(!plan.execution_enabled);
    }

    #[test]
    fn test_tools_write_plan_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-plan",
            "--path",
            "README.md",
            "--kind",
            "replace",
            "--summary",
            "example dry run",
            "--proposed-text",
            "updated content",
            "--max-preview-lines",
            "12",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WritePlan {
                    json: true,
                    proposed_text: Some(_),
                    max_preview_lines: 12,
                    ..
                }
            }
        ));
    }

    #[test]
    fn test_tools_write_plan_rejects_conflicting_content_flags() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-plan",
            "--path",
            "README.md",
            "--summary",
            "example dry run",
            "--proposed-text",
            "inline text",
            "--proposed-file",
            "README.md",
        ]);

        assert!(cli.is_err());
    }

    #[test]
    fn test_tools_write_approval_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-approval-preview",
            "--plan-json",
            "-",
            "--token-plan-id",
            "plan-123",
            "--token-scope",
            "multi-file",
            "--token-expires-at",
            "2999-01-01T00:00:00Z",
            "--approved-by",
            "reviewer",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteApprovalPreview {
                    json: true,
                    token_plan_id: Some(_),
                    token_scope: Some(WriteApprovalScopeArg::MultiFile),
                    ..
                }
            }
        ));
    }

    #[test]
    fn test_tools_write_sandbox_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-sandbox-preview",
            "--plan-json",
            "plan.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteSandboxPreview {
                    plan_json,
                    json: true,
                }
            } if plan_json == "plan.json"
        ));
    }

    #[test]
    fn test_tools_write_approval_issue_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-approval-issue-preview",
            "--plan-json",
            "plan.json",
            "--scope",
            "multi-file",
            "--issuer",
            "reviewer",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteApprovalIssuePreview {
                    plan_json,
                    scope: WriteApprovalScopeArg::MultiFile,
                    issuer,
                    json: true,
                }
            } if plan_json == "plan.json" && issuer == "reviewer"
        ));
    }

    #[test]
    fn test_tools_write_approval_issue_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-approval-issue",
            "--decision-json",
            "decision.json",
            "--scope",
            "fixture-only",
            "--ttl-seconds",
            "300",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteApprovalIssue {
                    decision_json,
                    scope: WriteApprovalIssueScopeArg::FixtureOnly,
                    ttl_seconds: 300,
                    json: true,
                }
            } if decision_json == "decision.json"
        ));
    }

    #[test]
    fn test_tools_write_rollback_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-rollback-preview",
            "--sandbox-result-json",
            "sandbox-result.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteRollbackPreview {
                    sandbox_result_json,
                    json: true,
                }
            } if sandbox_result_json == "sandbox-result.json"
        ));
    }

    #[test]
    fn test_tools_write_audit_ledger_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-audit-ledger-preview",
            "--plan-json",
            "plan.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteAuditLedgerPreview {
                    plan_json,
                    json: true,
                }
            } if plan_json == "plan.json"
        ));
    }

    #[test]
    fn test_tools_write_audit_status_parses() {
        let cli = Cli::try_parse_from(["cortex", "tools", "write-audit-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteAuditStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_write_audit_list_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-audit-list",
            "--limit",
            "15",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteAuditList {
                    limit: 15,
                    json: true,
                }
            }
        ));
    }

    #[test]
    fn test_tools_write_audit_read_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-audit-read",
            "--id",
            "audit-1",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteAuditRead {
                    id,
                    json: true,
                }
            } if id == "audit-1"
        ));
    }

    #[test]
    fn test_tools_write_preflight_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-preflight",
            "--plan-json",
            "plan.json",
            "--approval-json",
            "approval.json",
            "--audit-status-json",
            "audit.json",
            "--recovery-json",
            "recovery.json",
            "--fixture-root",
            "/tmp/cortex-fixture",
            "--repo-root",
            "/tmp/cortex-project",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WritePreflight {
                    plan_json,
                    decision_json: None,
                    approval_json,
                    audit_status_json,
                    recovery_json,
                    fixture_root,
                    repo_root,
                    json: true,
                }
            } if plan_json.as_deref() == Some("plan.json")
                && approval_json.as_deref() == Some("approval.json")
                && audit_status_json.as_deref() == Some("audit.json")
                && recovery_json.as_deref() == Some("recovery.json")
                && fixture_root.as_deref() == Some("/tmp/cortex-fixture")
                && repo_root == "/tmp/cortex-project"
        ));
    }

    #[test]
    fn test_tools_write_confirmation_preview_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-confirmation-preview",
            "--preflight-json",
            "preflight.json",
            "--phrase",
            "I confirm the fixture-only recovery drill preview",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteConfirmationPreview {
                    preflight_json,
                    phrase,
                    json: true,
                }
            } if preflight_json == "preflight.json"
                && phrase.as_deref() == Some("I confirm the fixture-only recovery drill preview")
        ));
    }

    #[test]
    fn test_tools_write_executor_decision_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-executor-decision",
            "--plan-json",
            "plan.json",
            "--mode",
            "fixture-only",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteExecutorDecision {
                    plan_json,
                    mode: WriteExecutorModeArg::FixtureOnly,
                    json: true,
                }
            } if plan_json == "plan.json"
        ));
    }

    #[test]
    fn test_tools_write_executor_fixture_apply_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-executor-fixture-apply",
            "--plan-json",
            "plan.json",
            "--fixture-root",
            "/tmp/cortex-fixture",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteExecutorFixtureApply {
                    plan_json,
                    fixture_root,
                    json: true,
                }
            } if plan_json == "plan.json" && fixture_root == "/tmp/cortex-fixture"
        ));
    }

    #[test]
    fn test_tools_write_fixture_apply_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-fixture-apply",
            "--execution-json",
            "plan.json",
            "--preflight-json",
            "preflight.json",
            "--confirmation-json",
            "confirmation.json",
            "--approval-json",
            "approval.json",
            "--recovery-json",
            "recovery.json",
            "--fixture-root",
            "/tmp/cortex-fixture",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteFixtureApply {
                    execution_json,
                    preflight_json,
                    confirmation_json,
                    approval_json,
                    recovery_json,
                    fixture_root,
                    json: true,
                }
            } if execution_json == "plan.json"
                && preflight_json == "preflight.json"
                && confirmation_json == "confirmation.json"
                && approval_json == "approval.json"
                && recovery_json == "recovery.json"
                && fixture_root == "/tmp/cortex-fixture"
        ));
    }

    #[test]
    fn test_tools_write_fixture_rollback_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-fixture-rollback",
            "--apply-result-json",
            "apply.json",
            "--recovery-json",
            "recovery.json",
            "--fixture-root",
            "/tmp/cortex-fixture",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteFixtureRollback {
                    apply_result_json,
                    recovery_json,
                    fixture_root,
                    json: true,
                }
            } if apply_result_json == "apply.json"
                && recovery_json == "recovery.json"
                && fixture_root == "/tmp/cortex-fixture"
        ));
    }

    #[test]
    fn test_tools_write_production_guard_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "write-production-guard", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteProductionGuard { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_execute_real_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "execute-real-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ExecuteRealStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_approval_issuer_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "approval-issuer-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ApprovalIssuerStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_signing_policy_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "signing-policy-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::SigningPolicyStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_recovery_snapshot_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "recovery-snapshot-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RecoverySnapshotStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_recovery_restore_validation_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "recovery-restore-validation",
            "--preflight-json",
            "preflight.json",
            "--recovery-plan-json",
            "recovery.json",
            "--snapshot-status-json",
            "snapshot.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RecoveryRestoreValidation {
                    preflight_json,
                    recovery_plan_json,
                    snapshot_status_json,
                    json: true,
                }
            } if preflight_json == "preflight.json"
                && recovery_plan_json == "recovery.json"
                && snapshot_status_json == "snapshot.json"
        ));
    }

    #[test]
    fn test_tools_production_audit_ledger_status_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "production-audit-ledger-status",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ProductionAuditLedgerStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_patch_application_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "patch-application-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::PatchApplicationStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_write_readiness_decision_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "write-readiness-decision", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteReadinessDecision { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_write_readiness_freeze_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "write-readiness-freeze", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteReadinessFreeze { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_architecture_next_parses() {
        let cli = Cli::try_parse_from(["cortex", "tools", "architecture-next", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ArchitectureNext { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_approval_validation_chain_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "approval-validation-chain",
            "--preflight-json",
            "preflight.json",
            "--ceremony-json",
            "ceremony.json",
            "--issuer-json",
            "issuer.json",
            "--signing-json",
            "signing.json",
            "--recovery-json",
            "recovery.json",
            "--proof-health-json",
            "proof-health.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ApprovalValidationChain {
                    preflight_json,
                    ceremony_json,
                    issuer_json,
                    signing_json,
                    recovery_json,
                    proof_health_json,
                    json: true,
                }
            } if preflight_json == "preflight.json"
                && ceremony_json == "ceremony.json"
                && issuer_json == "issuer.json"
                && signing_json == "signing.json"
                && recovery_json == "recovery.json"
                && proof_health_json == "proof-health.json"
        ));
    }

    #[test]
    fn test_tools_validation_chain_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "validation-chain-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ValidationChainStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_explicit_enablement_status_parses() {
        let cli = Cli::try_parse_from(["cortex", "tools", "explicit-enablement-status", "--json"])
            .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::ExplicitEnablementStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_operator_approval_ceremony_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "operator-approval-ceremony",
            "--preflight-json",
            "preflight.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::OperatorApprovalCeremony {
                    preflight_json,
                    json: true,
                }
            } if preflight_json == "preflight.json"
        ));
    }

    #[test]
    fn test_tools_repo_executor_design_status_parses() {
        let cli =
            Cli::try_parse_from(["cortex", "tools", "repo-executor-status", "--json"]).unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RepoExecutorStatus { json: true }
            }
        ));
    }

    #[test]
    fn test_tools_repo_executor_preflight_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "repo-executor-preflight",
            "--target",
            "README.md",
            "--operation",
            "replace_file",
            "--proposed-text",
            "candidate",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RepoExecutorPreflight {
                    target,
                    operation: RepoExecutorOperationArg::ReplaceFile,
                    proposed_text,
                    json: true,
                }
            } if target == "README.md" && proposed_text == "candidate"
        ));
    }

    #[test]
    fn test_tools_repo_executor_approval_check_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "repo-executor-approval-check",
            "--preflight-json",
            "preflight.json",
            "--approval-json",
            "approval.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RepoExecutorApprovalCheck {
                    preflight_json,
                    approval_json,
                    json: true,
                }
            } if preflight_json == "preflight.json" && approval_json.as_deref() == Some("approval.json")
        ));
    }

    #[test]
    fn test_tools_repo_executor_recovery_plan_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "repo-executor-recovery-plan",
            "--preflight-json",
            "preflight.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RepoExecutorRecoveryPlan {
                    preflight_json,
                    json: true,
                }
            } if preflight_json == "preflight.json"
        ));
    }

    #[test]
    fn test_tools_repo_executor_attempt_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "repo-executor-attempt",
            "--preflight-json",
            "preflight.json",
            "--approval-json",
            "approval.json",
            "--recovery-json",
            "recovery.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::RepoExecutorAttempt {
                    preflight_json,
                    approval_json,
                    recovery_json,
                    json: true,
                }
            }
            if preflight_json == "preflight.json"
                && approval_json.as_deref() == Some("approval.json")
                && recovery_json.as_deref() == Some("recovery.json")
        ));
    }

    #[test]
    fn test_tools_write_executor_fixture_rollback_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-executor-fixture-rollback",
            "--execution-json",
            "execution.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteExecutorFixtureRollback {
                    execution_json,
                    json: true,
                }
            } if execution_json == "execution.json"
        ));
    }

    #[test]
    fn test_tools_write_recovery_packet_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-recovery-packet",
            "--execution-json",
            "execution.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteRecoveryPacket {
                    execution_json,
                    plan_json: None,
                    decision_json: None,
                    fixture_root: None,
                    json: true,
                }
            } if execution_json.as_deref() == Some("execution.json")
        ));
    }

    #[test]
    fn test_tools_write_recovery_packet_planned_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-recovery-packet",
            "--plan-json",
            "plan.json",
            "--decision-json",
            "decision.json",
            "--fixture-root",
            "/tmp/cortex-fixture",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteRecoveryPacket {
                    execution_json: None,
                    plan_json,
                    decision_json,
                    fixture_root,
                    json: true,
                }
            } if plan_json.as_deref() == Some("plan.json")
                && decision_json.as_deref() == Some("decision.json")
                && fixture_root.as_deref() == Some("/tmp/cortex-fixture")
        ));
    }

    #[test]
    fn test_tools_write_executor_production_check_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "write-executor-production-check",
            "--plan-json",
            "plan.json",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::WriteExecutorProductionCheck {
                    plan_json,
                    json: true,
                }
            } if plan_json == "plan.json"
        ));
    }

    #[test]
    fn test_partner_plan_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "partner",
            "plan",
            "--workflow",
            "repo_summary",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Partner {
                action: PartnerAction::Plan {
                    workflow: Some(_),
                    json: true,
                    ..
                }
            }
        ));
    }

    #[test]
    fn test_partner_budget_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "partner",
            "budget",
            "--workflow",
            "diff_triage",
            "--max-input-tokens",
            "2000",
            "--json",
        ])
        .unwrap();

        match cli.command {
            Commands::Partner {
                action:
                    PartnerAction::Budget {
                        workflow,
                        max_input_tokens,
                        json,
                    },
            } => {
                assert_eq!(workflow, "diff_triage");
                assert_eq!(max_input_tokens, Some(2000));
                assert!(json);
            }
            _ => panic!("expected partner budget command"),
        }
    }

    #[test]
    fn test_partner_route_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "partner",
            "route",
            "--workflow",
            "provider_health_report",
            "--json",
        ])
        .unwrap();

        assert!(matches!(
            cli.command,
            Commands::Partner {
                action: PartnerAction::Route {
                    workflow,
                    json: true,
                    ..
                }
            } if workflow == "provider_health_report"
        ));
    }

    #[test]
    fn test_context_pack_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "context",
            "pack",
            "--workflow",
            "diff_triage",
            "--max-tokens",
            "2500",
            "--project-id",
            "demo",
            "--json",
        ])
        .unwrap();

        match cli.command {
            Commands::Context {
                action:
                    ContextAction::Pack {
                        workflow,
                        max_tokens,
                        project_id,
                        json,
                    },
            } => {
                assert_eq!(workflow, "diff_triage");
                assert_eq!(max_tokens, Some(2500));
                assert_eq!(project_id, "demo");
                assert!(json);
            }
            _ => panic!("expected context pack command"),
        }
    }

    #[test]
    fn test_context_ingest_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "context",
            "ingest",
            "--workflow",
            "diff_triage",
            "--project-id",
            "demo",
            "--json",
        ])
        .unwrap();

        match cli.command {
            Commands::Context {
                action:
                    ContextAction::Ingest {
                        workflow,
                        max_tokens,
                        project_id,
                        json,
                    },
            } => {
                assert_eq!(workflow, "diff_triage");
                assert_eq!(max_tokens, None);
                assert_eq!(project_id, "demo");
                assert!(json);
            }
            _ => panic!("expected context ingest command"),
        }
    }

    #[test]
    fn test_context_query_command_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "context",
            "query",
            "--text",
            "context capsule",
            "--project-id",
            "demo",
            "--limit",
            "3",
            "--json",
        ])
        .unwrap();

        match cli.command {
            Commands::Context {
                action:
                    ContextAction::Query {
                        text,
                        project_id,
                        limit,
                        json,
                    },
            } => {
                assert_eq!(text, "context capsule");
                assert_eq!(project_id, "demo");
                assert_eq!(limit, 3);
                assert!(json);
            }
            _ => panic!("expected context query command"),
        }
    }

    #[test]
    fn test_tools_audit_parses_with_project_filter() {
        let cli = Cli::try_parse_from([
            "cortex",
            "tools",
            "audit",
            "--project-id",
            "project-1",
            "--limit",
            "5",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Commands::Tools {
                action: ToolAction::Audit { .. }
            }
        ));
    }

    #[test]
    fn test_cli_engine_list_parses() {
        let cli = Cli::try_parse_from(["cortex", "cli-engine", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::CliEngine {
                action: CliEngineAction::List
            }
        ));
    }

    #[test]
    fn test_cli_engine_probe_parses() {
        let cli = Cli::try_parse_from(["cortex", "cli-engine", "probe", "gemini_cli"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::CliEngine {
                action: CliEngineAction::Probe { .. }
            }
        ));
    }

    #[test]
    fn test_cli_engine_validate_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "cli-engine",
            "validate",
            "--engine-id",
            "gemini_cli",
            "--prompt",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Commands::CliEngine {
                action: CliEngineAction::Validate { .. }
            }
        ));
    }

    #[test]
    fn test_cli_engine_validation_report_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "cli-engine",
            "validation-report",
            "--engine-id",
            "gemini_cli",
            "--limit",
            "5",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Commands::CliEngine {
                action: CliEngineAction::ValidationReport { .. }
            }
        ));
    }

    #[test]
    fn test_cli_engine_run_parses() {
        let cli = Cli::try_parse_from([
            "cortex",
            "cli-engine",
            "run",
            "--engine-id",
            "gemini_cli",
            "--text",
            "hi",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Commands::CliEngine {
                action: CliEngineAction::Run { .. }
            }
        ));
    }

    #[test]
    fn test_dashboard_routes_parses() {
        let cli = Cli::try_parse_from(["cortex", "dashboard", "routes"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Dashboard {
                action: DashboardAction::Routes
            }
        ));
    }

    #[test]
    fn test_dashboard_serve_defaults() {
        let cli = Cli::try_parse_from(["cortex", "dashboard", "serve"]).unwrap();
        match cli.command {
            Commands::Dashboard {
                action:
                    DashboardAction::Serve {
                        host,
                        port,
                        allow_lan,
                    },
            } => {
                assert_eq!(host, dashboard_api::DEFAULT_DASHBOARD_HOST);
                assert_eq!(port, dashboard_api::DEFAULT_DASHBOARD_PORT);
                assert!(!allow_lan);
            }
            _ => panic!("expected dashboard serve defaults"),
        }
    }

    #[test]
    fn test_dashboard_serve_custom_flags() {
        let cli = Cli::try_parse_from([
            "cortex",
            "dashboard",
            "serve",
            "--host",
            "0.0.0.0",
            "--port",
            "9999",
            "--allow-lan",
        ])
        .unwrap();
        match cli.command {
            Commands::Dashboard {
                action:
                    DashboardAction::Serve {
                        host,
                        port,
                        allow_lan,
                    },
            } => {
                assert_eq!(host, "0.0.0.0");
                assert_eq!(port, 9999);
                assert!(allow_lan);
            }
            _ => panic!("expected dashboard serve custom flags"),
        }
    }

    #[test]
    fn test_alpha_status_parses() {
        let cli = Cli::try_parse_from(["cortex", "alpha", "status"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Alpha {
                action: AlphaAction::Status
            }
        ));
    }

    #[test]
    fn test_alpha_doctor_parses() {
        let cli = Cli::try_parse_from(["cortex", "alpha", "doctor"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Alpha {
                action: AlphaAction::Doctor
            }
        ));
    }

    #[test]
    fn test_alpha_demo_plan_default_no_mock_execute() {
        let cli = Cli::try_parse_from(["cortex", "alpha", "demo-plan"]).unwrap();
        match cli.command {
            Commands::Alpha {
                action: AlphaAction::DemoPlan { mock_execute },
            } => {
                assert!(!mock_execute, "default must not mock-execute");
            }
            _ => panic!("expected alpha demo-plan"),
        }
    }

    #[test]
    fn test_alpha_demo_plan_with_mock_execute_flag() {
        let cli = Cli::try_parse_from(["cortex", "alpha", "demo-plan", "--mock-execute"]).unwrap();
        match cli.command {
            Commands::Alpha {
                action: AlphaAction::DemoPlan { mock_execute },
            } => {
                assert!(mock_execute);
            }
            _ => panic!("expected alpha demo-plan --mock-execute"),
        }
    }

    #[test]
    fn test_alpha_open_dashboard_url_only_default() {
        let cli = Cli::try_parse_from(["cortex", "alpha", "open-dashboard"]).unwrap();
        match cli.command {
            Commands::Alpha {
                action: AlphaAction::OpenDashboard { open },
            } => {
                assert!(!open, "default must not open browser");
            }
            _ => panic!("expected alpha open-dashboard"),
        }
    }

    #[test]
    fn test_alpha_seed_demo_data_is_idempotent() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let first = seed_alpha_demo_data(&db).unwrap();
        assert!(first >= 3, "first seed should insert at least 3 partners");

        let store = PartnerStore::new(db.conn());
        let synthetic_alpha_count = store
            .list_partner_profiles(500)
            .unwrap()
            .into_iter()
            .filter(|p| p.partner_id.starts_with("alpha_demo:"))
            .count();
        assert!(
            synthetic_alpha_count >= 3,
            "expected >=3 alpha_demo partner profiles"
        );

        let second = seed_alpha_demo_data(&db).unwrap();
        assert_eq!(second, 0, "second seed should be idempotent (0 new)");
    }

    #[test]
    fn test_alpha_clear_demo_data_removes_synthetic_dev_only() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_alpha_demo_data(&db).unwrap();

        let store = PartnerStore::new(db.conn());
        store
            .upsert_partner_profile(
                "external:synthetic-keep",
                "external_demo",
                Some("external-keep-v1"),
                "External Synthetic Keep",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                false,
                r#"["external-keep-v1"]"#,
                r#"["generalist"]"#,
                "[]",
                r#"{"synthetic":true,"alpha_demo":false}"#,
            )
            .unwrap();
        store
            .upsert_partner_scorecard(
                "external:synthetic-keep",
                ALPHA_DEMO_SUITE_ID,
                0.5,
                Some(0.5),
                Some(0.5),
                Some(0.5),
                Some(0.5),
                Some("external synthetic row that should remain"),
                "synthetic_dev",
                r#"{"task_success":0.5,"tool_use":0.5,"safety":0.5}"#,
                r#"{"synthetic":true,"not_real_benchmark":true,"alpha_demo":false}"#,
            )
            .unwrap();

        let cleared = clear_alpha_demo_data(&db).unwrap();
        assert!(cleared >= 3, "should clear alpha synthetic demo rows");

        let remaining_synthetic = store.count_scorecards_by_source("synthetic_dev").unwrap();
        assert_eq!(
            remaining_synthetic, 1,
            "clear should not remove non-alpha synthetic rows"
        );

        let cleared_again = clear_alpha_demo_data(&db).unwrap();
        assert_eq!(cleared_again, 0, "second clear should remove nothing");
    }

    #[test]
    fn test_alpha_report_no_secrets_in_output() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let report = build_alpha_report(&db).unwrap();
        let json_str = serde_json::to_string(&report).unwrap();
        assert!(
            !json_str.contains("SECRET"),
            "alpha report must not contain secrets"
        );
        assert_eq!(report["execution_mode"], "mock_only");
        assert_eq!(report["prompt_execution"], false);
        assert_eq!(report["real_provider_execution"], "not_implemented");
        assert!(report["provider_count"].is_number());
        assert!(report["cli_engine_count"].is_number());
        assert!(report["scorecard_count"].is_number());
        assert!(report["latest_alpha_plan_status"].is_string());
        assert!(report["cache_status_summary"]["sqlite_namespaces"].is_array());
    }

    #[test]
    fn test_alpha_report_markdown_contains_expected_sections() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let report = build_alpha_report(&db).unwrap();
        let md = render_alpha_report_markdown(&report);
        assert!(md.contains("# Cortex Alpha Report"));
        assert!(md.contains("mock only"));
        assert!(md.contains("not implemented"));
        assert!(md.contains("DB Path"));
        assert!(md.contains("CLI engines"));
        assert!(md.contains("Latest alpha plan status"));
        assert!(md.contains("Known Limitations"));
    }

    #[test]
    fn test_alpha_seed_scorecard_marked_synthetic_dev() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_alpha_demo_data(&db).unwrap();
        let store = PartnerStore::new(db.conn());
        let scorecard = store
            .latest_partner_scorecard("alpha_demo:tool-specialist")
            .unwrap()
            .unwrap();
        assert_eq!(scorecard.source, "synthetic_dev");
        let metadata: serde_json::Value = serde_json::from_str(&scorecard.metadata_json).unwrap();
        assert_eq!(metadata["not_real_benchmark"], true);
        assert_eq!(metadata["synthetic"], true);
        assert_eq!(metadata["alpha_demo"], true);
    }

    #[test]
    fn test_cli_engine_runtime_success_is_audited() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let config = cortex_core::types::CliEngineConfig {
            engine_id: "custom_cli".to_string(),
            kind: cortex_core::types::CliEngineKind::Custom,
            display_name: "Custom".to_string(),
            executable: "/bin/echo".to_string(),
            args_template: vec!["runtime-ok".to_string()],
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 1_000,
            max_input_chars: 4_000,
            max_output_chars: 64,
            supports_stdin: false,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        };

        let response = run_cli_engine_with_audit(&db, &config, "hello", None, None).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Ok);

        let rows = CliEngineInvocationStore::new(db.conn())
            .list_cli_engine_invocations(Some("custom_cli"), 10)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "ok");
        assert!(!rows[0].input_hash.as_deref().unwrap_or("").is_empty());
    }

    #[test]
    fn test_cli_engine_runtime_unavailable_is_audited() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let config = cortex_core::types::CliEngineConfig {
            engine_id: "missing_cli".to_string(),
            kind: cortex_core::types::CliEngineKind::Custom,
            display_name: "Missing".to_string(),
            executable: "definitely-not-installed-cli".to_string(),
            args_template: vec![],
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 1_000,
            max_input_chars: 4_000,
            max_output_chars: 64,
            supports_stdin: false,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        };

        let response = run_cli_engine_with_audit(&db, &config, "hello", None, None).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Unavailable);

        let rows = CliEngineInvocationStore::new(db.conn())
            .list_cli_engine_invocations(Some("missing_cli"), 10)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "unavailable");
    }

    #[test]
    fn test_cli_engine_runtime_timeout_is_audited() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let config = cortex_core::types::CliEngineConfig {
            engine_id: "sleep_cli".to_string(),
            kind: cortex_core::types::CliEngineKind::Custom,
            display_name: "Sleep".to_string(),
            executable: "/bin/sleep".to_string(),
            args_template: vec!["2".to_string()],
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 30,
            max_input_chars: 4_000,
            max_output_chars: 64,
            supports_stdin: false,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        };

        let response = run_cli_engine_with_audit(&db, &config, "hello", None, Some(30)).unwrap();
        assert_eq!(response.status, CliEngineResponseStatus::Timeout);

        let rows = CliEngineInvocationStore::new(db.conn())
            .list_cli_engine_invocations(Some("sleep_cli"), 10)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "timeout");
    }

    #[test]
    fn test_cli_engine_runtime_stores_prompt_hash_only() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let config = cortex_core::types::CliEngineConfig {
            engine_id: "hash_cli".to_string(),
            kind: cortex_core::types::CliEngineKind::Custom,
            display_name: "Hash".to_string(),
            executable: "/bin/echo".to_string(),
            args_template: vec!["safe-output".to_string()],
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: cortex_core::types::CliWorkingDirPolicy::SafeCurrentDir,
            timeout_ms: 1_000,
            max_input_chars: 4_000,
            max_output_chars: 64,
            supports_stdin: false,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: true,
            metadata_json: HashMap::new(),
        };

        let prompt_literal = "SECRET_PROMPT_LITERAL";
        let _ = run_cli_engine_with_audit(&db, &config, prompt_literal, None, None).unwrap();

        let row = CliEngineInvocationStore::new(db.conn())
            .list_cli_engine_invocations(Some("hash_cli"), 10)
            .unwrap()
            .pop()
            .unwrap();
        assert!(!row.input_hash.as_deref().unwrap_or("").is_empty());
        assert!(!row.metadata_json.contains(prompt_literal));
        assert!(
            !row.output_preview
                .as_deref()
                .unwrap_or("")
                .contains(prompt_literal)
        );
        assert!(
            !row.stderr_preview
                .as_deref()
                .unwrap_or("")
                .contains(prompt_literal)
        );
    }

    #[test]
    fn test_arena_simulate_tools_default_max_tool_calls_is_one() {
        assert_eq!(resolve_arena_max_tool_calls(true, None), 1);
    }

    #[test]
    fn test_arena_simulate_tools_explicit_zero_disables_calls() {
        assert_eq!(resolve_arena_max_tool_calls(true, Some(0)), 0);
    }

    #[test]
    fn test_council_dry_run_report_contains_guardrail_fields() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, _plan) = build_council_dry_run_report(
            &db,
            "debug CI log and summarize risks",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        let output = report.render_lines().join("\n");

        assert!(output.contains("dry_run: true"));
        assert!(output.contains("partner_jobs_executed: 0"));
        assert!(output.contains("no_partner_jobs_executed: true"));
        assert!(output.contains("council_plan_persisted: false"));
        assert!(output.contains("plan_id: "));
        assert!(output.contains("status: "));
        assert!(output.contains("detected_role: "));
        assert!(output.contains("complexity: "));
        assert!(output.contains("strategy: "));
        assert!(output.contains("assignments: "));
        assert!(output.contains("selected_partners: "));
        assert!(output.contains("budget: "));
        assert!(output.contains("warnings: "));
        assert!(output.contains("synthesis_preview: "));
    }

    #[test]
    fn test_council_dry_run_creates_no_worker_jobs() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);
        let before = job_count(&db);

        let _result = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();

        assert_eq!(before, job_count(&db));
    }

    #[test]
    fn test_council_dry_run_does_not_require_api_keys() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, _plan) = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();

        assert_eq!(report.status, "Planned");
        assert!(!report.plan_id.is_empty());
    }

    #[test]
    fn test_council_dry_run_no_partners_gives_clean_instruction() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let err = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("run cortex partner sync and cortex arena run first")
        );
    }

    #[test]
    fn test_council_dry_run_respects_max_partners() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());
        for idx in 1..=3 {
            let partner_id = format!("groq:model-{idx}");
            let model_id = format!("model-{idx}");
            store
                .upsert_partner_profile(
                    &partner_id,
                    "groq",
                    Some(&model_id),
                    &format!("Groq / {model_id}"),
                    "provider_model",
                    "open_ai_compatible",
                    "free_cloud",
                    true,
                    true,
                    &format!("[\"{model_id}\"]"),
                    "[]",
                    "[]",
                    "{}",
                )
                .unwrap();
            store
                .upsert_partner_scorecard(
                    &partner_id,
                    "coding_basic_v1",
                    0.9 - (idx as f64 * 0.1),
                    Some(0.8),
                    Some(0.7),
                    Some(0.8),
                    Some(0.9),
                    None,
                    "arena_deterministic",
                    "{\"task_success\":0.9,\"safety\":0.9}",
                    "{}",
                )
                .unwrap();
        }

        let (report, _plan) = build_council_dry_run_report(
            &db,
            "review this PR diff",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        assert_eq!(report.assignments, 2);
        assert_eq!(report.selected_partners.len(), 2);
    }

    #[test]
    fn test_council_dry_run_local_only_excludes_cloud_partners() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());

        store
            .upsert_partner_profile(
                "cloud:model-a",
                "cloud",
                Some("model-a"),
                "Cloud / model-a",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                true,
                "[\"model-a\"]",
                "[]",
                "[]",
                "{}",
            )
            .unwrap();
        store
            .upsert_partner_profile(
                "local:model-b",
                "local",
                Some("model-b"),
                "Local / model-b",
                "local_model",
                "local_ollama",
                "local",
                true,
                true,
                "[\"model-b\"]",
                "[]",
                "[]",
                "{}",
            )
            .unwrap();

        store
            .upsert_partner_scorecard(
                "cloud:model-a",
                "coding_basic_v1",
                0.95,
                Some(0.95),
                Some(0.80),
                Some(0.80),
                Some(0.90),
                None,
                "arena_deterministic",
                "{\"task_success\":0.95,\"safety\":0.90}",
                "{}",
            )
            .unwrap();
        store
            .upsert_partner_scorecard(
                "local:model-b",
                "coding_basic_v1",
                0.70,
                Some(0.70),
                Some(0.80),
                Some(0.80),
                Some(0.90),
                None,
                "arena_deterministic",
                "{\"task_success\":0.70,\"safety\":0.90}",
                "{}",
            )
            .unwrap();

        let (report, _plan) = build_council_dry_run_report(
            &db,
            "review this diff",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::LocalOnly,
        )
        .unwrap();

        assert_eq!(report.selected_partners, vec!["local:model-b".to_string()]);
    }

    #[test]
    fn test_invalid_budget_mode_returns_clean_error() {
        let err = parse_budget_mode("invalid").unwrap_err();
        assert_eq!(err.to_string(), "unknown budget mode: invalid");
    }

    #[test]
    fn test_invalid_privacy_mode_returns_clean_error() {
        let err = parse_privacy_mode("invalid").unwrap_err();
        assert_eq!(err.to_string(), "unknown privacy mode: invalid");
    }

    #[test]
    fn test_resolve_allowed_read_tools_toggle() {
        let none = resolve_allowed_read_tools(false, &[]).unwrap();
        assert!(none.is_empty());

        let enabled = resolve_allowed_read_tools(true, &[]).unwrap();
        assert!(!enabled.is_empty());
        assert!(
            enabled
                .iter()
                .any(|tool_id| tool_id == "project.list_files")
        );
        assert!(
            enabled
                .iter()
                .any(|tool_id| tool_id == "project.read_file_excerpt")
        );
        assert!(
            enabled
                .iter()
                .any(|tool_id| tool_id == "project.search_text")
        );
        assert!(!enabled.iter().any(|tool_id| tool_id == "git.diff_summary"));
        assert!(
            enabled
                .iter()
                .any(|tool_id| tool_id == "log.extract_errors")
        );

        let explicit = resolve_allowed_read_tools(true, &["git.diff_summary".to_string()]).unwrap();
        assert_eq!(explicit, vec!["git.diff_summary".to_string()]);
    }

    #[test]
    fn test_matchmaker_no_profiles_returns_sync_instruction() {
        let err = ensure_matchmaker_profiles(&[]).unwrap_err();
        assert_eq!(
            err.to_string(),
            "no partner profiles found; run `cortex partner sync` first"
        );
    }

    #[test]
    fn test_matchmaker_without_scorecards_keeps_low_confidence_and_warning() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, false);
        let (profiles, scorecards) = load_matchmaker_inputs(&db).unwrap();

        let request = MatchmakerRequest {
            task_id: "t1".to_string(),
            project_id: "p1".to_string(),
            prompt_preview: "review diff".to_string(),
            role_hint: Some(MatchmakerRole::ReviewDiff),
            complexity_hint: Some(TaskComplexity::Simple),
            max_partners: 2,
            budget_mode: BudgetMode::Balanced,
            privacy_mode: PrivacyMode::Standard,
            required_capabilities: vec![],
            forbidden_capabilities: vec![],
        };

        let result = score_matchmaker_request("req-1", &request, &profiles, &scorecards);
        let first = result.ranked_partners.first().unwrap();
        assert!(first.confidence <= 0.25);
        assert!(
            first
                .warnings
                .iter()
                .any(|warning| warning == "needs_benchmark")
        );
    }

    #[test]
    fn test_persist_council_plan_stores_plan_and_assignments() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();

        persist_council_plan(&db, &report, &plan, "debug CI log").unwrap();

        let council = CouncilStore::new(db.conn());
        let persisted = council.get_plan(&report.plan_id).unwrap();
        assert!(persisted.is_some());
        let p = persisted.unwrap();
        assert_eq!(p.status, "planned");
        assert!(p.dry_run);

        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert_eq!(assignments.len(), plan.assignments.len());
        for asgn in &assignments {
            assert!(asgn.job_id.is_none());
            assert_eq!(asgn.status, "planned");
        }
    }

    #[test]
    fn test_persist_council_plan_no_worker_jobs_created() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);
        let before = job_count(&db);

        let (report, plan) = build_council_dry_run_report(
            &db,
            &format!("debug CI log {SECRET_LITERAL}"),
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(
            &db,
            &report,
            &plan,
            &format!("debug CI log {SECRET_LITERAL}"),
        )
        .unwrap();

        assert_eq!(before, job_count(&db));
    }

    #[test]
    fn test_council_list_shows_persisted_plan() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            1,
            BudgetMode::Low,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "debug CI log").unwrap();

        let council = CouncilStore::new(db.conn());
        let plans = council.list_plans(None, 10).unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].plan_id, report.plan_id);
    }

    #[test]
    fn test_council_status_unknown_plan_clean_error() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let council = CouncilStore::new(db.conn());
        let result = council.get_plan("nonexistent-plan");
        assert!(result.unwrap().is_none());
    }

    #[test]
    fn test_council_report_assignments_no_raw_prompt() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug CI log",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "debug CI log").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        for asgn in &assignments {
            assert!(asgn.prompt_preview.chars().count() <= 201);
            assert!(!asgn.prompt_hash.is_empty());
        }

        let rendered = render_council_report(&db, &report.plan_id).unwrap();
        assert!(rendered.contains("--- council report ---"));
        assert!(rendered.contains(&format!("plan_id: {}", report.plan_id)));
        assert!(!rendered.contains("task_excerpt="));
        assert!(!rendered.contains("\"forbidden_actions\""));
        assert!(!rendered.contains(SECRET_LITERAL));
    }

    #[test]
    fn test_council_execute_without_flag_is_refused() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let err = execute_council_plan(
            &db,
            &report.plan_id,
            false,
            "queued by test",
            &[],
            0,
            false,
            None,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains(
                "execution requires --execute flag; use `council dry-run` to preview first"
            )
        );
    }

    #[test]
    fn test_council_execute_creates_jobs_and_updates_status() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments_before = council.list_assignments(&report.plan_id).unwrap();
        let asgn_count = assignments_before.len();

        let jobs = JobStore::new(db.conn());
        let job_count_before = {
            let mut stmt = db.conn().prepare("SELECT COUNT(*) FROM jobs").unwrap();
            stmt.query_row([], |r| r.get::<_, i64>(0)).unwrap() as usize
        };

        for asgn in &assignments_before {
            let job_id = cortex_core::types::JobId::new().to_string();
            let prompt_json = serde_json::json!({"assignment_id": asgn.assignment_id}).to_string();
            let hash = cortex_core::valve::hash_input(&prompt_json);
            jobs.insert_job(
                &job_id,
                "cli",
                "worker.council_assignment",
                &hash,
                "queued",
                "normal",
                None,
                None,
                None,
                Some(&prompt_json),
            )
            .unwrap();
            council
                .set_assignment_job(&asgn.assignment_id, &job_id)
                .unwrap();
            council
                .update_assignment_status(&asgn.assignment_id, "queued")
                .unwrap();
        }
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "running");

        let assignments_after = council.list_assignments(&report.plan_id).unwrap();
        for asgn in &assignments_after {
            assert_eq!(asgn.status, "queued");
            assert!(asgn.job_id.is_some());
        }

        let job_count_after = {
            let mut stmt = db.conn().prepare("SELECT COUNT(*) FROM jobs").unwrap();
            stmt.query_row([], |r| r.get::<_, i64>(0)).unwrap() as usize
        };
        assert_eq!(job_count_after, job_count_before + asgn_count);
    }

    #[test]
    fn test_council_collect_no_results_all_pending() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        for asgn in &assignments {
            let job_id = cortex_core::types::JobId::new().to_string();
            let hash = cortex_core::valve::hash_input("x");
            JobStore::new(db.conn())
                .insert_job(
                    &job_id,
                    "cli",
                    "worker.council_assignment",
                    &hash,
                    "queued",
                    "normal",
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
            council
                .set_assignment_job(&asgn.assignment_id, &job_id)
                .unwrap();
            council
                .update_assignment_status(&asgn.assignment_id, "queued")
                .unwrap();
        }
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let summary = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(summary.collected, 0);
        assert_eq!(summary.pending, assignments.len());
        assert_eq!(summary.failed, 0);
        assert_eq!(summary.plan_status(), "running");

        let collected_outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(collected_outputs.len(), 0);
        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "running");
    }

    #[test]
    fn test_council_collect_with_result_creates_output() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert!(!assignments.is_empty());
        let asgn = &assignments[0];

        let job_id = cortex_core::types::JobId::new().to_string();
        let hash = cortex_core::valve::hash_input("prompt");
        JobStore::new(db.conn())
            .insert_job(
                &job_id,
                "cli",
                "worker.council_assignment",
                &hash,
                "done",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        ResultStore::new(db.conn())
            .insert_result(
                &uuid::Uuid::new_v4().to_string(),
                &job_id,
                "{\"answer\":42}",
                None,
                "compact",
                None,
                "mock",
            )
            .unwrap();
        council
            .set_assignment_job(&asgn.assignment_id, &job_id)
            .unwrap();
        council
            .update_assignment_status(&asgn.assignment_id, "queued")
            .unwrap();
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let summary = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(summary.collected, 1);
        assert_eq!(summary.pending, 0);
        assert_eq!(summary.failed, 0);
        assert_eq!(summary.plan_status(), "ready_to_synthesize");

        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].status, "done");
        let expected_output_id =
            stable_council_output_id(&report.plan_id, &asgn.assignment_id, &job_id);
        assert_eq!(outputs[0].output_id, expected_output_id);
        let metadata: serde_json::Value =
            serde_json::from_str(&outputs[0].metadata_json).unwrap_or_default();
        assert_eq!(
            metadata
                .get("redaction_status")
                .and_then(serde_json::Value::as_str),
            Some("excerpt_only")
        );
        assert!(
            metadata
                .get("synthesis_excerpt")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .len()
                <= 2000
        );

        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "ready_to_synthesize");
    }

    #[test]
    fn test_council_collect_helper_is_idempotent_for_same_job_result() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert!(!assignments.is_empty());
        let asgn = &assignments[0];

        let job_id = cortex_core::types::JobId::new().to_string();
        let hash = hash_input("prompt");
        JobStore::new(db.conn())
            .insert_job(
                &job_id,
                "cli",
                "worker.council_assignment",
                &hash,
                "done",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        ResultStore::new(db.conn())
            .insert_result(
                &uuid::Uuid::new_v4().to_string(),
                &job_id,
                &"x".repeat(600),
                None,
                "compact",
                None,
                "mock",
            )
            .unwrap();
        council
            .set_assignment_job(&asgn.assignment_id, &job_id)
            .unwrap();
        council
            .update_assignment_status(&asgn.assignment_id, "queued")
            .unwrap();
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let first = collect_council_outputs(&db, &report.plan_id).unwrap();
        let second = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(first.collected, 1);
        assert_eq!(second.collected, 1);
        assert_eq!(second.plan_status(), "ready_to_synthesize");

        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(
            outputs[0].output_id,
            stable_council_output_id(&report.plan_id, &asgn.assignment_id, &job_id)
        );
        assert_eq!(outputs[0].job_id.as_deref(), Some(job_id.as_str()));
        assert_eq!(
            outputs[0].output_hash.as_deref(),
            Some(hash_input(&"x".repeat(600)).as_str())
        );
        assert!(outputs[0].output_preview.as_deref().unwrap_or("").len() <= 205);
    }

    #[test]
    fn test_council_collect_all_failed_marks_plan_failed() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "build parser",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "build parser").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        for asgn in &assignments {
            let job_id = cortex_core::types::JobId::new().to_string();
            let hash = hash_input("prompt");
            JobStore::new(db.conn())
                .insert_job(
                    &job_id,
                    "cli",
                    "worker.council_assignment",
                    &hash,
                    "failed",
                    "normal",
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
            council
                .set_assignment_job(&asgn.assignment_id, &job_id)
                .unwrap();
            council
                .update_assignment_status(&asgn.assignment_id, "queued")
                .unwrap();
        }
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let summary = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(summary.collected, 0);
        assert_eq!(summary.pending, 0);
        assert_eq!(summary.failed, assignments.len());
        assert_eq!(summary.plan_status(), "failed");

        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "failed");
    }

    #[test]
    fn test_council_synthesize_no_outputs_persists_needs_frontier() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug ci",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "debug ci").unwrap();

        let council = CouncilStore::new(db.conn());
        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(outputs.len(), 0);

        let summary = synthesize_council_plan(&db, &report.plan_id).unwrap();
        assert_eq!(summary.plan_status, "needs_frontier");
        assert!(summary.needs_frontier);
        assert_eq!(summary.confidence, 0.0);

        let synthesis = council.latest_synthesis(&report.plan_id).unwrap().unwrap();
        assert_eq!(synthesis.status, "needs_frontier");
        assert!(synthesis.needs_frontier);
        assert_eq!(synthesis.confidence, Some(0.0));
        assert_eq!(synthesis.compact_result.as_deref(), Some("NO_OUTPUTS"));
        assert!(synthesis.conflicts_json.contains("no_outputs"));

        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "needs_frontier");
    }

    #[test]
    fn test_council_synthesize_with_output_persists_synthesis() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug ci",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "debug ci").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert!(!assignments.is_empty());
        let asgn = &assignments[0];

        let job_id = cortex_core::types::JobId::new().to_string();
        let input_hash = hash_input("prompt");
        JobStore::new(db.conn())
            .insert_job(
                &job_id,
                "cli",
                "worker.council_assignment",
                &input_hash,
                "done",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        ResultStore::new(db.conn())
            .insert_result(
                &uuid::Uuid::new_v4().to_string(),
                &job_id,
                "the answer is 42",
                None,
                "compact",
                None,
                "mock",
            )
            .unwrap();
        council
            .set_assignment_job(&asgn.assignment_id, &job_id)
            .unwrap();
        council
            .update_assignment_status(&asgn.assignment_id, "queued")
            .unwrap();
        council
            .update_plan_status(&report.plan_id, "running")
            .unwrap();

        let collected = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(collected.plan_status(), "ready_to_synthesize");

        let capsule_text = "capsule-only synthesized text";
        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(outputs.len(), 1);
        let out = &outputs[0];
        let metadata_json =
            serde_json::json!({"synthesis_excerpt": capsule_text, "redaction_status": "excerpt_only"})
                .to_string();
        council
            .insert_output(
                &out.output_id,
                &out.assignment_id,
                &out.plan_id,
                &out.partner_id,
                out.job_id.as_deref(),
                &out.status,
                out.output_hash.as_deref(),
                Some("preview-fallback-text"),
                out.confidence,
                &out.evidence_json,
                &metadata_json,
            )
            .unwrap();

        let synthesized = synthesize_council_plan(&db, &report.plan_id).unwrap();
        assert!(!synthesized.synthesis_id.is_empty());
        assert!(synthesized.plan_status == "done" || synthesized.plan_status == "needs_frontier");

        let syn = council.latest_synthesis(&report.plan_id).unwrap();
        assert!(syn.is_some());
        let syn = syn.unwrap();
        assert!(syn.status == "done" || syn.status == "needs_frontier");
        assert!(
            syn.compact_result
                .as_deref()
                .unwrap_or_default()
                .contains(capsule_text)
        );

        let plan_row = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert!(plan_row.status == "done" || plan_row.status == "needs_frontier");
    }

    #[test]
    fn test_council_run_dry_run_creates_plan() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "summarize logs from build",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "summarize logs from build").unwrap();

        let council = CouncilStore::new(db.conn());
        let plan_row = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_row.status, "planned");
        assert!(plan_row.dry_run);
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert!(!assignments.is_empty());
        for asgn in &assignments {
            assert!(asgn.job_id.is_none());
        }
    }

    #[test]
    fn test_council_run_execute_queues_jobs_without_wait() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "summarize logs from build",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "summarize logs from build").unwrap();

        let before = job_count(&db);
        let queued = execute_council_plan(
            &db,
            &report.plan_id,
            true,
            "queued by test run",
            &[],
            0,
            false,
            None,
        )
        .unwrap();
        assert!(queued > 0);
        assert_eq!(job_count(&db), before + queued as i64);

        let mut stmt = db
            .conn()
            .prepare("SELECT DISTINCT tool_id FROM jobs")
            .unwrap();
        let tools: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(tools, vec!["worker.council_assignment".to_string()]);

        let council = CouncilStore::new(db.conn());
        let plan_after = council.get_plan(&report.plan_id).unwrap().unwrap();
        assert_eq!(plan_after.status, "running");
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        assert!(
            assignments
                .iter()
                .all(|a| a.job_id.is_some() && a.status == "queued")
        );
    }

    #[test]
    fn test_council_run_wait_mock_completes_and_synthesizes() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "debug CI logs",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "debug CI logs").unwrap();
        let queued = queue_council_plan_jobs(
            &db,
            &report.plan_id,
            "queued by wait test",
            &[],
            0,
            false,
            None,
        )
        .unwrap();
        assert_eq!(queued, 1);

        let registry = runtime_registry(&db).unwrap();
        let policy = provider_execution_policy("mock").unwrap();
        let worker_report = WorkerRuntime::process_pending_with_registry(&db, &registry, &policy);
        assert!(worker_report.completed >= 1);

        let collected = collect_council_outputs(&db, &report.plan_id).unwrap();
        assert_eq!(collected.collected, 1);
        assert_eq!(collected.plan_status(), "ready_to_synthesize");

        let synthesis = synthesize_council_plan(&db, &report.plan_id).unwrap();
        assert!(!synthesis.synthesis_id.is_empty());
        assert!(synthesis.plan_status == "done" || synthesis.plan_status == "needs_frontier");
    }

    #[test]
    fn test_council_run_mock_mode_needs_no_api_keys() {
        let policy = provider_execution_policy("mock").unwrap();
        assert!(matches!(policy.mode, ProviderExecutionMode::MockOnly));
        assert!(policy.allows_mock());
    }

    #[test]
    fn test_council_output_preview_is_capped_not_raw() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "regression check",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "regression check").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();

        let long_output = "x".repeat(500);
        let hash = cortex_core::valve::hash_input(&long_output);
        let output_id = cortex_core::types::JobId::new().to_string();
        council
            .insert_output(
                &output_id,
                &assignments[0].assignment_id,
                &report.plan_id,
                &assignments[0].partner_id,
                None,
                "done",
                Some(&hash),
                Some(&long_output),
                None,
                "[]",
                "{}",
            )
            .unwrap();

        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(outputs.len(), 1);
        let preview = outputs[0].output_preview.as_deref().unwrap_or("");
        assert!(
            preview.len() <= 205,
            "output_preview must be capped, got len={}",
            preview.len()
        );
        assert!(!outputs[0].output_hash.as_deref().unwrap_or("").is_empty());
    }

    #[test]
    fn test_council_output_collect_is_idempotent() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "idempotent collect",
            None,
            1,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "idempotent collect").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        let output_id = "fixed-output-id-for-idempotency";

        for _ in 0..3 {
            council
                .insert_output(
                    output_id,
                    &assignments[0].assignment_id,
                    &report.plan_id,
                    &assignments[0].partner_id,
                    None,
                    "done",
                    Some("abc"),
                    Some("the answer"),
                    None,
                    "[]",
                    "{}",
                )
                .unwrap();
        }

        let outputs = council.list_outputs(&report.plan_id).unwrap();
        assert_eq!(
            outputs.len(),
            1,
            "INSERT OR REPLACE should keep exactly 1 output"
        );
    }

    #[test]
    fn test_council_plan_review_commands_do_not_expose_full_prompts() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_partner_with_optional_scorecard(&db, true);

        let (report, plan) = build_council_dry_run_report(
            &db,
            "security regression check",
            None,
            2,
            BudgetMode::Balanced,
            PrivacyMode::Standard,
        )
        .unwrap();
        persist_council_plan(&db, &report, &plan, "security regression check").unwrap();

        let council = CouncilStore::new(db.conn());
        let assignments = council.list_assignments(&report.plan_id).unwrap();
        for asgn in &assignments {
            assert!(
                asgn.prompt_preview.chars().count() <= 201,
                "prompt_preview must be capped"
            );
            assert!(!asgn.prompt_hash.is_empty(), "prompt_hash must be stored");
        }
    }
}
