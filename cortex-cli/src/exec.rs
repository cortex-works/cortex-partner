use std::time::Instant;

use cortex_adapters::traits::ModelAdapter;
use cortex_core::types::*;
use cortex_core::valve::hash_input;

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
        anyhow::bail!("Real execution kill switch is active. Set CORTEX_REAL_EXECUTION_KILL_SWITCH=false to re-enable.");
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
                None, None, None, None, &now,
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
                    usage.as_ref().and_then(|u| u.prompt_tokens.map(|t| t as i64)),
                    usage.as_ref().and_then(|u| u.completion_tokens.map(|t| t as i64)),
                    usage.as_ref().and_then(|u| u.total_tokens.map(|t| t as i64)),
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

            Ok((output, usage, vec![attempt_id]))
        }
        Err(e) => {
            let err_msg = format!("{}", e);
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
        "openrouter" => Some("openrouter/free"),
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
