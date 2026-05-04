use cortex_storage::db::{CouncilStore, Database};

pub(crate) fn render_council_report(db: &Database, plan_id: &str) -> anyhow::Result<String> {
    let council = CouncilStore::new(db.conn());
    let plan = council
        .get_plan(plan_id)?
        .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
    let assignments = council.list_assignments(plan_id)?;
    let outputs = council.list_outputs(plan_id)?;
    let synthesis = council.latest_synthesis(plan_id)?;

    let mut lines = vec![
        "--- council report ---".to_string(),
        format!("plan_id: {}", plan.plan_id),
        format!("status: {}", plan.status),
        format!(
            "role: {}  complexity: {}  strategy: {}",
            plan.role, plan.complexity, plan.synthesis_strategy
        ),
        format!("task_preview: {}", plan.task_preview),
        format!("--- assignments ({}) ---", assignments.len()),
    ];

    for asgn in &assignments {
        lines.push(format!(
            "  {} | {} | {} | job={}",
            asgn.assignment_id,
            asgn.partner_id,
            asgn.status,
            asgn.job_id.as_deref().unwrap_or("none")
        ));
    }

    lines.push(format!("--- outputs ({}) ---", outputs.len()));
    for out in &outputs {
        lines.push(format!(
            "  {} | {} | confidence={:.3}",
            out.assignment_id,
            out.status,
            out.confidence.unwrap_or(0.0)
        ));
        if let Some(preview) = &out.output_preview {
            lines.push(format!("    preview: {}", preview));
        }
    }

    if let Some(syn) = synthesis {
        lines.push("--- synthesis ---".to_string());
        lines.push(format!("  synthesis_id: {}", syn.synthesis_id));
        lines.push(format!("  status: {}", syn.status));
        lines.push(format!(
            "  confidence: {:.3}",
            syn.confidence.unwrap_or(0.0)
        ));
        lines.push(format!("  needs_frontier: {}", syn.needs_frontier));
        if let Some(result) = &syn.compact_result {
            lines.push(format!("  compact_result: {}", result));
        }
    } else {
        lines.push("--- synthesis: none ---".to_string());
    }

    Ok(lines.join("\n"))
}
