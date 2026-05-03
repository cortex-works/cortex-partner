use std::{collections::HashSet, path::PathBuf, time::Instant};

use clap::{Parser, Subcommand};
use cortex_core::{
    execution::{ProviderExecutionMode, ProviderExecutionPolicy},
    registry::ProviderRegistry,
    types::{ModelConfig, ProviderConfig, ProviderKind},
    valve::hash_input,
};
use cortex_storage::{
    db::{Database, JobStore, ResultStore},
    scheduler::{SchedulerConfig, SchedulerReport, WorkerScheduler},
    worker::{WorkerRuntime, load_runtime_into_registry},
};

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
        let content = std::fs::read_to_string(&config_path)?;
        let configs: Vec<cortex_core::types::ProviderConfig> = serde_json::from_str(&content)?;
        registry.load_configs(configs);
    }
    Ok(registry)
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
    #[command(about = "Worker runtime commands")]
    Worker {
        #[command(subcommand)]
        action: WorkerAction,
    },
}

#[derive(Subcommand)]
enum ProviderAction {
    #[command(about = "List all providers")]
    List,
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
                    let status = if result.found { "found" } else { "missing" };
                    println!("  {}: {}", result.model_id, status);
                }

                if missing_count > 0 {
                    if soft {
                        eprintln!(
                            "Warning: {} configured model(s) missing for {}",
                            missing_count, p.provider_id
                        );
                    } else {
                        anyhow::bail!(
                            "{} configured model(s) missing for {}",
                            missing_count,
                            p.provider_id
                        );
                    }
                }
            }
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
            }
        },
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
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
