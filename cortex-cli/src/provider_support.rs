use crate::partner_support::provider_kind_label;
use crate::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelVerification {
    pub(crate) model_id: String,
    pub(crate) found: bool,
}

pub(crate) fn verify_configured_models(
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

pub(crate) fn fetch_provider_model_ids(
    provider: &ProviderConfig,
    soft: bool,
) -> anyhow::Result<Option<Vec<String>>> {
    match provider.kind {
        ProviderKind::OpenAiCompatible => {
            let key_env = provider
                .api_key_env
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("api_key_env missing for {}", provider.provider_id))?;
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

pub(crate) fn run_free_list(registry: ProviderRegistry) {
    let cards = registry.list_provider_cards();
    let free_providers: Vec<_> = cards.iter().filter(|card| card.provider.free_first).collect();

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
            .map(|value| value == "true")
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

pub(crate) fn run_free_doctor(registry: ProviderRegistry) {
    let cards = registry.list_provider_cards();
    let free_providers: Vec<_> = cards.iter().filter(|card| card.provider.free_first).collect();

    println!("=== Free Provider Doctor ===");
    let gate = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|value| value == "true")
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

        println!("  {} ({})", card.provider.display_name, card.provider.provider_id);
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

pub(crate) fn run_provider_probe(
    db: &cortex_storage::db::Database,
    provider_id: &str,
    model_id: Option<&str>,
) -> anyhow::Result<()> {
    let gate = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|value| value == "true")
        .unwrap_or(false);

    if !gate {
        anyhow::bail!("CORTEX_ENABLE_REAL_PROVIDERS must be set to 'true'");
    }

    let registry = load_registry()?;
    let provider_id_value = ProviderId::new(provider_id);
    let provider = registry
        .get_provider(&provider_id_value)
        .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider_id))?;

    if !provider.safe_for_alpha_probe {
        anyhow::bail!("provider {} is not safe for alpha probe", provider_id);
    }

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
        let adapter = cortex_adapters::ollama::OllamaAdapter::new(provider_id, model, Some(base_url));
        let runtime = tokio::runtime::Runtime::new()?;
        let result: Result<(), anyhow::Error> = runtime.block_on(async {
            let response = adapter
                .complete(cortex_core::types::ModelRequest {
                    user: prompt.to_string(),
                    max_output_tokens: Some(5),
                    ..Default::default()
                })
                .await?;
            let latency = start.elapsed().as_millis() as u64;
            let output_preview = cap_output_preview(&response.text, 120);
            let output_hash = hash_input(&response.text);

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
        if let Err(error) = result {
            let error_message = error.to_string();
            let safe_message = cap_output_preview(&error_message, 200);
            println!("  provider_id: {}", provider_id);
            println!("  model_id: {}", model);
            println!("  status: error");
            println!("  error: {}", safe_message);
            println!("  prompt_hash: {}", prompt_hash);

            let _ = db.insert_provider_probe(
                &uuid::Uuid::new_v4().to_string(),
                provider_id,
                model,
                "error",
                Some(&safe_message),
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
            let runtime = tokio::runtime::Runtime::new()?;
            runtime.block_on(async {
                let response = adapter
                    .complete(cortex_core::types::ModelRequest {
                        user: prompt.to_string(),
                        max_output_tokens: Some(5),
                        ..Default::default()
                    })
                    .await?;
                let latency = start.elapsed().as_millis() as u64;
                let output_preview = cap_output_preview(&response.text, 120);
                let output_hash = hash_input(&response.text);

                println!("  provider_id: {}", provider_id);
                println!("  model_id: {}", model);
                println!("  status: ok");
                println!("  latency_ms: {}", latency);
                println!("  output_preview: {}", output_preview);
                println!("  output_hash: {}", output_hash);
                println!("  prompt_hash: {}", prompt_hash);
                if let Some(usage) = &response.usage {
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
                    response.usage.as_ref().and_then(|usage| usage.prompt_tokens.map(|tokens| tokens as i64)),
                    response.usage.as_ref().and_then(|usage| usage.completion_tokens.map(|tokens| tokens as i64)),
                    response.usage.as_ref().and_then(|usage| usage.total_tokens.map(|tokens| tokens as i64)),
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
            let runtime = tokio::runtime::Runtime::new()?;
            runtime.block_on(async {
                let response = adapter
                    .complete(cortex_core::types::ModelRequest {
                        user: prompt.to_string(),
                        max_output_tokens: Some(5),
                        ..Default::default()
                    })
                    .await?;
                let latency = start.elapsed().as_millis() as u64;
                let output_preview = cap_output_preview(&response.text, 120);
                let output_hash = hash_input(&response.text);

                println!("  provider_id: {}", provider_id);
                println!("  model_id: {}", model);
                println!("  status: ok");
                println!("  latency_ms: {}", latency);
                println!("  output_preview: {}", output_preview);
                println!("  output_hash: {}", output_hash);
                println!("  prompt_hash: {}", prompt_hash);
                if let Some(usage) = &response.usage {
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
                    response.usage.as_ref().and_then(|usage| usage.prompt_tokens.map(|tokens| tokens as i64)),
                    response.usage.as_ref().and_then(|usage| usage.completion_tokens.map(|tokens| tokens as i64)),
                    response.usage.as_ref().and_then(|usage| usage.total_tokens.map(|tokens| tokens as i64)),
                    None,
                    "cli-probe",
                    &chrono::Utc::now().to_rfc3339(),
                );
                Ok(())
            })
        }
        _ => anyhow::bail!("unsupported provider kind for probe: {:?}", provider.kind),
    };

    if let Err(error) = result {
        let error_message = error.to_string();
        let safe_message = cap_output_preview(&error_message, 200);
        println!("  provider_id: {}", provider_id);
        println!("  model_id: {}", model);
        println!("  status: error");
        println!("  error: {}", safe_message);
        println!("  prompt_hash: {}", prompt_hash);

        let _ = db.insert_provider_probe(
            &uuid::Uuid::new_v4().to_string(),
            provider_id,
            model,
            "error",
            Some(&safe_message),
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

pub(crate) fn get_fallback_models(provider_id: &str) -> Vec<String> {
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

pub(crate) fn run_provider_health(db: &cortex_storage::db::Database, json: bool) {
    let free_ids = ["groq", "gemini", "cerebras", "openrouter", "ollama_local"];
    let mut results: Vec<serde_json::Value> = Vec::new();

    for provider_id in &free_ids {
        let latest = db.latest_provider_probe(provider_id).unwrap_or(None);
        let (status, model, latency, error) = match &latest {
            Some(row) => (
                row.status.as_str(),
                row.model_id.as_str(),
                row.latency_ms,
                row.error_kind.as_deref().unwrap_or(""),
            ),
            None => ("unknown", "none", 0i64, ""),
        };

        let key_present = std::env::var(match *provider_id {
            "groq" => "GROQ_API_KEY",
            "gemini" => "GEMINI_API_KEY",
            "cerebras" => "CEREBRAS_API_KEY",
            "openrouter" => "OPENROUTER_API_KEY",
            _ => "",
        })
        .is_ok();

        let output_quality = match status {
            "success" => "ok",
            "error" if error.contains("Rate limited") => "rate_limited",
            "error" if error.contains("Authentication") || error.contains("AuthError") => "auth_error",
            "error" => "unknown",
            _ => "unknown",
        };

        let recommendation = if *provider_id == "ollama_local" && status == "success" {
            "best_for_local_private"
        } else if *provider_id == "groq" && status == "success" {
            "best_for_fast_routine"
        } else if *provider_id == "cerebras" && status == "success" {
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
                "provider_id": provider_id,
                "key_present": key_present,
                "latest_status": status,
                "latest_model": model,
                "latest_latency_ms": latency,
                "latest_error": error,
                "output_quality": output_quality,
                "recommendation": recommendation,
            }));
        } else {
            println!(
                "  {} | key={} | status={} | model={} | {}ms | {} | {}",
                provider_id,
                if key_present { "yes" } else { "no" },
                status,
                model,
                latency,
                output_quality,
                recommendation
            );
        }
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&results).unwrap_or_default());
    }
}

pub(crate) fn run_provider_recommend(db: &cortex_storage::db::Database) {
    let best: Vec<(&str, &str, &str)> = [
        ("ollama_local", "ollama_local", "best_for_local_private"),
        ("groq", "groq", "best_for_fast_routine"),
        ("cerebras", "cerebras", "good_fast_cloud"),
        ("gemini", "gemini", "retry_later"),
        ("openrouter", "openrouter", "fallback_only"),
    ]
    .iter()
    .map(|(provider_id, name, default_recommendation)| {
        let latest = db.latest_provider_probe(provider_id).unwrap_or(None);
        let status = latest.as_ref().map(|row| row.status.as_str()).unwrap_or("unknown");
        let recommendation = if status == "success" {
            default_recommendation
        } else {
            "check_status"
        };
        (*provider_id, *name, recommendation)
    })
    .collect();

    println!("=== Provider Recommendations ===");
    println!("Based on latest probe observations:");
    println!();
    for (provider_id, _name, recommendation) in &best {
        if *provider_id == "ollama_local" {
            println!("  Ollama (Local): {}", recommendation);
            println!("    Use for: private local, no API key, no rate limits");
        } else if *provider_id == "groq" {
            println!("  Groq: {}", recommendation);
            println!("    Use for: fast routine tasks, low latency");
        } else if *provider_id == "cerebras" {
            println!("  Cerebras: {}", recommendation);
            println!("    Use for: fast cloud fallback, large context");
        } else if *provider_id == "gemini" {
            println!("  Gemini: {}", recommendation);
            println!("    Use for: high-capability tasks, large context window");
        } else if *provider_id == "openrouter" {
            println!("  OpenRouter: {}", recommendation);
            println!("    Use for: multi-model access, opportunistic fallback");
        }
        println!();
    }
    println!("Run `cortex provider probe --provider <id> --try-fallbacks` to retry providers.");
    println!("Run `cortex provider probe-history` to see all attempts.");
}

pub(crate) fn run_probe_history(db: &cortex_storage::db::Database, provider_id: Option<&str>) {
    let rows = if let Some(provider_id) = provider_id {
        db.list_provider_probes_by_provider(provider_id, 20)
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
        if let Some(preview) = &row.output_preview {
            println!("    preview: {}", preview);
        }
        if let Some(error) = &row.error_kind {
            println!("    error: {}", error);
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