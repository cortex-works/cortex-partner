use cortex_adapters::registry::AdapterRegistry;
use cortex_core::tool_call_contract::PartnerToolCallRequest;
use cortex_core::{execution::ProviderExecutionMode, valve::hash_input};
use cortex_storage::db::{CouncilStore, Database, JobStore};
use cortex_storage::scheduler::{SchedulerConfig, SchedulerReport, WorkerScheduler};
use cortex_storage::tool_invocation_controller::{ToolInvocationController, ToolInvocationPolicy};

#[allow(clippy::too_many_arguments)]
pub(crate) fn execute_council_plan(
    db: &Database,
    plan_id: &str,
    execute: bool,
    queue_event_message: &str,
    allowed_read_tools: &[String],
    max_tool_calls: usize,
    simulate_tools: bool,
    project_root: Option<&str>,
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
        simulate_tools,
        project_root,
    )
}

pub(crate) fn queue_council_plan_jobs(
    db: &Database,
    plan_id: &str,
    queue_event_message: &str,
    allowed_read_tools: &[String],
    max_tool_calls: usize,
    simulate_tools: bool,
    project_root: Option<&str>,
) -> anyhow::Result<usize> {
    if simulate_tools && allowed_read_tools.is_empty() {
        anyhow::bail!("--simulate-tools requires --allow-read-tools");
    }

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
    let controller = ToolInvocationController::new(db);
    let effective_project_root = project_root
        .map(std::string::ToString::to_string)
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| ".".into())
                .display()
                .to_string()
        });
    let mut queued = 0usize;
    for asgn in &assignments {
        let mut tool_use_plan: Vec<serde_json::Value> = Vec::new();
        let mut tool_use_results: Vec<serde_json::Value> = Vec::new();

        if simulate_tools {
            let mut planned_tools = vec!["project.list_files".to_string()];
            if allowed_read_tools
                .iter()
                .any(|tool| tool == "git.diff_summary")
            {
                planned_tools.push("git.diff_summary".to_string());
            }
            planned_tools.truncate(max_tool_calls);

            let policy = ToolInvocationPolicy {
                allowed_tools: allowed_read_tools.to_vec(),
                max_tool_calls,
                max_output_chars: 500,
                require_project_root: true,
                deny_shell: true,
                deny_write: true,
                audit_required: true,
                allow_git_tools: allowed_read_tools
                    .iter()
                    .any(|tool| tool == "git.diff_summary"),
            };

            for tool_id in planned_tools {
                let args_json = if tool_id == "git.diff_summary" {
                    serde_json::json!({"cwd": "."})
                } else {
                    serde_json::json!({"path": "."})
                };
                let request = PartnerToolCallRequest {
                    call_id: uuid::Uuid::new_v4().to_string(),
                    plan_id: Some(plan_id.to_string()),
                    assignment_id: Some(asgn.assignment_id.clone()),
                    arena_case_id: None,
                    partner_id: asgn.partner_id.clone(),
                    tool_id: tool_id.clone(),
                    project_id: plan.project_id.clone(),
                    project_root: effective_project_root.clone(),
                    args_json,
                    reason: "deterministic_council_simulation".to_string(),
                    max_output_chars: 500,
                };
                let result = controller.invoke(&request, &policy)?;
                tool_use_plan.push(serde_json::json!({"tool_id": tool_id}));
                tool_use_results.push(serde_json::json!({
                    "tool_id": request.tool_id,
                    "status": result.status,
                    "audit_id": result.audit_id,
                    "output_preview": result.output_preview,
                }));
            }

            let assignment_metadata = serde_json::json!({
                "tool_use_plan": tool_use_plan,
                "tool_use_results": tool_use_results,
            });
            council
                .set_assignment_metadata(&asgn.assignment_id, &assignment_metadata.to_string())?;
        }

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
            "tool_use_plan": tool_use_plan,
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

#[cfg(test)]
mod tests {
    use super::queue_council_plan_jobs;
    use cortex_storage::db::{CouncilStore, Database, ToolInvocationStore};

    fn seed_plan_and_assignment(db: &Database, plan_id: &str, assignment_id: &str) {
        let council = CouncilStore::new(db.conn());
        council
            .insert_plan(
                plan_id,
                "proj-sim",
                "hash",
                "preview",
                "review_diff",
                "routine",
                "balanced",
                "standard",
                "deterministic_merge",
                "planned",
                true,
                "dry_run",
                1,
                "[]",
                "{}",
            )
            .unwrap();
        council
            .insert_assignment(
                assignment_id,
                plan_id,
                "review_diff",
                "mock:mock-model",
                Some("mock"),
                Some("mock-model"),
                "prompt-hash",
                "prompt-preview",
                "{}",
                800,
                "planned",
                Some("test"),
                "{}",
                "{}",
            )
            .unwrap();
    }

    #[test]
    fn simulate_tools_without_allowed_read_tools_fails() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_plan_and_assignment(&db, "plan-sim-1", "asgn-sim-1");

        let err = queue_council_plan_jobs(&db, "plan-sim-1", "queued", &[], 1, true, Some("."))
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("--simulate-tools requires --allow-read-tools")
        );
    }

    #[test]
    fn simulate_tools_runs_and_audits_list_files() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_plan_and_assignment(&db, "plan-sim-2", "asgn-sim-2");

        let root = std::env::temp_dir().join(format!("cortex-sim-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("README.md"), "simulated").unwrap();

        let queued = queue_council_plan_jobs(
            &db,
            "plan-sim-2",
            "queued",
            &["project.list_files".to_string()],
            1,
            true,
            Some(&root.to_string_lossy()),
        )
        .unwrap();
        assert_eq!(queued, 1);

        let rows = ToolInvocationStore::new(db.conn()).list_recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tool_id, "project.list_files");

        let assignment = CouncilStore::new(db.conn())
            .list_assignments("plan-sim-2")
            .unwrap()
            .remove(0);
        assert!(assignment.metadata_json.contains("tool_use_plan"));
        assert!(assignment.metadata_json.contains("tool_use_results"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn max_tool_calls_is_enforced_in_simulation() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_plan_and_assignment(&db, "plan-sim-3", "asgn-sim-3");

        let root = std::env::temp_dir().join(format!("cortex-sim-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("README.md"), "simulated").unwrap();

        let _ = queue_council_plan_jobs(
            &db,
            "plan-sim-3",
            "queued",
            &[
                "project.list_files".to_string(),
                "git.diff_summary".to_string(),
            ],
            1,
            true,
            Some(&root.to_string_lossy()),
        )
        .unwrap();

        let rows = ToolInvocationStore::new(db.conn()).list_recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tool_id, "project.list_files");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn audit_row_links_to_plan_and_assignment_in_metadata() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        seed_plan_and_assignment(&db, "plan-sim-4", "asgn-sim-4");

        let root = std::env::temp_dir().join(format!("cortex-sim-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("README.md"), "simulated").unwrap();

        let _ = queue_council_plan_jobs(
            &db,
            "plan-sim-4",
            "queued",
            &["project.list_files".to_string()],
            1,
            true,
            Some(&root.to_string_lossy()),
        )
        .unwrap();

        let row = ToolInvocationStore::new(db.conn())
            .list_recent(10)
            .unwrap()
            .remove(0);
        assert!(row.metadata_json.contains("plan-sim-4"));
        assert!(row.metadata_json.contains("asgn-sim-4"));

        let _ = std::fs::remove_dir_all(&root);
    }
}
