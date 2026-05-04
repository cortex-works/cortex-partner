use cortex_adapters::registry::AdapterRegistry;
use cortex_core::{execution::ProviderExecutionMode, valve::hash_input};
use cortex_storage::db::{CouncilStore, Database, JobStore};
use cortex_storage::scheduler::{SchedulerConfig, SchedulerReport, WorkerScheduler};

pub(crate) fn execute_council_plan(
    db: &Database,
    plan_id: &str,
    execute: bool,
    queue_event_message: &str,
    allowed_read_tools: &[String],
    max_tool_calls: usize,
) -> anyhow::Result<usize> {
    if !execute {
        anyhow::bail!("execution requires --execute flag; use `council dry-run` to preview first");
    }
    queue_council_plan_jobs(
        db,
        plan_id,
        queue_event_message,
        allowed_read_tools,
        max_tool_calls,
    )
}

pub(crate) fn queue_council_plan_jobs(
    db: &Database,
    plan_id: &str,
    queue_event_message: &str,
    allowed_read_tools: &[String],
    max_tool_calls: usize,
) -> anyhow::Result<usize> {
    let council = CouncilStore::new(db.conn());
    let plan = council
        .get_plan(plan_id)?
        .ok_or_else(|| anyhow::anyhow!("plan not found: {plan_id}"))?;
    if plan.status != "planned" {
        anyhow::bail!(
            "plan status is '{}'; only 'planned' plans can be executed",
            plan.status
        );
    }

    let assignments = council.list_assignments(plan_id)?;
    if assignments.is_empty() {
        anyhow::bail!("plan has no assignments; cannot execute");
    }

    let jobs = JobStore::new(db.conn());
    let mut queued = 0usize;
    for asgn in &assignments {
        let prompt_packet = serde_json::json!({
            "council_plan_id": plan_id,
            "assignment_id": asgn.assignment_id,
            "role": asgn.role,
            "task_excerpt": asgn.prompt_preview,
            "expected_output_schema": {},
            "max_output_chars": 800,
            "forbidden_actions": ["shell","write_files","delete_files"],
            "allowed_tools": allowed_read_tools,
            "tool_policy": {
                "allow_read_tools": !allowed_read_tools.is_empty(),
                "allowed_tools": allowed_read_tools,
                "max_tool_calls": max_tool_calls,
            },
            "return_mode": "compact_json"
        });
        crate::council::policy::validate_council_assignment_job_packet(&prompt_packet)?;

        let prompt_json = prompt_packet.to_string();
        let input_hash = hash_input(&prompt_json);
        let job_id = cortex_core::types::JobId::new().to_string();
        jobs.insert_job(
            &job_id,
            plan.project_id.as_str(),
            "worker.council_assignment",
            &input_hash,
            "queued",
            "normal",
            None,
            None,
            Some("auto"),
            Some(&prompt_json),
        )?;
        jobs.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            &job_id,
            "queued",
            queue_event_message,
            None,
        )?;
        council.set_assignment_job(&asgn.assignment_id, &job_id)?;
        council.update_assignment_status(&asgn.assignment_id, "queued")?;
        queued += 1;
    }

    council.update_plan_status(plan_id, "running")?;
    Ok(queued)
}

pub(crate) fn drain_workers_with_mode(provider_mode: &str) -> anyhow::Result<SchedulerReport> {
    let db = crate::open_db()?;
    let registry = crate::runtime_registry(&db)?;
    let policy = crate::provider_execution_policy(provider_mode)?;
    let _adapters = AdapterRegistry::from_provider_registry(&registry, &policy)?;
    let scheduler = WorkerScheduler::new(SchedulerConfig::default(), db, registry, policy.clone())?;

    let mut total = SchedulerReport::default();
    for _ in 0..40 {
        let seeded = scheduler.enqueue_pending(100)?;
        let report = scheduler.run_until_idle(100);
        let idle = report.recovered == 0
            && report.completed == 0
            && report.skipped == 0
            && report.failed == 0
            && seeded == 0;
        crate::accumulate_worker_report(&mut total, report);
        if idle {
            break;
        }
    }

    if matches!(policy.mode, ProviderExecutionMode::RealOnly) && total.failed > 0 {
        anyhow::bail!("worker drain failed for {} job(s)", total.failed);
    }

    Ok(total)
}
