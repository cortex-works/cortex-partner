use std::time::Instant;

use cortex_adapters::traits::ModelAdapter;
use cortex_core::types::*;
use cortex_core::valve::hash_input;

pub fn execute_single(
    db: &cortex_storage::db::Database,
    request_id: &str,
    text: &str,
    provider_id: &str,
    model_id: &str,
    dashboard_triggered: bool,
) -> anyhow::Result<(String, Option<ModelUsage>)> {
    let _ = dashboard_triggered;
    let (output, usage, _attempt_ids) =
        execute_provider_probe(db, request_id, text, provider_id, model_id)?;
    Ok((output, usage))
}

pub fn run_real_exec(
    db: &cortex_storage::db::Database,
    text: &str,
    provider_id: Option<&str>,
    model_id: Option<&str>,
    auto: bool,
    allow_fallback: bool,
    json: bool,
) -> anyhow::Result<()> {
    check_gates()?;
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();

    if policy.is_kill_switch_active() {
        anyhow::bail!(
            "Real execution kill switch is active. Set CORTEX_REAL_EXECUTION_KILL_SWITCH=false to re-enable."
        );
    }

    if !policy.is_input_allowed(text.len()) {
        anyhow::bail!(
            "Input too large ({} chars, max {}). Reduce text size or increase CORTEX_REAL_EXECUTION_MAX_OUTPUT_TOKENS.",
            text.len(),
            policy.max_input_chars
        );
    }

    let budget = db.sum_budget_today()?;
    if budget.requests_today as u32 >= policy.daily_request_limit {
        anyhow::bail!(
            "Daily request limit reached ({} / {}). Wait or increase CORTEX_REAL_EXECUTION_DAILY_REQUEST_LIMIT.",
            budget.requests_today,
            policy.daily_request_limit
        );
    }
    if budget.total_tokens_today as u64 >= policy.daily_token_limit {
        anyhow::bail!(
            "Daily token limit reached ({} / {}). Wait or increase CORTEX_REAL_EXECUTION_DAILY_TOKEN_LIMIT.",
            budget.total_tokens_today,
            policy.daily_token_limit
        );
    }

    let task_summary = cap_text(text, 200);
    let task_hash = hash_input(text);
    let request_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    let _ = db.insert_budget_event(
        &uuid::Uuid::new_v4().to_string(),
        Some(&request_id),
        None,
        None,
        None,
        "request_started",
        None,
        None,
        None,
        None,
        &now,
        None,
    );

    let (provider_id_final, model_id_final) = if let (Some(p), Some(m)) = (provider_id, model_id) {
        let resolved = resolve_provider_id(p);
        if !policy.is_provider_allowed(resolved) {
            let _ = db.insert_budget_event(
                &uuid::Uuid::new_v4().to_string(),
                Some(&request_id),
                None,
                Some(resolved),
                Some(m),
                "request_blocked",
                None,
                None,
                None,
                None,
                &now,
                Some("provider_denied"),
            );
            anyhow::bail!("Provider {} is not allowed by safety policy", resolved);
        }
        (resolved.to_string(), m.to_string())
    } else if auto {
        let rec = get_recommended_provider(db);
        if rec.is_none() {
            anyhow::bail!(
                "No healthy provider found. Run `cortex provider health` to check status."
            );
        }
        let (p, default_model) = rec.unwrap();
        let model = default_model.to_string();
        (p.to_string(), model)
    } else if let Some(p) = provider_id {
        let resolved = resolve_provider_id(p);
        let default_model = get_default_model_for_provider(resolved)
            .ok_or_else(|| anyhow::anyhow!("no default model for provider {}", resolved))?;
        (resolved.to_string(), default_model.to_string())
    } else {
        anyhow::bail!("provide --provider or --auto");
    };

    println!("Real provider execution (may consume quota)");
    println!("  request_id: {}", request_id);
    println!("  provider: {}", provider_id_final);
    println!("  model: {}", model_id_final);
    println!("  allow_fallback: {}", allow_fallback);

    db.insert_real_exec_request(
        &request_id,
        "default",
        &task_summary,
        &task_hash,
        Some(&provider_id_final),
        Some(&model_id_final),
        "manual",
        256,
        allow_fallback,
        "live",
        "pending",
        &now,
        &now,
    )?;

    let result = execute_provider_probe(db, &request_id, text, &provider_id_final, &model_id_final);

    match result {
        Ok((output, usage, attempt_ids)) => {
            db.update_real_exec_status(&request_id, "done", &chrono::Utc::now().to_rfc3339())?;
            if json {
                let out = serde_json::json!({
                    "request_id": request_id,
                    "status": "done",
                    "provider": provider_id_final,
                    "model": model_id_final,
                    "output_preview": cap_text(&output, 200),
                    "output_hash": hash_input(&output),
                    "usage": &usage,
                    "attempt_chain": attempt_ids,
                    "fallback_used": allow_fallback,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                println!("  status: done");
                println!("  output_preview: {}", cap_text(&output, 200));
                if let Some(ref u) = usage {
                    println!(
                        "  usage: prompt={} completion={} total={}",
                        u.prompt_tokens.unwrap_or(0),
                        u.completion_tokens.unwrap_or(0),
                        u.total_tokens.unwrap_or(0)
                    );
                }
                let _ = db.insert_budget_event(
                    &uuid::Uuid::new_v4().to_string(),
                    Some(&request_id),
                    attempt_ids.first().map(|s| s.as_str()),
                    Some(&provider_id_final),
                    Some(&model_id_final),
                    "usage_recorded",
                    usage
                        .as_ref()
                        .and_then(|u| u.prompt_tokens.map(|t| t as i64)),
                    usage
                        .as_ref()
                        .and_then(|u| u.completion_tokens.map(|t| t as i64)),
                    usage
                        .as_ref()
                        .and_then(|u| u.total_tokens.map(|t| t as i64)),
                    None,
                    &chrono::Utc::now().to_rfc3339(),
                    None,
                );
            }
        }
        Err(e) => {
            let err_msg = format!("{}", e);
            db.update_real_exec_status(&request_id, "failed", &chrono::Utc::now().to_rfc3339())?;
            if allow_fallback {
                println!("  primary failed: {}", cap_text(&err_msg, 120));
                let fallback_prov = get_fallback_provider(&provider_id_final);
                if let Some(fb_prov) = fallback_prov {
                    let fb_model = get_default_model_for_provider(&fb_prov).unwrap_or("unknown");
                    println!("  --- fallback: {} / {} ---", fb_prov, fb_model);
                    let fb_result =
                        execute_provider_probe(db, &request_id, text, &fb_prov, fb_model);
                    match fb_result {
                        Ok((output, usage, attempt_ids)) => {
                            db.update_real_exec_status(
                                &request_id,
                                "done",
                                &chrono::Utc::now().to_rfc3339(),
                            )?;
                            if json {
                                let out = serde_json::json!({
                                    "request_id": request_id,
                                    "status": "done",
                                    "provider": fb_prov,
                                    "model": fb_model,
                                    "output_preview": cap_text(&output, 200),
                                    "output_hash": hash_input(&output),
                                    "usage": usage,
                                    "attempt_chain": attempt_ids,
                                    "fallback_used": true,
                                });
                                println!("{}", serde_json::to_string_pretty(&out).unwrap());
                            } else {
                                println!("  fallback succeeded");
                                println!("  output_preview: {}", cap_text(&output, 200));
                            }
                            return Ok(());
                        }
                        Err(fb_e) => {
                            let fb_err = format!("{}", fb_e);
                            println!("  fallback also failed: {}", cap_text(&fb_err, 120));
                            anyhow::bail!(
                                "all provider attempts failed. Run `cortex provider health`"
                            );
                        }
                    }
                } else {
                    anyhow::bail!("no fallback provider available. Run `cortex provider health`");
                }
            }
            anyhow::bail!("{}", err_msg);
        }
    }

    Ok(())
}

pub fn run_dry_run(
    _db: &cortex_storage::db::Database,
    text: &str,
    provider_id: Option<&str>,
    _model_id: Option<&str>,
    _auto: bool,
    json: bool,
) -> anyhow::Result<()> {
    let provider = provider_id.unwrap_or("auto");
    println!("=== Real Execution Dry-Run ===");
    println!("  text preview: {}", cap_text(text, 100));
    println!("  provider: {}", provider);
    println!(
        "  selected_by: {}",
        if provider == "auto" {
            "health recommendation"
        } else {
            "user"
        }
    );
    println!("  status: planned (no provider call made)");
    println!("  fallback_chain: groq → ollama → cerebras");
    println!();
    println!("  Warning: This is a dry-run. No provider was called.");
    println!("  Run `cortex exec real --text \"...\" --provider <id>` for live execution.");
    if json {
        let out = serde_json::json!({
            "status": "dry_run",
            "provider": provider,
            "text_preview": cap_text(text, 100),
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    }
    Ok(())
}

pub fn run_exec_history(db: &cortex_storage::db::Database, json: bool) {
    let rows = db.list_real_exec_requests(20).unwrap_or_default();
    if rows.is_empty() {
        println!("No real execution records.");
        return;
    }
    for row in &rows {
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "request_id": row.request_id,
                    "status": row.status,
                    "provider": row.provider_id,
                    "model": row.model_id,
                    "task_preview": cap_text(&row.task_summary, 80),
                    "created_at": row.created_at,
                })
            );
        } else {
            println!(
                "  {} | {} | {} | {} | {}",
                row.created_at,
                row.request_id,
                row.status,
                row.provider_id.as_deref().unwrap_or("auto"),
                cap_text(&row.task_summary, 60)
            );
        }
    }
}

pub fn run_exec_status(db: &cortex_storage::db::Database, request_id: &str) -> anyhow::Result<()> {
    let req = db
        .get_real_exec_request(request_id)?
        .ok_or_else(|| anyhow::anyhow!("request not found: {}", request_id))?;
    println!("  request_id: {}", req.request_id);
    println!("  status: {}", req.status);
    println!(
        "  provider: {}",
        req.provider_id.as_deref().unwrap_or("none")
    );
    println!("  model: {}", req.model_id.as_deref().unwrap_or("none"));
    println!("  task: {}", cap_text(&req.task_summary, 120));
    println!("  created_at: {}", req.created_at);
    println!("  updated_at: {}", req.updated_at);

    let attempts = db.list_real_exec_attempts(request_id).unwrap_or_default();
    if !attempts.is_empty() {
        println!("  attempts: {}", attempts.len());
        for a in &attempts {
            println!(
                "    {} | {} | {}ms | {}",
                a.provider_id,
                a.status,
                a.latency_ms,
                a.output_preview.as_deref().unwrap_or("-")
            );
        }
    }
    Ok(())
}

pub fn run_exec_attempts(
    db: &cortex_storage::db::Database,
    request_id: &str,
) -> anyhow::Result<()> {
    let attempts = db.list_real_exec_attempts(request_id).unwrap_or_default();
    if attempts.is_empty() {
        println!("No attempts found for request: {}", request_id);
        return Ok(());
    }
    for a in &attempts {
        println!(
            "  {} | {} | {} | {} | {}ms | {}",
            a.attempt_id,
            a.provider_id,
            a.model_id,
            a.status,
            a.latency_ms,
            a.output_preview.as_deref().unwrap_or("-")
        );
        if let Some(ref err) = a.error_kind {
            println!("    error: {}", err);
        }
    }
    Ok(())
}

fn check_gates() -> anyhow::Result<()> {
    let real_providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !real_providers {
        anyhow::bail!("CORTEX_ENABLE_REAL_PROVIDERS must be set to 'true'");
    }
    let real_exec = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !real_exec {
        anyhow::bail!("CORTEX_ENABLE_REAL_EXECUTION must be set to 'true'");
    }
    Ok(())
}

fn execute_provider_probe(
    db: &cortex_storage::db::Database,
    request_id: &str,
    text: &str,
    provider_id: &str,
    model_id: &str,
) -> anyhow::Result<(String, Option<ModelUsage>, Vec<String>)> {
    let prompt = format!("Return a concise answer only: {}", text);
    let prompt_hash = hash_input(&prompt);
    let attempt_id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    let registry = load_registry()?;
    let pid = ProviderId::new(provider_id);
    let provider = registry
        .get_provider(&pid)
        .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider_id))?;

    let reliability = db
        .get_provider_reliability(provider_id, model_id)
        .unwrap_or(None);

    if let Some(ref rel) = reliability {
        if rel.circuit_state == "open" {
            let _ = db.insert_real_exec_attempt(
                &attempt_id,
                request_id,
                provider_id,
                model_id,
                "skipped_open_circuit",
                0,
                None,
                &prompt_hash,
                None,
                None,
                None,
                None,
                None,
                None,
                &now,
            );
            anyhow::bail!("provider {} circuit is open. Try again later.", provider_id);
        }
        if let Some(ref cooldown) = rel.cooldown_until
            && cooldown > &now
        {
            let _ = db.insert_real_exec_attempt(
                &attempt_id,
                request_id,
                provider_id,
                model_id,
                "skipped_cooldown",
                0,
                None,
                &prompt_hash,
                None,
                None,
                None,
                None,
                None,
                None,
                &now,
            );
            anyhow::bail!(
                "provider {} in cooldown until {}. Try another.",
                provider_id,
                cooldown
            );
        }
    }

    let env_name = provider.api_key_env.as_deref().unwrap_or("");
    let is_local = matches!(provider.class, ProviderClass::Local);
    let api_key = if is_local || env_name.is_empty() {
        String::new()
    } else {
        std::env::var(env_name).map_err(|_| anyhow::anyhow!("{} not set", env_name))?
    };

    let start = Instant::now();
    let result: anyhow::Result<(String, Option<ModelUsage>)> = match provider.kind {
        ProviderKind::OpenAiCompatible => {
            let base_url = provider.base_url.as_deref().unwrap_or("");
            let adapter = cortex_adapters::openai_compat::OpenAICompatibleAdapter::new_with_key(
                provider_id,
                model_id,
                base_url,
                &api_key,
            )?;
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let resp = adapter
                    .complete(ModelRequest {
                        user: prompt,
                        max_output_tokens: Some(64),
                        ..Default::default()
                    })
                    .await?;
                Ok((resp.text, resp.usage))
            })
        }
        ProviderKind::Gemini => {
            let base_url = provider.base_url.as_deref().unwrap_or("");
            let adapter = cortex_adapters::gemini::GeminiAdapter::new_with_key(
                provider_id,
                model_id,
                base_url,
                &api_key,
            );
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let resp = adapter
                    .complete(ModelRequest {
                        user: prompt,
                        max_output_tokens: Some(64),
                        ..Default::default()
                    })
                    .await?;
                Ok((resp.text, resp.usage))
            })
        }
        ProviderKind::LocalOllama => {
            let base_url = provider.base_url.as_deref().unwrap_or("");
            let adapter =
                cortex_adapters::ollama::OllamaAdapter::new(provider_id, model_id, Some(base_url));
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let resp = adapter
                    .complete(ModelRequest {
                        user: prompt,
                        max_output_tokens: Some(64),
                        ..Default::default()
                    })
                    .await?;
                Ok((resp.text, resp.usage))
            })
        }
        _ => anyhow::bail!("unsupported provider kind for execution"),
    };

    match result {
        Ok((output, usage)) => {
            let latency = start.elapsed().as_millis() as i64;
            let output_preview = cap_text(&output, 200);
            let output_hash = Some(hash_input(&output));

            let _ = db.insert_real_exec_attempt(
                &attempt_id,
                request_id,
                provider_id,
                model_id,
                "success",
                latency,
                None,
                &prompt_hash,
                output_hash.as_deref(),
                Some(&output_preview),
                usage
                    .as_ref()
                    .and_then(|u| u.prompt_tokens.map(|t| t as i64)),
                usage
                    .as_ref()
                    .and_then(|u| u.completion_tokens.map(|t| t as i64)),
                usage
                    .as_ref()
                    .and_then(|u| u.total_tokens.map(|t| t as i64)),
                None,
                &now,
            );

            update_reliability_success(db, provider_id, model_id, &now);

            Ok((output, usage, vec![attempt_id]))
        }
        Err(e) => {
            let err_msg = format!("{}", e);
            let error_kind = classify_error_kind(&err_msg);
            update_reliability_failure(db, provider_id, model_id, &error_kind, &now);
            let _ = db.insert_real_exec_attempt(
                &attempt_id,
                request_id,
                provider_id,
                model_id,
                "error",
                start.elapsed().as_millis() as i64,
                Some(&err_msg),
                &prompt_hash,
                None,
                None,
                None,
                None,
                None,
                None,
                &now,
            );
            Err(e)
        }
    }
}

fn get_recommended_provider(
    db: &cortex_storage::db::Database,
) -> Option<(&'static str, &'static str)> {
    let candidates = [
        ("groq", "llama-3.1-8b-instant"),
        ("ollama_local", "qwen3.5:4b"),
        ("cerebras", "llama3.1-8b"),
    ];
    for (pid, model) in &candidates {
        if let Ok(Some(probe)) = db.latest_provider_probe(pid)
            && probe.status == "success"
        {
            return Some((pid, model));
        }
    }
    None
}

fn get_default_model_for_provider(provider_id: &str) -> Option<&'static str> {
    match provider_id {
        "groq" => Some("llama-3.1-8b-instant"),
        "gemini" => Some("gemini-2.5-flash-lite"),
        "cerebras" => Some("llama3.1-8b"),
        "openrouter" => Some("google/gemini-2.5-flash-lite"),
        "ollama_local" | "ollama" => Some("qwen3.5:4b"),
        _ => None,
    }
}

fn get_fallback_provider(provider_id: &str) -> Option<String> {
    match provider_id {
        "groq" => Some("ollama_local".to_string()),
        "gemini" => Some("groq".to_string()),
        "cerebras" => Some("groq".to_string()),
        "openrouter" => Some("groq".to_string()),
        "ollama_local" | "ollama" => None,
        _ => None,
    }
}

fn resolve_provider_id(raw: &str) -> &str {
    match raw {
        "ollama" => "ollama_local",
        other => other,
    }
}

fn cap_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}

fn load_registry() -> anyhow::Result<cortex_core::registry::ProviderRegistry> {
    let mut registry = cortex_core::registry::ProviderRegistry::new();
    let config_path = std::env::var("CORTEX_CONFIG_PATH")
        .unwrap_or_else(|_| "config/default-providers.json".into());
    if std::path::Path::new(&config_path).exists() {
        let content = std::fs::read_to_string(&config_path)?;
        let configs: Vec<cortex_core::types::ProviderConfig> = serde_json::from_str(&content)?;
        registry.load_configs(configs);
    }
    Ok(registry)
}

pub fn run_exec_budget(db: &cortex_storage::db::Database) {
    let budget = db.sum_budget_today().unwrap_or_else(|e| {
        eprintln!("budget error: {}", e);
        cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        }
    });
    println!("=== Real Execution Budget Today ===");
    println!("  requests: {}", budget.requests_today);
    println!("  prompt tokens: {}", budget.prompt_tokens_today);
    println!("  completion tokens: {}", budget.completion_tokens_today);
    println!("  total tokens: {}", budget.total_tokens_today);

    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    println!();
    println!("  daily request limit: {}", policy.daily_request_limit);
    println!("  daily token limit: {}", policy.daily_token_limit);
    if budget.requests_today as u32 >= policy.daily_request_limit {
        println!("  WARNING: daily request limit reached");
    }
    if budget.total_tokens_today as u64 >= policy.daily_token_limit {
        println!("  WARNING: daily token limit reached");
    }

    let events = db.list_budget_events(10).unwrap_or_default();
    if !events.is_empty() {
        println!();
        println!("  recent events:");
        for e in &events {
            println!(
                "    {} | {} | {} | tokens: {}/{}",
                e.created_at,
                e.event_type,
                e.provider_id.as_deref().unwrap_or("-"),
                e.total_tokens.unwrap_or(0),
                e.estimated_cost_units.unwrap_or(0)
            );
        }
    }
}

pub fn run_exec_policy() {
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    println!("=== Real Execution Safety Policy ===");
    println!("  kill_switch: {}", policy.kill_switch_enabled);
    println!(
        "  cloud_providers: {}",
        if policy.allow_cloud_providers {
            "allowed"
        } else {
            "disabled"
        }
    );
    println!(
        "  local_providers: {}",
        if policy.allow_local_providers {
            "allowed"
        } else {
            "disabled"
        }
    );
    println!("  max_input_chars: {}", policy.max_input_chars);
    println!("  max_output_tokens: {}", policy.max_output_tokens);
    println!("  max_attempts: {}", policy.max_attempts);
    println!("  max_fallbacks: {}", policy.max_fallbacks);
    println!("  timeout_ms: {}", policy.timeout_ms);
    println!("  daily_request_limit: {}", policy.daily_request_limit);
    println!("  daily_token_limit: {}", policy.daily_token_limit);
    println!(
        "  per_provider_request_limit: {}",
        policy.per_provider_request_limit
    );
    println!(
        "  per_provider_token_limit: {}",
        policy.per_provider_token_limit
    );
    println!(
        "  require_explicit_provider_for_cloud: {}",
        policy.require_explicit_provider_for_cloud
    );
    if !policy.allowlist_providers.is_empty() {
        println!("  allowlist: {:?}", policy.allowlist_providers);
    }
    if !policy.denylist_providers.is_empty() {
        println!("  denylist: {:?}", policy.denylist_providers);
    }
}

pub fn run_exec_report(db: &cortex_storage::db::Database, json: bool, markdown: bool) {
    let policy = cortex_core::types::RealExecutionSafetyPolicy::from_env();
    let budget = db
        .sum_budget_today()
        .unwrap_or(cortex_storage::db::BudgetSummaryRow {
            prompt_tokens_today: 0,
            completion_tokens_today: 0,
            total_tokens_today: 0,
            requests_today: 0,
        });
    let executions = db.list_real_exec_requests(20).unwrap_or_default();

    if markdown {
        println!("# Real Execution Report\n");
        println!("## Policy");
        println!("- kill_switch: {}", policy.kill_switch_enabled);
        println!("- cloud: {}", policy.allow_cloud_providers);
        println!("- local: {}", policy.allow_local_providers);
        println!("- daily request limit: {}", policy.daily_request_limit);
        println!("- daily token limit: {}", policy.daily_token_limit);
        println!();
        println!("## Budget Today");
        println!("- requests: {}", budget.requests_today);
        println!("- total tokens: {}", budget.total_tokens_today);
        println!();
        println!("## Recent Executions");
        for e in &executions {
            let provider = e.provider_id.as_deref().unwrap_or("auto");
            println!(
                "- {} | {} | {} | {}",
                e.created_at,
                e.status,
                provider,
                cap_text(&e.task_summary, 40)
            );
        }
        println!();
        println!("## Notes");
        println!("- Dashboard real execution is not implemented.");
        println!("- Use CLI only: `cortex exec real --text \"...\" --provider <id>`");
        println!("- No API keys are stored.");
        println!("- No raw prompts or outputs are persisted.");
        return;
    }

    if json {
        let out = serde_json::json!({
            "policy": {
                "kill_switch": policy.kill_switch_enabled,
                "cloud_allowed": policy.allow_cloud_providers,
                "local_allowed": policy.allow_local_providers,
                "daily_request_limit": policy.daily_request_limit,
                "daily_token_limit": policy.daily_token_limit,
            },
            "budget": {
                "requests_today": budget.requests_today,
                "total_tokens_today": budget.total_tokens_today,
            },
            "executions": executions.iter().map(|e| serde_json::json!({
                "request_id": e.request_id,
                "status": e.status,
                "provider": e.provider_id,
                "model": e.model_id,
                "task_preview": cap_text(&e.task_summary, 80),
                "created_at": e.created_at,
            })).collect::<Vec<_>>(),
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return;
    }

    println!("=== Real Execution Report ===");
    println!(
        "Policy: kill_switch={} cloud={} local={}",
        policy.kill_switch_enabled, policy.allow_cloud_providers, policy.allow_local_providers
    );
    println!(
        "Budget: {} requests, {} tokens today",
        budget.requests_today, budget.total_tokens_today
    );
    println!("Recent: {} executions", executions.len());
    for e in &executions {
        println!(
            "  {} | {} | {} | {}",
            e.created_at,
            e.status,
            e.provider_id.as_deref().unwrap_or("auto"),
            cap_text(&e.task_summary, 40)
        );
    }
}

pub fn run_exec_reliability(provider: Option<&str>) {
    let providers = if let Some(p) = provider {
        vec![p.to_string()]
    } else {
        vec![
            "groq".into(),
            "gemini".into(),
            "cerebras".into(),
            "openrouter".into(),
            "ollama_local".into(),
        ]
    };

    println!("=== Provider Reliability ===");
    for pid in &providers {
        let db_path =
            std::path::PathBuf::from(std::env::var("CORTEX_DATA_DIR").unwrap_or_else(|_| {
                format!(
                    "{}/.cortex",
                    std::env::var("HOME").unwrap_or_else(|_| ".".into())
                )
            }))
            .join("cortex.db");
        if let Ok(db) = cortex_storage::db::Database::open(&db_path) {
            let probes = db
                .list_provider_probes_by_provider(pid, 5)
                .unwrap_or_default();
            let latest = db.latest_provider_probe(pid).unwrap_or(None);
            let (status, err) = match &latest {
                Some(r) => (r.status.as_str(), r.error_kind.as_deref().unwrap_or("-")),
                None => ("unknown", "-"),
            };
            println!(
                "  {} | status={} | probes={} | latest_error={}",
                pid,
                status,
                probes.len(),
                err
            );
        } else {
            println!("  {} | status=db_unavailable", pid);
        }
    }
    println!();
    println!("Circuit breaker: not yet persisted (in-memory)");
    println!("Run `cortex provider health` for probe-based health.");
    println!("Run `cortex exec policy` for safety policy.");
}

fn update_reliability_success(
    db: &cortex_storage::db::Database,
    provider_id: &str,
    model_id: &str,
    now: &str,
) {
    let _ = db.upsert_provider_reliability(
        provider_id,
        model_id,
        0,
        1,
        Some(now),
        None,
        None,
        "closed",
        None,
        now,
    );
}

fn update_reliability_failure(
    db: &cortex_storage::db::Database,
    provider_id: &str,
    model_id: &str,
    error_kind: &str,
    now: &str,
) {
    let (consecutive_failures, cooldown, circuit_state) = match error_kind {
        "auth_error" => (1, None, "open"),
        "rate_limited" => (1, Some(now_plus(60)), "closed"),
        _ => {
            let existing = db
                .get_provider_reliability(provider_id, model_id)
                .unwrap_or(None);
            let prev_failures = existing.map(|r| r.consecutive_failures).unwrap_or(0);
            let new_failures = prev_failures + 1;
            if new_failures >= 3 {
                (new_failures, None, "open")
            } else {
                (new_failures, None, "closed")
            }
        }
    };

    let _ = db.upsert_provider_reliability(
        provider_id,
        model_id,
        consecutive_failures,
        0,
        None,
        Some(now),
        cooldown.as_deref(),
        circuit_state,
        Some(error_kind),
        now,
    );
}

fn classify_error_kind(err_msg: &str) -> String {
    let lower = err_msg.to_lowercase();
    if lower.contains("rate limit") || lower.contains("429") {
        "rate_limited".into()
    } else if lower.contains("auth") || lower.contains("401") || lower.contains("403") {
        "auth_error".into()
    } else if lower.contains("billing") || lower.contains("quota") || lower.contains("402") {
        "billing_or_quota".into()
    } else if lower.contains("not found") || lower.contains("model") {
        "model_not_found".into()
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "timeout".into()
    } else if lower.contains("empty") {
        "empty_output".into()
    } else {
        "provider_error".into()
    }
}

fn now_plus(secs: u64) -> String {
    use std::time::Duration;
    (chrono::Utc::now() + Duration::from_secs(secs)).to_rfc3339()
}
