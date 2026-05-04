use cortex_core::{synthesis::synthesize_deterministic, types::JobId};
use cortex_storage::db::{CouncilStore, Database};

#[derive(Debug, Clone)]
pub(crate) struct CouncilSynthesizeSummary {
    pub(crate) synthesis_id: String,
    pub(crate) plan_status: String,
    pub(crate) confidence: f64,
    pub(crate) needs_frontier: bool,
    pub(crate) contributors_json: String,
}

pub(crate) fn synthesize_council_plan(
    db: &Database,
    plan_id: &str,
) -> anyhow::Result<CouncilSynthesizeSummary> {
    let council = CouncilStore::new(db.conn());
    let plan_row = council
        .get_plan(plan_id)?
        .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
    let assignments = council.list_assignments(plan_id)?;
    let outputs = council.list_outputs(plan_id)?;

    if outputs.is_empty() {
        let synthesis_id = JobId::new().to_string();
        let contributors_json = "[]".to_string();
        let conflicts_json = serde_json::json!(["no_outputs"]).to_string();
        council.insert_synthesis(
            &synthesis_id,
            plan_id,
            &plan_row.synthesis_strategy,
            "needs_frontier",
            None,
            "[]",
            None,
            Some(0.0),
            &conflicts_json,
            &contributors_json,
            true,
            Some("NO_OUTPUTS"),
            "{}",
        )?;
        council.update_plan_status(plan_id, "needs_frontier")?;
        return Ok(CouncilSynthesizeSummary {
            synthesis_id,
            plan_status: "needs_frontier".to_string(),
            confidence: 0.0,
            needs_frontier: true,
            contributors_json,
        });
    }

    council.update_plan_status(plan_id, "synthesizing")?;

    let strategy = match plan_row.synthesis_strategy.as_str() {
        "verifier_then_merge" => cortex_core::types::CouncilSynthesisStrategy::VerifierThenMerge,
        "need_frontier_if_conflict" => {
            cortex_core::types::CouncilSynthesisStrategy::NeedFrontierIfConflict
        }
        _ => cortex_core::types::CouncilSynthesisStrategy::DeterministicMerge,
    };
    let budget = match plan_row.budget_mode.as_str() {
        "low" => cortex_core::types::BudgetMode::Low,
        "quality" => cortex_core::types::BudgetMode::Quality,
        _ => cortex_core::types::BudgetMode::Balanced,
    };
    let core_assignments: Vec<cortex_core::types::CouncilAssignment> = assignments
        .iter()
        .map(|a| cortex_core::types::CouncilAssignment {
            assignment_id: a.assignment_id.clone(),
            role: cortex_core::types::MatchmakerRole::from_hint(&a.role),
            partner_id: a.partner_id.clone(),
            prompt_packet: serde_json::json!({}),
            expected_output_schema: None,
            max_output_chars: a.max_output_chars as usize,
            reason: a.reason.clone().unwrap_or_default(),
            score_basis: a.score_basis_json.clone(),
        })
        .collect();

    let core_plan = cortex_core::types::CouncilPlan {
        plan_id: plan_row.plan_id.clone(),
        task_id: plan_row.task_hash.clone(),
        project_id: plan_row.project_id.clone(),
        mode: budget,
        assignments: core_assignments,
        synthesis_strategy: strategy,
        budget: cortex_core::types::CouncilBudget::default(),
        warnings: vec![],
        status: cortex_core::types::CouncilPlanStatus::Planned,
    };

    let worker_outputs: Vec<cortex_core::synthesis::CouncilWorkerOutput> = outputs
        .iter()
        .map(|o| {
            let excerpt = serde_json::from_str::<serde_json::Value>(&o.metadata_json)
                .ok()
                .and_then(|value| {
                    value
                        .get("synthesis_excerpt")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_else(|| o.output_preview.clone().unwrap_or_default());
            cortex_core::synthesis::CouncilWorkerOutput {
                assignment_id: o.assignment_id.clone(),
                partner_id: o.partner_id.clone(),
                text: excerpt,
                confidence: o.confidence.unwrap_or(0.5),
            }
        })
        .collect();

    let result = synthesize_deterministic(&core_plan, &worker_outputs);
    let synthesis_id = JobId::new().to_string();
    let needs_frontier = result.needs_frontier_judge;
    let conflicts_json = serde_json::to_string(&result.conflicts).unwrap_or_default();
    let contributors_json = serde_json::to_string(&result.used_assignments).unwrap_or_default();
    let syn_status = if needs_frontier {
        "needs_frontier"
    } else {
        "done"
    };
    let final_plan_status = if needs_frontier {
        "needs_frontier"
    } else {
        "done"
    };

    let persist_result = (|| -> anyhow::Result<()> {
        council.insert_synthesis(
            &synthesis_id,
            plan_id,
            &plan_row.synthesis_strategy,
            syn_status,
            Some(result.merged_text.as_str()),
            "[]",
            None,
            Some(result.confidence),
            &conflicts_json,
            &contributors_json,
            needs_frontier,
            Some(result.merged_text.as_str()),
            "{}",
        )?;
        council.update_plan_status(plan_id, final_plan_status)?;
        Ok(())
    })();

    if let Err(error) = persist_result {
        let _ = council.update_plan_status(plan_id, "failed");
        return Err(error);
    }

    Ok(CouncilSynthesizeSummary {
        synthesis_id,
        plan_status: final_plan_status.to_string(),
        confidence: result.confidence,
        needs_frontier,
        contributors_json,
    })
}
