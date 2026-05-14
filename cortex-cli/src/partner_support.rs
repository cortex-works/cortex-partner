use crate::*;

pub(crate) fn resolve_arena_max_tool_calls(
    simulate_tools: bool,
    max_tool_calls: Option<usize>,
) -> usize {
    if !simulate_tools {
        return max_tool_calls.unwrap_or(0);
    }
    max_tool_calls.unwrap_or(1)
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

pub(crate) fn classify_partner_kind(provider: &ProviderConfig, model: &ModelConfig) -> &'static str {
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

pub(crate) fn provider_kind_label(kind: &ProviderKind) -> &'static str {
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

fn derive_partner_roles(provider: &ProviderConfig, model: &ModelConfig) -> (Vec<String>, Vec<String>) {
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

    if matches!(provider.class, ProviderClass::FreeCloud | ProviderClass::CheapCloud) {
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

pub(crate) fn parse_string_list(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

fn parse_score_dimensions(json: &str) -> PartnerScoreDimensions {
    serde_json::from_str(json).unwrap_or_default()
}

pub(crate) fn format_string_list(values: &[String]) -> String {
    if values.is_empty() {
        "none".to_string()
    } else {
        values.join(", ")
    }
}

pub(crate) fn format_score_dimensions(dimensions: &PartnerScoreDimensions) -> String {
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

fn dimensions_from_generic_scores(scorecard: &cortex_storage::db::PartnerScorecardRow) -> PartnerScoreDimensions {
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

pub(crate) fn effective_score_dimensions(
    scorecard: &cortex_storage::db::PartnerScorecardRow,
) -> PartnerScoreDimensions {
    let dimensions = parse_score_dimensions(&scorecard.dimensions_json);
    if dimensions == PartnerScoreDimensions::default() {
        dimensions_from_generic_scores(scorecard)
    } else {
        dimensions
    }
}

pub(crate) fn recommendation_roles(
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

pub(crate) fn recommendation_confidence(
    scorecard: Option<&cortex_storage::db::PartnerScorecardRow>,
) -> &'static str {
    match scorecard {
        None => "low",
        Some(scorecard) if scorecard_is_synthetic(scorecard) => "low",
        Some(scorecard) if scorecard_is_real_benchmark(scorecard) => "high",
        Some(_) => "medium",
    }
}

pub(crate) fn synthetic_scorecard_warning(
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

pub(crate) fn seed_synthetic_scorecard(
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

pub(crate) fn score_recommendation_label(overall_score: f64) -> &'static str {
    if overall_score >= 0.85 {
        "recommended"
    } else if overall_score >= 0.70 {
        "usable_with_guardrails"
    } else {
        "experimental_only"
    }
}

pub(crate) fn sync_partner_profiles(db: &Database, registry: &ProviderRegistry) -> anyhow::Result<usize> {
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

pub(crate) fn sync_cli_engine_partner_profiles(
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