use crate::types::{CouncilPlan, CouncilSynthesisStrategy};

#[derive(Debug, Clone, PartialEq)]
pub struct CouncilWorkerOutput {
    pub assignment_id: String,
    pub partner_id: String,
    pub text: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CouncilSynthesisResult {
    pub merged_text: String,
    pub confidence: f64,
    pub used_assignments: Vec<String>,
    pub conflicts: Vec<String>,
    pub needs_frontier_judge: bool,
}

pub fn synthesize_deterministic(
    plan: &CouncilPlan,
    outputs: &[CouncilWorkerOutput],
) -> CouncilSynthesisResult {
    if outputs.is_empty() {
        return CouncilSynthesisResult {
            merged_text: String::new(),
            confidence: 0.0,
            used_assignments: vec![],
            conflicts: vec!["no_outputs".to_string()],
            needs_frontier_judge: true,
        };
    }

    let mut ordered = Vec::new();
    for assignment in &plan.assignments {
        if let Some(output) = outputs
            .iter()
            .find(|output| output.assignment_id == assignment.assignment_id)
        {
            ordered.push(output.clone());
        }
    }
    if ordered.is_empty() {
        ordered = outputs.to_vec();
    }

    let normalized = ordered
        .iter()
        .map(|output| output.text.trim().to_string())
        .collect::<Vec<_>>();
    let unique_texts = normalized.iter().collect::<std::collections::BTreeSet<_>>();
    let has_conflict = unique_texts.len() > 1;

    if !has_conflict {
        let picked = ordered[0].clone();
        return CouncilSynthesisResult {
            merged_text: picked.text.trim().to_string(),
            confidence: picked.confidence,
            used_assignments: vec![picked.assignment_id],
            conflicts: vec![],
            needs_frontier_judge: false,
        };
    }

    match plan.synthesis_strategy {
        CouncilSynthesisStrategy::DeterministicMerge => {
            let picked = ordered
                .iter()
                .max_by(|left, right| {
                    left.confidence
                        .total_cmp(&right.confidence)
                        .then_with(|| left.assignment_id.cmp(&right.assignment_id))
                })
                .expect("ordered outputs cannot be empty")
                .clone();
            CouncilSynthesisResult {
                merged_text: picked.text.trim().to_string(),
                confidence: picked.confidence * 0.9,
                used_assignments: vec![picked.assignment_id],
                conflicts: vec!["text_conflict".to_string()],
                needs_frontier_judge: false,
            }
        }
        CouncilSynthesisStrategy::VerifierThenMerge => {
            let top = ordered
                .iter()
                .max_by(|left, right| left.confidence.total_cmp(&right.confidence))
                .expect("ordered outputs cannot be empty")
                .clone();
            let runner_up = ordered
                .iter()
                .filter(|output| output.assignment_id != top.assignment_id)
                .max_by(|left, right| left.confidence.total_cmp(&right.confidence))
                .cloned()
                .unwrap_or_else(|| top.clone());

            CouncilSynthesisResult {
                merged_text: format!(
                    "Primary: {}\nVerifier: {}",
                    top.text.trim(),
                    runner_up.text.trim()
                ),
                confidence: ((top.confidence + runner_up.confidence) / 2.0 * 1000.0).round()
                    / 1000.0,
                used_assignments: vec![top.assignment_id, runner_up.assignment_id],
                conflicts: vec!["text_conflict".to_string()],
                needs_frontier_judge: false,
            }
        }
        CouncilSynthesisStrategy::NeedFrontierIfConflict => CouncilSynthesisResult {
            merged_text: "Conflict detected; escalation required.".to_string(),
            confidence: 0.0,
            used_assignments: ordered
                .iter()
                .map(|output| output.assignment_id.clone())
                .collect(),
            conflicts: vec!["text_conflict".to_string()],
            needs_frontier_judge: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{
        BudgetMode, CouncilAssignment, CouncilBudget, CouncilPlan, CouncilPlanStatus,
        CouncilSynthesisStrategy,
    };

    use super::*;

    fn plan(strategy: CouncilSynthesisStrategy) -> CouncilPlan {
        CouncilPlan {
            plan_id: "p1".to_string(),
            task_id: "t1".to_string(),
            project_id: "proj".to_string(),
            mode: BudgetMode::Balanced,
            assignments: vec![
                CouncilAssignment {
                    assignment_id: "a1".to_string(),
                    role: crate::types::MatchmakerRole::AnswerSimple,
                    partner_id: "partner-a".to_string(),
                    prompt_packet: serde_json::json!({}),
                    expected_output_schema: None,
                    max_output_chars: 120,
                    reason: "r1".to_string(),
                    score_basis: "s1".to_string(),
                },
                CouncilAssignment {
                    assignment_id: "a2".to_string(),
                    role: crate::types::MatchmakerRole::ReviewDiff,
                    partner_id: "partner-b".to_string(),
                    prompt_packet: serde_json::json!({}),
                    expected_output_schema: None,
                    max_output_chars: 120,
                    reason: "r2".to_string(),
                    score_basis: "s2".to_string(),
                },
            ],
            synthesis_strategy: strategy,
            budget: CouncilBudget::default(),
            warnings: vec![],
            status: CouncilPlanStatus::Planned,
        }
    }

    #[test]
    fn test_identical_outputs_merge_cleanly() {
        let result = synthesize_deterministic(
            &plan(CouncilSynthesisStrategy::DeterministicMerge),
            &[
                CouncilWorkerOutput {
                    assignment_id: "a1".to_string(),
                    partner_id: "partner-a".to_string(),
                    text: "same".to_string(),
                    confidence: 0.8,
                },
                CouncilWorkerOutput {
                    assignment_id: "a2".to_string(),
                    partner_id: "partner-b".to_string(),
                    text: "same".to_string(),
                    confidence: 0.7,
                },
            ],
        );
        assert_eq!(result.merged_text, "same");
        assert!(!result.needs_frontier_judge);
    }

    #[test]
    fn test_conflict_in_need_frontier_strategy_escalates() {
        let result = synthesize_deterministic(
            &plan(CouncilSynthesisStrategy::NeedFrontierIfConflict),
            &[
                CouncilWorkerOutput {
                    assignment_id: "a1".to_string(),
                    partner_id: "partner-a".to_string(),
                    text: "one".to_string(),
                    confidence: 0.8,
                },
                CouncilWorkerOutput {
                    assignment_id: "a2".to_string(),
                    partner_id: "partner-b".to_string(),
                    text: "two".to_string(),
                    confidence: 0.7,
                },
            ],
        );
        assert!(result.needs_frontier_judge);
        assert_eq!(result.conflicts, vec!["text_conflict".to_string()]);
    }

    #[test]
    fn test_no_outputs_requires_frontier_review() {
        let result =
            synthesize_deterministic(&plan(CouncilSynthesisStrategy::DeterministicMerge), &[]);
        assert!(result.needs_frontier_judge);
        assert_eq!(result.confidence, 0.0);
        assert_eq!(result.conflicts, vec!["no_outputs".to_string()]);
        assert_eq!(result.merged_text, "");
    }
}
