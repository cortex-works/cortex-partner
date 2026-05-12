use anyhow::Result;
use cortex_core::{
    write_plan::{
        DEFAULT_DIFF_PREVIEW_MAX_LINES, WritePlanOperationKind, WritePlanRequest,
        build_dry_run_write_plan,
    },
    write_repo_executor::{
        RepoExecutorOperation, RepoExecutorPreflightDecision, RepoExecutorStatus,
        build_repo_executor_preflight, build_repo_executor_status,
        detect_repo_executor_dirty_tree_status,
    },
};

pub fn run_repo_executor_status(json: bool) -> Result<()> {
    let status = build_repo_executor_status();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_repo_executor_status(&status);
    }

    Ok(())
}

pub fn run_repo_executor_preflight(
    target: &str,
    operation: RepoExecutorOperation,
    proposed_text: &str,
    json: bool,
) -> Result<()> {
    let repo_root = std::env::current_dir()?;
    let plan = build_dry_run_write_plan(
        &repo_root,
        WritePlanRequest {
            requested_by: "cli.tools.repo_executor_preflight".to_string(),
            operation_kind: write_plan_operation_kind(operation),
            target_path_display: target.to_string(),
            summary: format!("repo executor preflight for {target}"),
            proposed_text: Some(proposed_text.to_string()),
            max_preview_lines: DEFAULT_DIFF_PREVIEW_MAX_LINES,
            dirty_tree_policy_status: detect_repo_executor_dirty_tree_status(&repo_root),
        },
    );
    let decision = build_repo_executor_preflight(&repo_root, &plan, operation);

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_repo_executor_preflight(&decision);
    }

    Ok(())
}

fn print_repo_executor_status(status: &RepoExecutorStatus) {
    println!("=== Repo Executor Status ===");
    println!("design_status={:?}", status.design.design_status);
    println!("mode={:?}", status.design.mode);
    println!("status={:?}", status.design.status);
    println!(
        "repo_root_execution_enabled={}",
        status.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        status.repo_root_mutation_allowed
    );
    println!(
        "requires_clean_tree={}",
        status.preconditions.requires_clean_tree
    );
    println!(
        "requires_preflight={}",
        status.preconditions.requires_preflight
    );
    println!(
        "requires_confirmation={}",
        status.preconditions.requires_confirmation
    );
    println!(
        "requires_approval_token={}",
        status.preconditions.requires_approval_token
    );
    println!(
        "requires_recovery_packet={}",
        status.preconditions.requires_recovery_packet
    );
    println!(
        "requires_audit_ledger={}",
        status.preconditions.requires_audit_ledger
    );
    println!(
        "requires_explicit_product_gate={}",
        status.preconditions.requires_explicit_product_gate
    );
    println!(
        "mcp_executable_tool_allowed={}",
        status.policy.mcp_executable_tool_allowed
    );
    println!("blocker_count={}", status.blockers.len());
    for blocker in &status.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn print_repo_executor_preflight(decision: &RepoExecutorPreflightDecision) {
    println!("=== Repo Executor Preflight ===");
    println!("status={:?}", decision.status);
    println!("preflight_status={:?}", decision.preflight_status);
    println!("operation={:?}", decision.operation);
    println!("repo_root={}", decision.repo_root);
    println!("repo_root_detected={}", decision.repo_root_detected);
    println!("target_path={}", decision.target_path);
    println!(
        "normalized_target_path={}",
        decision.normalized_target_path.as_deref().unwrap_or("none")
    );
    println!("path_policy_status={:?}", decision.path_policy_status);
    println!("target_exists={}", decision.target_exists);
    println!("git_worktree_status={:?}", decision.git_worktree_status);
    println!("repo_clean={}", decision.repo_clean);
    println!("target_tracked_status={:?}", decision.target_tracked_status);
    println!("target_under_repo_root={}", decision.target_under_repo_root);
    println!(
        "target_excluded_or_secret={}",
        decision.target_excluded_or_secret
    );
    println!(
        "symlink_escape_detected={}",
        decision.symlink_escape_detected
    );
    println!("approval_required={}", decision.approval_required);
    println!("approval_present={}", decision.approval_present);
    println!("recovery_required={}", decision.recovery_required);
    println!("recovery_packet_ready={}", decision.recovery_packet_ready);
    println!("audit_required={}", decision.audit_required);
    println!("audit_ledger_ready={}", decision.audit_ledger_ready);
    println!(
        "explicit_product_gate_required={}",
        decision.explicit_product_gate_required
    );
    println!(
        "production_executor_implemented={}",
        decision.production_executor_implemented
    );
    println!(
        "repo_root_execution_enabled={}",
        decision.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        decision.repo_root_mutation_allowed
    );
    println!("no_mutation_performed={}", decision.no_mutation_performed);
    println!("preflight_summary={}", decision.preflight_summary);
    println!("blocker_count={}", decision.blockers.len());
    for blocker in &decision.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn write_plan_operation_kind(operation: RepoExecutorOperation) -> WritePlanOperationKind {
    match operation {
        RepoExecutorOperation::ReplaceFile => WritePlanOperationKind::Replace,
        RepoExecutorOperation::CreateFile => WritePlanOperationKind::Create,
    }
}

#[cfg(test)]
mod tests {
    use cortex_core::write_plan::{
        WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
        build_dry_run_write_plan,
    };
    use cortex_core::write_repo_executor::{
        RepoExecutorBlockerCode, RepoExecutorDesignStatus, RepoExecutorGateStatus,
        RepoExecutorMode, RepoExecutorOperation, RepoExecutorPreflightStatus,
        RepoExecutorTrackedStatus, build_repo_executor_preflight, build_repo_executor_status,
    };
    use tempfile::tempdir;

    #[test]
    fn repo_executor_design_reports_disabled_by_default() {
        let status = build_repo_executor_status();

        assert_eq!(status.design.design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(status.design.mode, RepoExecutorMode::RepoRootDesignGate);
        assert_eq!(status.design.status, RepoExecutorGateStatus::DisabledByDefault);
        assert!(!status.repo_root_execution_enabled);
        assert!(!status.repo_root_mutation_allowed);
        assert!(status.preconditions.requires_clean_tree);
        assert!(status.preconditions.requires_preflight);
        assert!(status.preconditions.requires_confirmation);
        assert!(status.preconditions.requires_approval_token);
        assert!(status.preconditions.requires_recovery_packet);
        assert!(status.preconditions.requires_audit_ledger);
        assert!(status.preconditions.requires_explicit_product_gate);
        assert!(!status.policy.execution_enabled);
        assert!(!status.policy.repo_root_mutation_allowed);
        assert!(!status.policy.mcp_executable_tool_allowed);
        assert!(status
            .blockers
            .iter()
            .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled));
    }

    #[test]
    fn repo_executor_preflight_reports_blocked_design_for_clean_repo() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        std::process::Command::new("git")
            .current_dir(repo_root.path())
            .args(["init", "-q"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .current_dir(repo_root.path())
            .args(["add", "README.md"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .current_dir(repo_root.path())
            .args([
                "-c",
                "user.name=cortex",
                "-c",
                "user.email=cortex@example.com",
                "commit",
                "-qm",
                "init",
            ])
            .status()
            .unwrap();

        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.repo_executor_preflight".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "repo executor preflight test".to_string(),
                proposed_text: Some("next\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let decision = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );

        assert_eq!(decision.preflight_status, RepoExecutorPreflightStatus::BlockedByDesign);
        assert_eq!(decision.target_tracked_status, RepoExecutorTrackedStatus::Tracked);
        assert!(!decision.repo_root_execution_enabled);
        assert!(!decision.repo_root_mutation_allowed);
        assert!(decision.no_mutation_performed);
        assert!(decision
            .blockers
            .iter()
            .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled));
    }
}