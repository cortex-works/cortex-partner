use cortex_core::valve::hash_input;
use cortex_storage::db::{CouncilStore, Database, JobStore, ResultStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CouncilCollectSummary {
    pub(crate) collected: usize,
    pub(crate) pending: usize,
    pub(crate) failed: usize,
}

impl CouncilCollectSummary {
    pub(crate) fn plan_status(self) -> &'static str {
        if self.pending > 0 {
            "running"
        } else if self.collected > 0 {
            "ready_to_synthesize"
        } else if self.failed > 0 {
            "failed"
        } else {
            "running"
        }
    }
}

pub(crate) fn stable_council_output_id(plan_id: &str, assignment_id: &str, job_id: &str) -> String {
    let identity = format!("{plan_id}:{assignment_id}:{job_id}");
    format!("out-{}", hash_input(&identity))
}

pub(crate) fn collect_council_outputs(
    db: &Database,
    plan_id: &str,
) -> anyhow::Result<CouncilCollectSummary> {
    let council = CouncilStore::new(db.conn());
    let _plan = council
        .get_plan(plan_id)?
        .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
    let assignments = council.list_assignments(plan_id)?;
    let results = ResultStore::new(db.conn());

    let mut summary = CouncilCollectSummary {
        collected: 0,
        pending: 0,
        failed: 0,
    };

    for asgn in &assignments {
        let Some(ref job_id) = asgn.job_id else {
            summary.pending += 1;
            continue;
        };

        if let Some(result) = results.get_result_by_job_id(job_id)? {
            let output_text = result.compact_output.clone();
            let output_hash = hash_input(&output_text);
            let output_id = stable_council_output_id(plan_id, &asgn.assignment_id, job_id);
            let synthesis_excerpt: String = output_text.chars().take(2000).collect();
            let metadata_json = serde_json::json!({
                "synthesis_excerpt": synthesis_excerpt,
                "redaction_status": "excerpt_only",
                "token_estimate": result.token_estimate,
                "source_job_id": job_id,
            })
            .to_string();

            council.insert_output(
                &output_id,
                &asgn.assignment_id,
                plan_id,
                &asgn.partner_id,
                Some(job_id),
                "done",
                Some(&output_hash),
                Some(&output_text),
                None,
                "[]",
                &metadata_json,
            )?;
            council.update_assignment_status(&asgn.assignment_id, "done")?;
            summary.collected += 1;
        } else {
            let jobs = JobStore::new(db.conn());
            if let Some(job) = jobs.get_job(job_id)? {
                if job.state == "failed" {
                    council.update_assignment_status(&asgn.assignment_id, "failed")?;
                    summary.failed += 1;
                } else {
                    summary.pending += 1;
                }
            } else {
                summary.pending += 1;
            }
        }
    }

    council.update_plan_status(plan_id, summary.plan_status())?;
    Ok(summary)
}
