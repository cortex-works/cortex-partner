use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use cortex_core::write_executor::{WriteExecutionDecision, WriteExecutionResult};
use cortex_core::write_plan::WritePlan;
use cortex_core::write_recovery::{
    WriteRecoveryPacket, build_write_recovery_packet, build_write_recovery_packet_from_plan,
};

pub fn run_write_recovery_packet(
    execution_json: Option<&str>,
    plan_json: Option<&str>,
    decision_json: Option<&str>,
    fixture_root: Option<&str>,
    json: bool,
) -> Result<()> {
    let packet = if let Some(execution_json) = execution_json {
        let execution_json = read_json_input(execution_json, "write recovery packet")?;
        let execution: WriteExecutionResult = serde_json::from_str(&execution_json)
            .context("write recovery packet expects valid write execution JSON")?;
        build_write_recovery_packet(&execution).map_err(anyhow::Error::msg)?
    } else {
        let plan_json = read_json_input(
            plan_json.expect("plan_json required when execution_json is missing"),
            "write recovery packet",
        )?;
        let plan: WritePlan = serde_json::from_str(&plan_json)
            .context("write recovery packet expects valid write plan JSON")?;
        let decision_json = read_json_input(
            decision_json.expect("decision_json required when execution_json is missing"),
            "write recovery packet decision",
        )?;
        let decision: WriteExecutionDecision = serde_json::from_str(&decision_json)
            .context("write recovery packet expects valid write executor decision JSON")?;
        let fixture_root =
            fixture_root.expect("fixture_root required when execution_json is missing");
        build_write_recovery_packet_from_plan(&plan, &decision, Path::new(fixture_root))
            .map_err(anyhow::Error::msg)?
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&packet)?);
    } else {
        print_write_recovery_packet(&packet);
    }
    Ok(())
}

fn read_json_input(input_path: &str, label: &str) -> Result<String> {
    if input_path == "-" {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .with_context(|| format!("failed to read {} JSON from stdin", label))?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(input_path)
            .with_context(|| format!("failed to read JSON from {}", input_path))?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    }
}

fn print_write_recovery_packet(packet: &WriteRecoveryPacket) {
    println!("=== Write Recovery Packet ===");
    println!("plan_id={}", packet.plan_id);
    println!("execution_id={}", packet.execution_id);
    println!("status={:?}", packet.status);
    println!("fixture_root={}", packet.fixture_root);
    println!("rollback_id={}", packet.rollback_handle.rollback_id);
    println!("repo_root_hash={}", packet.repo_root_hash);
    println!(
        "production_recovery_supported={}",
        packet.production_recovery_supported
    );
    println!("repo_mutation_detected={}", packet.repo_mutation_detected);
    println!("file_count={}", packet.files.len());
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use cortex_core::write_executor::{
        WriteExecutorMode, build_write_execution_decision, execute_write_plan_in_fixture,
    };
    use cortex_core::write_plan::{
        WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
        build_dry_run_write_plan,
    };
    use cortex_core::write_recovery::{
        build_write_recovery_packet, build_write_recovery_packet_from_plan,
    };

    fn sample_execution() -> cortex_core::write_executor::WriteExecutionResult {
        let root = tempdir().unwrap();
        std::fs::write(root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            root.path(),
            WritePlanRequest {
                requested_by: "test.write_recovery".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "write recovery test".to_string(),
                proposed_text: Some("fixture recovery output\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        assert!(decision.blockers.is_empty());
        execute_write_plan_in_fixture(&plan, fixture_root.path())
    }

    #[test]
    fn write_recovery_packet_builds_from_fixture_apply_result() {
        let execution = sample_execution();
        let packet = build_write_recovery_packet(&execution).unwrap();

        assert_eq!(packet.plan_id, execution.plan_id);
        assert_eq!(packet.execution_id, execution.execution_id);
        assert!(!packet.production_recovery_supported);
        assert!(!packet.repo_mutation_detected);
        assert!(!packet.recovery_instructions.is_empty());
        assert_eq!(packet.files.len(), 1);
    }

    #[test]
    fn write_recovery_packet_rejects_blocked_execution() {
        let mut execution = sample_execution();
        execution.state = cortex_core::write_executor::WriteExecutorState::Blocked;

        let error = build_write_recovery_packet(&execution).unwrap_err();
        assert!(error.contains("blocked execution"));
    }

    #[test]
    fn write_recovery_packet_rejects_missing_rollback_handle() {
        let mut execution = sample_execution();
        execution.rollback_handle = None;

        let error = build_write_recovery_packet(&execution).unwrap_err();
        assert!(error.contains("rollback handle"));
    }

    #[test]
    fn write_recovery_packet_builds_from_plan_and_decision() {
        let root = tempdir().unwrap();
        std::fs::write(root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = build_dry_run_write_plan(
            root.path(),
            WritePlanRequest {
                requested_by: "test.write_recovery.planned".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "write recovery planned test".to_string(),
                proposed_text: Some("planned recovery output\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);

        let packet =
            build_write_recovery_packet_from_plan(&plan, &decision, fixture_root.path()).unwrap();

        assert_eq!(packet.plan_id, plan.plan_id);
        assert_eq!(packet.execution_id, decision.execution_id);
        assert_eq!(packet.files.len(), 1);
        assert!(packet.rollback_handle.snapshot_path.is_some());
        assert!(!packet.production_recovery_supported);
        assert!(!packet.repo_mutation_detected);
    }
}
