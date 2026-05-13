use std::io::Read;

use anyhow::Result;
use cortex_core::{
    write_recovery_restore_validation::{
        RecoveryRestoreValidation, build_recovery_restore_validation,
    },
    write_recovery_snapshot::RecoverySnapshotState,
    write_repo_executor::{RepoExecutorPreflightDecision, RepoExecutorRecoveryPlan},
};

pub fn run_recovery_restore_validation(
    preflight_json: &str,
    recovery_plan_json: &str,
    snapshot_status_json: &str,
    json: bool,
) -> Result<()> {
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&read_json_input(
        preflight_json,
        "recovery restore validation preflight",
    )?)?;
    let recovery_plan: RepoExecutorRecoveryPlan = serde_json::from_str(&read_json_input(
        recovery_plan_json,
        "recovery restore validation recovery plan",
    )?)?;
    let snapshot_status: RecoverySnapshotState = serde_json::from_str(&read_json_input(
        snapshot_status_json,
        "recovery restore validation snapshot status",
    )?)?;

    let validation =
        build_recovery_restore_validation(&preflight, &recovery_plan, &snapshot_status);

    if json {
        println!("{}", serde_json::to_string_pretty(&validation)?);
    } else {
        print_recovery_restore_validation(&validation);
    }

    Ok(())
}

fn read_json_input(input_path: &str, label: &str) -> Result<String> {
    if input_path == "-" {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(input_path)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    }
}

fn print_recovery_restore_validation(validation: &RecoveryRestoreValidation) {
    println!("=== Recovery Restore Validation ===");
    println!(
        "recovery_restore_validation_status={:?}",
        validation.recovery_restore_validation_status
    );
    println!("preflight_status={:?}", validation.preflight_status);
    println!("recovery_status={:?}", validation.recovery_status);
    println!(
        "recovery_snapshot_status={:?}",
        validation.recovery_snapshot_status
    );
    println!(
        "snapshot_capture_available={}",
        validation.snapshot_capture_available
    );
    println!("restore_available={}", validation.restore_available);
    println!(
        "repo_root_snapshot_allowed={}",
        validation.repo_root_snapshot_allowed
    );
    println!("recovery_plan_ready={}", validation.recovery_plan_ready);
    println!("restore_allowed={}", validation.restore_allowed);
    println!("no_restore_performed={}", validation.no_restore_performed);
    println!("no_write_performed={}", validation.no_write_performed);
    println!(
        "required_blocker_count={}",
        validation.required_blockers.len()
    );
    println!("docs_reference_count={}", validation.docs_references.len());
    println!("next_human_action={}", validation.next_human_action);
}

#[cfg(test)]
mod tests {
    use cortex_core::{
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_recovery_restore_validation::RecoveryRestoreValidationStatus,
        write_recovery_snapshot::build_recovery_snapshot_state,
        write_repo_executor::{
            RepoExecutorOperation, build_repo_executor_preflight, build_repo_executor_recovery_plan,
        },
    };

    #[test]
    fn recovery_restore_validation_reports_blocked_design_state() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.recovery_restore_validation_cli".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "recovery restore validation cli".to_string(),
                proposed_text: Some("candidate\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let recovery_plan = build_repo_executor_recovery_plan(&preflight);
        let snapshot_status = build_recovery_snapshot_state();

        let validation =
            cortex_core::write_recovery_restore_validation::build_recovery_restore_validation(
                &preflight,
                &recovery_plan,
                &snapshot_status,
            );

        assert_eq!(
            validation.recovery_restore_validation_status,
            RecoveryRestoreValidationStatus::BlockedByDesign
        );
        assert!(!validation.restore_allowed);
        assert!(validation.no_restore_performed);
        assert!(validation.no_write_performed);
    }
}
