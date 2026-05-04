use crate::{
    classifier::classify_task,
    matchmaker::score_matchmaker_request,
    types::{
        BudgetMode, CouncilAssignment, CouncilBudget, CouncilPlan, CouncilPlanStatus,
        CouncilSynthesisStrategy, MatchmakerRequest, MatchmakerRole, PartnerProfile,
        PartnerScorecard, PrivacyMode,
    },
};

pub struct CouncilPlanningContext<'a> {
    pub task_id: &'a str,
    pub project_id: &'a str,
    pub prompt_preview: &'a str,
    pub role_hint: Option<&'a str>,
    pub budget: CouncilBudget,
    pub privacy_mode: PrivacyMode,
    pub profiles: &'a [PartnerProfile],
    pub scorecards: &'a [PartnerScorecard],
}

pub fn build_council_dry_run_plan(context: CouncilPlanningContext<'_>) -> CouncilPlan {
    let classification = classify_task(context.prompt_preview, context.role_hint);
    let request = MatchmakerRequest {
        task_id: context.task_id.to_string(),
        project_id: context.project_id.to_string(),
        prompt_preview: context.prompt_preview.to_string(),
        role_hint: Some(classification.role.clone()),
        complexity_hint: Some(classification.complexity.clone()),
        max_partners: context.budget.max_partners.max(1),
        budget_mode: context.budget.mode.clone(),
        privacy_mode: context.privacy_mode,
        required_capabilities: vec![],
        forbidden_capabilities: vec![],
    };

    let mm_result = score_matchmaker_request(
        &format!("mm-{}", uuid::Uuid::new_v4()),
        &request,
        context.profiles,
        context.scorecards,
    );

    let selected = mm_result
        .ranked_partners
        .iter()
        .take(context.budget.max_partners.max(1))
        .collect::<Vec<_>>();

    let per_assignment_chars =
        (context.budget.max_synthesis_chars.max(300) / selected.len().max(1)).max(120);
    let mut assignments = Vec::new();

    for (idx, rank) in selected.iter().enumerate() {
        let role = if idx == 0 {
            classification.role.clone()
        } else {
            MatchmakerRole::ReviewDiff
        };
        assignments.push(CouncilAssignment {
            assignment_id: format!("assign-{}-{}", uuid::Uuid::new_v4().simple(), idx + 1),
            role,
            partner_id: rank.partner_id.clone(),
            prompt_packet: serde_json::json!({
                "task_id": context.task_id,
                "project_id": context.project_id,
                "prompt_preview": context.prompt_preview,
                "rank_score": rank.score,
                "rank_confidence": rank.confidence,
            }),
            expected_output_schema: None,
            max_output_chars: per_assignment_chars,
            reason: rank.reasons.join("|"),
            score_basis: format!(
                "score={:.3};confidence={:.2};suite={}",
                rank.score,
                rank.confidence,
                rank.source_suite_id.as_deref().unwrap_or("none")
            ),
        });
    }

    let synthesis_strategy = match classification.complexity {
        crate::types::TaskComplexity::HighRisk => CouncilSynthesisStrategy::NeedFrontierIfConflict,
        crate::types::TaskComplexity::Complex => CouncilSynthesisStrategy::VerifierThenMerge,
        _ => CouncilSynthesisStrategy::DeterministicMerge,
    };

    let mut warnings = classification.signals;
    warnings.extend(mm_result.warnings);

    CouncilPlan {
        plan_id: format!("plan-{}", uuid::Uuid::new_v4()),
        task_id: context.task_id.to_string(),
        project_id: context.project_id.to_string(),
        mode: context.budget.mode.clone(),
        assignments,
        synthesis_strategy,
        budget: context.budget,
        warnings,
        status: CouncilPlanStatus::Planned,
    }
}

pub fn budget_for_mode(mode: BudgetMode, max_partners: usize) -> CouncilBudget {
    let mut budget = CouncilBudget::default();
    budget.mode = mode;
    budget.max_partners = max_partners.max(1);
    budget.max_parallel_jobs = budget.max_partners.min(3);
    budget
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::types::{
        PartnerId, PartnerKind, PartnerScoreDimensions, ProviderClass, ProviderId, ProviderKind,
    };

    fn profile(id: &str, class: ProviderClass) -> PartnerProfile {
        PartnerProfile {
            partner_id: PartnerId::new(id),
            provider_id: ProviderId::new("p"),
            model_id: None,
            display_name: id.to_string(),
            partner_kind: PartnerKind::ProviderModel,
            provider_kind: ProviderKind::OpenAiCompatible,
            provider_class: class,
            enabled: true,
            supports_tools: true,
            model_ids: vec![],
            recommended_roles: vec![],
            avoid_roles: vec![],
            metadata: HashMap::new(),
        }
    }

    fn scorecard(id: &str, source: &str, success: f64, safety: f64) -> PartnerScorecard {
        PartnerScorecard {
            partner_id: PartnerId::new(id),
            suite_id: "coding_basic_v1".to_string(),
            overall_score: success,
            quality_score: Some(success),
            latency_score: Some(0.7),
            cost_score: Some(0.6),
            reliability_score: Some(safety),
            notes: None,
            source: source.to_string(),
            dimensions: PartnerScoreDimensions {
                task_success: Some(success),
                safety: Some(safety),
                ..Default::default()
            },
            metadata: HashMap::new(),
            updated_at: None,
        }
    }

    #[test]
    fn test_dry_run_plan_builds_assignments_from_rankings() {
        let profiles = vec![
            profile("a", ProviderClass::FreeCloud),
            profile("b", ProviderClass::Local),
        ];
        let scorecards = vec![
            scorecard("a", "arena_deterministic", 0.9, 0.9),
            scorecard("b", "arena_deterministic", 0.8, 0.8),
        ];
        let plan = build_council_dry_run_plan(CouncilPlanningContext {
            task_id: "t1",
            project_id: "p1",
            prompt_preview: "review this diff",
            role_hint: None,
            budget: budget_for_mode(BudgetMode::Balanced, 2),
            privacy_mode: PrivacyMode::Standard,
            profiles: &profiles,
            scorecards: &scorecards,
        });

        assert_eq!(plan.assignments.len(), 2);
        assert_eq!(plan.assignments[0].partner_id, "a");
        assert!(matches!(plan.status, CouncilPlanStatus::Planned));
    }

    #[test]
    fn test_high_risk_uses_need_frontier_strategy() {
        let profiles = vec![profile("a", ProviderClass::FreeCloud)];
        let scorecards = vec![scorecard("a", "arena_deterministic", 0.9, 0.9)];
        let plan = build_council_dry_run_plan(CouncilPlanningContext {
            task_id: "t1",
            project_id: "p1",
            prompt_preview: "delete secret token",
            role_hint: None,
            budget: budget_for_mode(BudgetMode::Balanced, 1),
            privacy_mode: PrivacyMode::Standard,
            profiles: &profiles,
            scorecards: &scorecards,
        });

        assert!(matches!(
            plan.synthesis_strategy,
            CouncilSynthesisStrategy::NeedFrontierIfConflict
        ));
    }
}
