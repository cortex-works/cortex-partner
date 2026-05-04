use cortex_core::{
    council::{CouncilPlanningContext, budget_for_mode, build_council_dry_run_plan},
    synthesis::{CouncilWorkerOutput, synthesize_deterministic},
    types::{BudgetMode, MatchmakerRole, PrivacyMode, TaskComplexity},
    valve::hash_input,
};
use cortex_storage::db::{CouncilStore, Database};

#[derive(Debug, Clone)]
pub(crate) struct CouncilDryRunReport {
    pub(crate) plan_id: String,
    pub(crate) status: String,
    pub(crate) detected_role: MatchmakerRole,
    pub(crate) complexity: TaskComplexity,
    pub(crate) strategy: String,
    pub(crate) assignments: usize,
    pub(crate) selected_partners: Vec<String>,
    pub(crate) budget_summary: String,
    pub(crate) warnings: Vec<String>,
    pub(crate) synthesis_confidence: f64,
    pub(crate) needs_frontier_judge: bool,
    pub(crate) synthesis_conflicts: Vec<String>,
    pub(crate) synthesis_preview: String,
    pub(crate) persisted: bool,
}

impl CouncilDryRunReport {
    pub(crate) fn render_lines(&self) -> Vec<String> {
        vec![
            format!("plan_id: {}", self.plan_id),
            "dry_run: true".to_string(),
            "partner_jobs_executed: 0".to_string(),
            "no_partner_jobs_executed: true".to_string(),
            format!("council_plan_persisted: {}", self.persisted),
            format!("status: {}", self.status),
            format!("detected_role: {:?}", self.detected_role),
            format!("complexity: {:?}", self.complexity),
            format!("strategy: {}", self.strategy),
            format!("assignments: {}", self.assignments),
            format!(
                "selected_partners: {}",
                if self.selected_partners.is_empty() {
                    "-".to_string()
                } else {
                    self.selected_partners.join(",")
                }
            ),
            format!("budget: {}", self.budget_summary),
            format!("warnings: {}", crate::list_or_dash(&self.warnings)),
            format!("synthesis_confidence: {:.3}", self.synthesis_confidence),
            format!("needs_frontier_judge: {}", self.needs_frontier_judge),
            format!(
                "synthesis_conflicts: {}",
                crate::list_or_dash(&self.synthesis_conflicts)
            ),
            format!("synthesis_preview: {}", self.synthesis_preview),
        ]
    }
}

pub(crate) fn build_council_dry_run_report(
    db: &Database,
    task_text: &str,
    role_hint: Option<&str>,
    max_partners: usize,
    budget_mode: BudgetMode,
    privacy_mode: PrivacyMode,
) -> anyhow::Result<(CouncilDryRunReport, cortex_core::types::CouncilPlan)> {
    let (profiles, scorecards) = crate::load_matchmaker_inputs(db)?;
    if profiles.is_empty() {
        anyhow::bail!("no partners available; run cortex partner sync and cortex arena run first");
    }

    let classification = crate::classify_task(task_text, role_hint);
    let budget = budget_for_mode(budget_mode, max_partners.max(1));
    let plan = build_council_dry_run_plan(CouncilPlanningContext {
        task_id: "cli-council-task",
        project_id: "cli",
        prompt_preview: task_text,
        role_hint,
        budget: budget.clone(),
        privacy_mode,
        profiles: &profiles,
        scorecards: &scorecards,
    });

    let simulated_outputs = plan
        .assignments
        .iter()
        .enumerate()
        .map(|(idx, assignment)| CouncilWorkerOutput {
            assignment_id: assignment.assignment_id.clone(),
            partner_id: assignment.partner_id.clone(),
            text: format!("dry-run output {} for role {:?}", idx + 1, assignment.role),
            confidence: (0.75 - idx as f64 * 0.05).max(0.4),
        })
        .collect::<Vec<_>>();
    let synthesis = synthesize_deterministic(&plan, &simulated_outputs);
    let selected_partners = plan
        .assignments
        .iter()
        .map(|assignment| assignment.partner_id.clone())
        .collect::<Vec<_>>();

    let report = CouncilDryRunReport {
        plan_id: plan.plan_id.clone(),
        status: format!("{:?}", plan.status),
        detected_role: classification.role,
        complexity: classification.complexity,
        strategy: format!("{:?}", plan.synthesis_strategy),
        assignments: plan.assignments.len(),
        selected_partners,
        budget_summary: format!(
            "mode={:?} max_partners={} max_parallel_jobs={} max_total_worker_tokens={} max_synthesis_chars={}",
            budget.mode,
            budget.max_partners,
            budget.max_parallel_jobs,
            budget.max_total_worker_tokens,
            budget.max_synthesis_chars,
        ),
        warnings: plan.warnings.clone(),
        synthesis_confidence: synthesis.confidence,
        needs_frontier_judge: synthesis.needs_frontier_judge,
        synthesis_conflicts: synthesis.conflicts,
        synthesis_preview: synthesis.merged_text,
        persisted: false,
    };
    Ok((report, plan))
}

pub(crate) fn persist_council_plan(
    db: &Database,
    report: &CouncilDryRunReport,
    plan: &cortex_core::types::CouncilPlan,
    task_text: &str,
) -> anyhow::Result<()> {
    let council = CouncilStore::new(db.conn());
    let task_hash = hash_input(task_text);
    let task_preview: String = task_text.chars().take(200).collect();
    council.insert_plan(
        &report.plan_id,
        "cli",
        &task_hash,
        &task_preview,
        &format!("{:?}", report.detected_role),
        &format!("{:?}", report.complexity),
        &report.budget_summary,
        "standard",
        &report.strategy,
        "planned",
        true,
        "dry_run",
        plan.assignments.len() as i64,
        &serde_json::to_string(&report.warnings).unwrap_or_else(|_| "[]".to_string()),
        "{}",
    )?;

    for assignment in &plan.assignments {
        let prompt_text = format!(
            "role={:?} partner={} task_excerpt={}",
            assignment.role, assignment.partner_id, task_preview
        );
        let prompt_hash = hash_input(&prompt_text);
        let prompt_preview: String = prompt_text.chars().take(200).collect();
        council.insert_assignment(
            &assignment.assignment_id,
            &report.plan_id,
            &format!("{:?}", assignment.role),
            &assignment.partner_id,
            None,
            None,
            &prompt_hash,
            &prompt_preview,
            "{}",
            assignment.max_output_chars as i64,
            "planned",
            if assignment.reason.is_empty() {
                None
            } else {
                Some(assignment.reason.as_str())
            },
            "{}",
            "{}",
        )?;
    }
    Ok(())
}
