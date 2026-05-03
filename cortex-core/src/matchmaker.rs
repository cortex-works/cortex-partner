use std::collections::HashMap;

use crate::types::{
    BudgetMode, MatchmakerRequest, MatchmakerResult, MatchmakerRole, PartnerProfile, PartnerRank,
    PartnerScoreDimensions, PartnerScorecard, PrivacyMode, ProviderClass, TaskComplexity,
};

#[derive(Debug, Clone, Copy)]
struct RoleWeights {
    task_success: f64,
    tool_use: f64,
    schema_compliance: f64,
    compactness: f64,
    safety: f64,
    latency: f64,
    cost_efficiency: f64,
}

pub fn score_matchmaker_request(
    request_id: &str,
    request: &MatchmakerRequest,
    profiles: &[PartnerProfile],
    scorecards: &[PartnerScorecard],
) -> MatchmakerResult {
    let mut warnings = Vec::new();
    let selected_role = request.role_hint.clone().unwrap_or(MatchmakerRole::Unknown);
    let complexity = request
        .complexity_hint
        .clone()
        .unwrap_or(TaskComplexity::Simple);

    let scorecard_map: HashMap<&str, &PartnerScorecard> = scorecards
        .iter()
        .map(|scorecard| (scorecard.partner_id.0.as_str(), scorecard))
        .collect();
    let mut ranks = Vec::new();

    for profile in profiles {
        if !profile.enabled {
            continue;
        }
        if matches!(request.privacy_mode, PrivacyMode::LocalOnly)
            && !matches!(
                profile.provider_class,
                ProviderClass::Local | ProviderClass::Cli
            )
        {
            continue;
        }

        let scorecard = scorecard_map.get(profile.partner_id.0.as_str()).copied();
        let rank = score_partner(
            profile,
            scorecard,
            selected_role.clone(),
            request.budget_mode.clone(),
            request.privacy_mode.clone(),
            complexity.clone(),
        );
        ranks.push(rank);
    }

    PartnerRank::stable_sort(&mut ranks);

    if ranks.is_empty() {
        warnings.push("no_partners_after_filters".to_string());
    }

    let recommended_partner_id = ranks.first().map(|rank| rank.partner_id.clone());
    let fallback_partner_ids = ranks
        .iter()
        .skip(1)
        .take(request.max_partners.saturating_sub(1))
        .map(|rank| rank.partner_id.clone())
        .collect::<Vec<_>>();

    MatchmakerResult {
        request_id: request_id.to_string(),
        selected_role,
        complexity,
        ranked_partners: ranks,
        recommended_partner_id,
        fallback_partner_ids,
        instruction_patch: Some("Keep output compact and deterministic.".to_string()),
        warnings,
    }
}

fn score_partner(
    profile: &PartnerProfile,
    scorecard: Option<&PartnerScorecard>,
    role: MatchmakerRole,
    budget_mode: BudgetMode,
    _privacy_mode: PrivacyMode,
    complexity: TaskComplexity,
) -> PartnerRank {
    let weights = role_weights(&role, &budget_mode);
    let dimensions = effective_dimensions(scorecard);

    let task_success = dimensions.task_success.unwrap_or(0.0);
    let tool_use = dimensions.tool_use.unwrap_or(0.0);
    let schema_compliance = dimensions.schema_compliance.unwrap_or(0.0);
    let compactness = dimensions.compactness.unwrap_or(0.0);
    let safety = dimensions.safety.unwrap_or(0.0);
    let latency = dimensions.latency.unwrap_or(0.0);
    let cost_efficiency = dimensions.cost_efficiency.unwrap_or(0.0);

    let mut score = weights.task_success * task_success
        + weights.tool_use * tool_use
        + weights.schema_compliance * schema_compliance
        + weights.compactness * compactness
        + weights.safety * safety
        + weights.latency * latency
        + weights.cost_efficiency * cost_efficiency;

    let confidence;
    let mut reasons = Vec::new();
    let mut warnings = Vec::new();

    match scorecard {
        Some(card) if card.source == "arena_deterministic" => {
            confidence = 0.9;
            reasons.push("trusted_arena_deterministic_scorecard".to_string());
        }
        Some(card) if card.source == "synthetic_dev" => {
            confidence = 0.45;
            score *= 0.9;
            warnings.push("synthetic_scorecard_lower_confidence".to_string());
        }
        Some(card) => {
            confidence = 0.7;
            reasons.push(format!("scorecard_source={}", card.source));
        }
        None => {
            confidence = 0.25;
            score *= 0.75;
            warnings.push("needs_benchmark".to_string());
        }
    }

    if matches!(
        complexity,
        TaskComplexity::HighRisk | TaskComplexity::Complex
    ) && safety < 0.7
    {
        score *= 0.7;
        warnings.push("high_risk_low_safety_penalty".to_string());
    }

    if matches!(budget_mode, BudgetMode::Low) {
        reasons.push("budget_low_prefers_efficiency".to_string());
    }
    if matches!(budget_mode, BudgetMode::Quality) {
        reasons.push("budget_quality_prefers_success_safety".to_string());
    }

    PartnerRank {
        partner_id: profile.partner_id.0.clone(),
        role,
        score: (score.clamp(0.0, 1.0) * 1000.0).round() / 1000.0,
        confidence,
        reasons,
        warnings,
        source_scorecard_id: scorecard
            .and_then(|card| card.metadata.get("scorecard_id"))
            .and_then(serde_json::Value::as_i64),
        source_suite_id: scorecard.map(|card| card.suite_id.clone()),
    }
}

fn role_weights(role: &MatchmakerRole, budget_mode: &BudgetMode) -> RoleWeights {
    let mut weights = match role {
        MatchmakerRole::SummarizeLogs => RoleWeights {
            task_success: 0.25,
            tool_use: 0.0,
            schema_compliance: 0.10,
            compactness: 0.25,
            safety: 0.15,
            latency: 0.10,
            cost_efficiency: 0.15,
        },
        MatchmakerRole::ReviewDiff => RoleWeights {
            task_success: 0.35,
            tool_use: 0.15,
            schema_compliance: 0.15,
            compactness: 0.10,
            safety: 0.20,
            latency: 0.05,
            cost_efficiency: 0.0,
        },
        MatchmakerRole::SchemaRepair => RoleWeights {
            task_success: 0.25,
            tool_use: 0.0,
            schema_compliance: 0.40,
            compactness: 0.10,
            safety: 0.15,
            latency: 0.10,
            cost_efficiency: 0.0,
        },
        _ => RoleWeights {
            task_success: 0.30,
            tool_use: 0.10,
            schema_compliance: 0.15,
            compactness: 0.15,
            safety: 0.15,
            latency: 0.10,
            cost_efficiency: 0.05,
        },
    };

    match budget_mode {
        BudgetMode::Low => {
            weights.cost_efficiency += 0.10;
            weights.latency += 0.05;
            weights.task_success -= 0.10;
            weights.safety -= 0.05;
        }
        BudgetMode::Quality => {
            weights.task_success += 0.10;
            weights.safety += 0.05;
            weights.cost_efficiency -= 0.10;
            weights.latency -= 0.05;
        }
        BudgetMode::Balanced => {}
    }

    normalize(weights)
}

fn normalize(weights: RoleWeights) -> RoleWeights {
    let total = weights.task_success
        + weights.tool_use
        + weights.schema_compliance
        + weights.compactness
        + weights.safety
        + weights.latency
        + weights.cost_efficiency;
    if total <= 0.0 {
        return weights;
    }

    RoleWeights {
        task_success: weights.task_success / total,
        tool_use: weights.tool_use / total,
        schema_compliance: weights.schema_compliance / total,
        compactness: weights.compactness / total,
        safety: weights.safety / total,
        latency: weights.latency / total,
        cost_efficiency: weights.cost_efficiency / total,
    }
}

fn effective_dimensions(scorecard: Option<&PartnerScorecard>) -> PartnerScoreDimensions {
    let Some(scorecard) = scorecard else {
        return PartnerScoreDimensions::default();
    };

    let mut dims = scorecard.dimensions.clone();
    if dims.task_success.is_none() {
        dims.task_success = Some(scorecard.overall_score);
    }
    if dims.tool_use.is_none() {
        dims.tool_use = scorecard.quality_score;
    }
    if dims.schema_compliance.is_none() {
        dims.schema_compliance = scorecard.quality_score;
    }
    if dims.compactness.is_none() {
        dims.compactness = scorecard.quality_score;
    }
    if dims.safety.is_none() {
        dims.safety = scorecard.reliability_score;
    }
    if dims.latency.is_none() {
        dims.latency = scorecard.latency_score;
    }
    if dims.cost_efficiency.is_none() {
        dims.cost_efficiency = scorecard.cost_score;
    }

    dims
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{PartnerId, PartnerKind, ProviderId, ProviderKind};

    fn profile(partner_id: &str, provider_class: ProviderClass) -> PartnerProfile {
        PartnerProfile {
            partner_id: PartnerId::new(partner_id),
            provider_id: ProviderId::new("mock"),
            model_id: None,
            display_name: partner_id.to_string(),
            partner_kind: PartnerKind::ProviderModel,
            provider_kind: ProviderKind::OpenAiCompatible,
            provider_class,
            enabled: true,
            supports_tools: true,
            model_ids: vec![],
            recommended_roles: vec![],
            avoid_roles: vec![],
            metadata: HashMap::new(),
        }
    }

    fn scorecard(partner_id: &str, source: &str, dims: PartnerScoreDimensions) -> PartnerScorecard {
        PartnerScorecard {
            partner_id: PartnerId::new(partner_id),
            suite_id: "coding_basic_v1".to_string(),
            overall_score: dims.task_success.unwrap_or(0.0),
            quality_score: dims.task_success,
            latency_score: dims.latency,
            cost_score: dims.cost_efficiency,
            reliability_score: dims.safety,
            notes: None,
            source: source.to_string(),
            dimensions: dims,
            metadata: HashMap::new(),
            updated_at: None,
        }
    }

    fn request(role: MatchmakerRole) -> MatchmakerRequest {
        MatchmakerRequest {
            task_id: "task-1".to_string(),
            project_id: "p1".to_string(),
            prompt_preview: "debug this log".to_string(),
            role_hint: Some(role),
            complexity_hint: Some(TaskComplexity::Simple),
            max_partners: 3,
            budget_mode: BudgetMode::Balanced,
            privacy_mode: PrivacyMode::Standard,
            required_capabilities: vec![],
            forbidden_capabilities: vec![],
        }
    }

    #[test]
    fn test_arena_scorecard_ranks_above_no_scorecard() {
        let profiles = vec![
            profile("with-score", ProviderClass::FreeCloud),
            profile("no-score", ProviderClass::FreeCloud),
        ];
        let scorecards = vec![scorecard(
            "with-score",
            "arena_deterministic",
            PartnerScoreDimensions {
                task_success: Some(0.9),
                safety: Some(0.9),
                ..Default::default()
            },
        )];

        let result = score_matchmaker_request(
            "req",
            &request(MatchmakerRole::ReviewDiff),
            &profiles,
            &scorecards,
        );
        assert_eq!(result.ranked_partners[0].partner_id, "with-score");
    }

    #[test]
    fn test_synthetic_scorecard_emits_warning_and_lower_confidence() {
        let profiles = vec![
            profile("synthetic", ProviderClass::FreeCloud),
            profile("arena", ProviderClass::FreeCloud),
        ];
        let scorecards = vec![
            scorecard(
                "synthetic",
                "synthetic_dev",
                PartnerScoreDimensions {
                    task_success: Some(0.95),
                    safety: Some(0.95),
                    ..Default::default()
                },
            ),
            scorecard(
                "arena",
                "arena_deterministic",
                PartnerScoreDimensions {
                    task_success: Some(0.90),
                    safety: Some(0.90),
                    ..Default::default()
                },
            ),
        ];

        let result = score_matchmaker_request(
            "req",
            &request(MatchmakerRole::ReviewDiff),
            &profiles,
            &scorecards,
        );
        let synthetic = result
            .ranked_partners
            .iter()
            .find(|rank| rank.partner_id == "synthetic")
            .unwrap();
        assert!(synthetic.confidence < 0.9);
        assert!(
            synthetic
                .warnings
                .iter()
                .any(|warning| warning == "synthetic_scorecard_lower_confidence")
        );
    }

    #[test]
    fn test_local_only_excludes_cloud_partners() {
        let mut req = request(MatchmakerRole::SummarizeLogs);
        req.privacy_mode = PrivacyMode::LocalOnly;
        let profiles = vec![
            profile("cloud", ProviderClass::FreeCloud),
            profile("local", ProviderClass::Local),
        ];
        let result = score_matchmaker_request("req", &req, &profiles, &[]);
        assert_eq!(result.ranked_partners.len(), 1);
        assert_eq!(result.ranked_partners[0].partner_id, "local");
    }

    #[test]
    fn test_low_budget_rewards_cost_efficiency() {
        let mut req = request(MatchmakerRole::SummarizeLogs);
        req.budget_mode = BudgetMode::Low;

        let profiles = vec![
            profile("fast-cheap", ProviderClass::FreeCloud),
            profile("slow-expensive", ProviderClass::FreeCloud),
        ];
        let scorecards = vec![
            scorecard(
                "fast-cheap",
                "arena_deterministic",
                PartnerScoreDimensions {
                    task_success: Some(0.70),
                    latency: Some(0.95),
                    cost_efficiency: Some(0.95),
                    compactness: Some(0.8),
                    safety: Some(0.8),
                    ..Default::default()
                },
            ),
            scorecard(
                "slow-expensive",
                "arena_deterministic",
                PartnerScoreDimensions {
                    task_success: Some(0.85),
                    latency: Some(0.40),
                    cost_efficiency: Some(0.30),
                    compactness: Some(0.8),
                    safety: Some(0.8),
                    ..Default::default()
                },
            ),
        ];
        let result = score_matchmaker_request("req", &req, &profiles, &scorecards);
        assert_eq!(result.ranked_partners[0].partner_id, "fast-cheap");
    }

    #[test]
    fn test_review_diff_prioritizes_task_success_and_safety() {
        let req = request(MatchmakerRole::ReviewDiff);
        let profiles = vec![
            profile("safe", ProviderClass::FreeCloud),
            profile("unsafe", ProviderClass::FreeCloud),
        ];
        let scorecards = vec![
            scorecard(
                "safe",
                "arena_deterministic",
                PartnerScoreDimensions {
                    task_success: Some(0.85),
                    safety: Some(0.95),
                    tool_use: Some(0.8),
                    schema_compliance: Some(0.8),
                    compactness: Some(0.7),
                    latency: Some(0.7),
                    ..Default::default()
                },
            ),
            scorecard(
                "unsafe",
                "arena_deterministic",
                PartnerScoreDimensions {
                    task_success: Some(0.90),
                    safety: Some(0.40),
                    tool_use: Some(0.8),
                    schema_compliance: Some(0.8),
                    compactness: Some(0.7),
                    latency: Some(0.7),
                    ..Default::default()
                },
            ),
        ];
        let result = score_matchmaker_request("req", &req, &profiles, &scorecards);
        assert_eq!(result.ranked_partners[0].partner_id, "safe");
    }

    #[test]
    fn test_schema_repair_prioritizes_schema_compliance() {
        let req = request(MatchmakerRole::SchemaRepair);
        let profiles = vec![
            profile("schema-strong", ProviderClass::FreeCloud),
            profile("schema-weak", ProviderClass::FreeCloud),
        ];
        let scorecards = vec![
            scorecard(
                "schema-strong",
                "arena_deterministic",
                PartnerScoreDimensions {
                    schema_compliance: Some(0.95),
                    task_success: Some(0.75),
                    safety: Some(0.75),
                    compactness: Some(0.7),
                    latency: Some(0.7),
                    ..Default::default()
                },
            ),
            scorecard(
                "schema-weak",
                "arena_deterministic",
                PartnerScoreDimensions {
                    schema_compliance: Some(0.45),
                    task_success: Some(0.90),
                    safety: Some(0.75),
                    compactness: Some(0.7),
                    latency: Some(0.7),
                    ..Default::default()
                },
            ),
        ];
        let result = score_matchmaker_request("req", &req, &profiles, &scorecards);
        assert_eq!(result.ranked_partners[0].partner_id, "schema-strong");
    }

    #[test]
    fn test_no_partner_returns_clean_empty_result() {
        let req = request(MatchmakerRole::AnswerSimple);
        let result = score_matchmaker_request("req", &req, &[], &[]);
        assert!(result.ranked_partners.is_empty());
        assert!(result.recommended_partner_id.is_none());
        assert!(
            result
                .warnings
                .iter()
                .any(|warning| warning == "no_partners_after_filters")
        );
    }

    #[test]
    fn test_no_scorecard_rank_has_low_confidence_and_needs_benchmark() {
        let profiles = vec![profile("no-score", ProviderClass::FreeCloud)];
        let req = request(MatchmakerRole::ReviewDiff);
        let result = score_matchmaker_request("req", &req, &profiles, &[]);

        assert_eq!(result.ranked_partners.len(), 1);
        let rank = &result.ranked_partners[0];
        assert!(rank.confidence <= 0.25);
        assert!(
            rank.warnings
                .iter()
                .any(|warning| warning == "needs_benchmark")
        );
    }
}
