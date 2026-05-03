use std::path::PathBuf;

use clap::{Parser, Subcommand};
use cortex_core::{registry::ProviderRegistry, valve::hash_input};
use cortex_storage::{
    db::{Database, JobStore, ResultStore},
    worker::WorkerRuntime,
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

fn complete_job_sync(db: &Database, job_id: &str) -> anyhow::Result<cortex_storage::db::JobRow> {
    let store = JobStore::new(db.conn());
    store.update_job_state(job_id, "running")?;
    store.insert_job_event(
        &uuid::Uuid::new_v4().to_string(),
        job_id,
        "running",
        "CLI mock worker started",
        None,
    )?;

    use cortex_storage::worker::WorkerRuntime;
    WorkerRuntime::complete_single(
        db,
        job_id,
        "cli-tool",
        &Some("{\"input\":\"cli\"}".to_string()),
    );

    match store.get_job(job_id)? {
        Some(row) => Ok(row),
        None => Err(anyhow::anyhow!("job not found after creation")),
    }
}

fn print_worker_report(report: &cortex_storage::worker::WorkerRuntimeReport) {
    println!("recovered: {}", report.recovered);
    println!("completed: {}", report.completed);
    println!("skipped: {}", report.skipped);
    println!("failed: {}", report.failed);
}

fn accumulate_worker_report(
    target: &mut cortex_storage::worker::WorkerRuntimeReport,
    delta: cortex_storage::worker::WorkerRuntimeReport,
) {
    target.recovered += delta.recovered;
    target.completed += delta.completed;
    target.skipped += delta.skipped;
    target.failed += delta.failed;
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
    },
    #[command(about = "Process all pending jobs")]
    Drain {
        #[arg(long, default_value_t = 10)]
        batch_size: usize,
        #[arg(long, default_value_t = 25)]
        max_iterations: usize,
    },
    #[command(about = "Recover and process pending jobs")]
    Recover,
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

                let missing_key = p
                    .api_key_env
                    .as_ref()
                    .map_or(false, |k| std::env::var(k).is_err());
                if missing_key {
                    if soft {
                        eprintln!("  Warning: API key not set, cannot verify models");
                        return Ok(());
                    }
                    anyhow::bail!("API key not set for {}", provider);
                }

                println!("Provider: {}", p.display_name);
                println!("Configured models:");
                for m in &p.models {
                    let verified = if p.kind == cortex_core::types::ProviderKind::LocalOllama
                        && let Some(ref base_url) = p.base_url
                    {
                        match reqwest::blocking::get(format!(
                            "{}/api/tags",
                            base_url.trim_end_matches('/')
                        )) {
                            Ok(resp) if resp.status().is_success() => {
                                let json: serde_json::Value = resp.json().unwrap_or_default();
                                let models: Vec<&str> = json["models"]
                                    .as_array()
                                    .map(|a| a.iter().filter_map(|m| m["name"].as_str()).collect())
                                    .unwrap_or_default();
                                models.iter().any(|n| *n == m.model_id.0)
                            }
                            _ => false,
                        }
                    } else {
                        false
                    };
                    let status = if verified { "found" } else { "not verified" };
                    println!("  {}: {}", m.model_id, status);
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
            let job_id = submit_job(&db, &tool, &input)?;
            complete_job_sync(&db, &job_id)?;

            let rstore = ResultStore::new(db.conn());
            match rstore.get_result_by_job_id(&job_id)? {
                Some(result) => println!("Result: {}", result.compact_output),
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
                WorkerAction::Tick { max } => {
                    let report = WorkerRuntime::process_pending_with_limit(&db, max);
                    print_worker_report(&report);
                }
                WorkerAction::Drain {
                    batch_size,
                    max_iterations,
                } => {
                    let mut total = cortex_storage::worker::WorkerRuntimeReport::default();
                    for _ in 0..max_iterations {
                        let report = WorkerRuntime::process_pending_with_limit(&db, batch_size);
                        let idle = report.recovered == 0
                            && report.completed == 0
                            && report.skipped == 0
                            && report.failed == 0;
                        accumulate_worker_report(&mut total, report);
                        if idle {
                            break;
                        }
                    }
                    print_worker_report(&total);
                }
                WorkerAction::Recover => {
                    let report = WorkerRuntime::process_pending(&db);
                    print_worker_report(&report);
                }
            }
        }
    }

    Ok(())
}
