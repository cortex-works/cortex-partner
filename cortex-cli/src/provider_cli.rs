use crate::*;

pub(crate) fn handle_action(action: ProviderAction) -> anyhow::Result<()> {
    match action {
        ProviderAction::List => {
            let registry = load_registry().unwrap_or_else(|error| {
                eprintln!("Warning: could not load config: {}", error);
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
            run_free_list(load_registry().unwrap_or_else(|error| {
                eprintln!("Warning: could not load config: {}", error);
                ProviderRegistry::new()
            }));
        }
        ProviderAction::FreeDoctor => {
            run_free_doctor(load_registry().unwrap_or_else(|error| {
                eprintln!("Warning: could not load config: {}", error);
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
                    .map(|row| row.status == "error")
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
                            .map(|row| row.status == "success")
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
            let registry = load_registry().unwrap_or_else(|error| {
                eprintln!("Warning: could not load config: {}", error);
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

            for provider in providers {
                let mut provider_unhealthy = false;
                println!("--- {} ---", provider.display_name);
                println!("  provider_id: {}", provider.provider_id);

                if provider.models.is_empty() {
                    println!("  WARNING: no models configured");
                    provider_unhealthy = true;
                }

                println!("  class: {:?}", provider.class);
                println!("  kind: {:?}", provider.kind);

                if let Some(ref key_env) = provider.api_key_env {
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

                if provider.kind == cortex_core::types::ProviderKind::LocalOllama
                    && let Some(ref base_url) = provider.base_url
                {
                    println!("  local endpoint: {}", base_url);
                    match reqwest::blocking::get(format!("{}/api/tags", base_url.trim_end_matches('/'))) {
                        Ok(resp) if resp.status().is_success() => {
                            println!("  ollama_status: reachable");
                        }
                        Ok(resp) => {
                            println!("  ollama_status: HTTP {} (unreachable)", resp.status());
                            provider_unhealthy = true;
                        }
                        Err(error) => {
                            println!("  ollama_status: unreachable ({})", error);
                            provider_unhealthy = true;
                        }
                    }
                }

                let eff = registry.effective_limits(&provider.provider_id);
                if let Some(rpm) = eff.requests_per_minute {
                    println!("  rpm limit: {}", rpm);
                }
                if let Some(rpd) = eff.requests_per_day {
                    println!("  rpd limit: {}", rpd);
                }
                if let Some(ctx) = eff.context_window {
                    println!("  context_window: {}", ctx);
                }
                if let Some(max_output_tokens) = eff.max_output_tokens {
                    println!("  max_output_tokens: {}", max_output_tokens);
                }
                if let Some(max_parallel) = eff.max_parallel {
                    println!("  max_parallel: {}", max_parallel);
                }

                println!("  model count: {}", provider.models.len());
                for model in &provider.models {
                    let ctx = model
                        .limits
                        .context_window
                        .map(|value| value.to_string())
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
            let provider_id = cortex_core::types::ProviderId::new(&provider);
            let provider = registry
                .get_provider(&provider_id)
                .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider))?;

            println!("Provider: {}", provider.display_name);
            let Some(discovered) = fetch_provider_model_ids(provider, soft)? else {
                return Ok(());
            };

            println!("Discovered models:");
            for model_id in &discovered {
                println!("  {}", model_id);
            }

            println!("Configured models:");
            let verification = verify_configured_models(&provider.models, &discovered);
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
    }

    Ok(())
}
