use crate::partner_support::{effective_score_dimensions, parse_string_list};
use crate::*;

pub(crate) fn parse_matchmaker_role(role: &str) -> anyhow::Result<MatchmakerRole> {
    let parsed = MatchmakerRole::from_hint(role);
    if matches!(parsed, MatchmakerRole::Unknown) {
        anyhow::bail!("unknown role: {}", role);
    }
    Ok(parsed)
}

pub(crate) fn parse_budget_mode(mode: &str) -> anyhow::Result<BudgetMode> {
    match mode.trim().to_ascii_lowercase().as_str() {
        "low" => Ok(BudgetMode::Low),
        "balanced" => Ok(BudgetMode::Balanced),
        "quality" => Ok(BudgetMode::Quality),
        _ => anyhow::bail!("unknown budget mode: {}", mode),
    }
}

pub(crate) fn parse_privacy_mode(mode: &str) -> anyhow::Result<PrivacyMode> {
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

pub(crate) fn load_matchmaker_inputs(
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

pub(crate) fn ensure_matchmaker_profiles(profiles: &[PartnerProfile]) -> anyhow::Result<()> {
    if profiles.is_empty() {
        anyhow::bail!("no partner profiles found; run `cortex partner sync` first");
    }
    Ok(())
}

pub(crate) fn list_or_dash(values: &[String]) -> String {
    if values.is_empty() {
        "-".to_string()
    } else {
        values.join("|")
    }
}