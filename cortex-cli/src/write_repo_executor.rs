use std::io::Read;

use anyhow::Result;
use cortex_core::{
    write_approval::{WriteApprovalIssueDecision, WriteApprovalScope},
    write_plan::{
        DEFAULT_DIFF_PREVIEW_MAX_LINES, WritePlanOperationKind, WritePlanRequest,
        build_dry_run_write_plan,
    },
    write_repo_executor::{
        RepoExecutorApprovalArtifact, RepoExecutorApprovalDecision, RepoExecutorApprovalScope,
        RepoExecutorAttemptDecision, RepoExecutorOperation, RepoExecutorPreflightDecision,
        RepoExecutorRecoveryPlan, RepoExecutorStatus, build_repo_executor_approval_decision,
        build_repo_executor_attempt_decision, build_repo_executor_preflight,
        build_repo_executor_recovery_plan, build_repo_executor_status,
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

pub fn run_repo_executor_approval_check(
    preflight_json: &str,
    approval_json: Option<&str>,
    json: bool,
) -> Result<()> {
    let preflight_json = read_json_input(preflight_json, "repo executor approval check")?;
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&preflight_json)?;
    let approval = approval_json
        .map(|path| {
            parse_repo_executor_approval_artifact(&read_json_input(
                path,
                "repo executor approval artifact",
            )?)
        })
        .transpose()?;
    let decision = build_repo_executor_approval_decision(&preflight, approval.as_ref());

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_repo_executor_approval(&decision);
    }

    Ok(())
}

pub fn run_repo_executor_recovery_plan(preflight_json: &str, json: bool) -> Result<()> {
    let preflight_json = read_json_input(preflight_json, "repo executor recovery plan")?;
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&preflight_json)?;
    let plan = build_repo_executor_recovery_plan(&preflight);

    if json {
        println!("{}", serde_json::to_string_pretty(&plan)?);
    } else {
        print_repo_executor_recovery_plan(&plan);
    }

    Ok(())
}

pub fn run_repo_executor_attempt(
    preflight_json: &str,
    approval_json: Option<&str>,
    recovery_json: Option<&str>,
    json: bool,
) -> Result<()> {
    let preflight_json = read_json_input(preflight_json, "repo executor attempt")?;
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&preflight_json)?;
    let approval = approval_json
        .map(|path| {
            parse_repo_executor_approval_artifact(&read_json_input(
                path,
                "repo executor attempt approval",
            )?)
        })
        .transpose()?;
    let recovery = recovery_json
        .map(|path| -> Result<RepoExecutorRecoveryPlan> {
            let recovery_json = read_json_input(path, "repo executor attempt recovery")?;
            Ok(serde_json::from_str::<RepoExecutorRecoveryPlan>(
                &recovery_json,
            )?)
        })
        .transpose()?;
    let decision =
        build_repo_executor_attempt_decision(&preflight, approval.as_ref(), recovery.as_ref());

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_repo_executor_attempt(&decision);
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

fn print_repo_executor_approval(decision: &RepoExecutorApprovalDecision) {
    println!("=== Repo Executor Approval ===");
    println!("status={:?}", decision.status);
    println!("preflight_status={:?}", decision.preflight_status);
    println!("approval_status={:?}", decision.approval_status);
    println!("approval_model_ready={}", decision.approval_model_ready);
    println!("repo_execution_allowed={}", decision.repo_execution_allowed);
    println!(
        "repo_root_execution_enabled={}",
        decision.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        decision.repo_root_mutation_allowed
    );
    println!("approval_present={}", decision.approval_present);
    println!(
        "approval_scope={}",
        decision
            .approval_scope
            .map(|scope| format!("{scope:?}"))
            .unwrap_or_else(|| "none".to_string())
    );
    println!(
        "fixture_approval_detected={}",
        decision.fixture_approval_detected
    );
    println!("product_gate_present={}", decision.product_gate_present);
    println!(
        "production_executor_implemented={}",
        decision.production_executor_implemented
    );
    println!("approval_summary={}", decision.approval_summary);
    println!("blocker_count={}", decision.blockers.len());
    for blocker in &decision.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn print_repo_executor_recovery_plan(plan: &RepoExecutorRecoveryPlan) {
    println!("=== Repo Executor Recovery Plan ===");
    println!("status={:?}", plan.status);
    println!("preflight_status={:?}", plan.preflight_status);
    println!("recovery_status={:?}", plan.recovery_status);
    println!("recovery_ready={}", plan.recovery_ready);
    println!(
        "fixture_recovery_available={}",
        plan.fixture_recovery_available
    );
    println!(
        "unsupported_until_product_gate={}",
        plan.unsupported_until_product_gate
    );
    println!("creates_file_snapshots={}", plan.creates_file_snapshots);
    println!("reads_secret_files={}", plan.reads_secret_files);
    println!("mutates_repo={}", plan.mutates_repo);
    println!(
        "repo_root_execution_enabled={}",
        plan.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        plan.repo_root_mutation_allowed
    );
    println!(
        "required_recovery_step_count={}",
        plan.required_recovery_steps.len()
    );
    println!("recovery_summary={}", plan.recovery_summary);
    println!("blocker_count={}", plan.blockers.len());
    for blocker in &plan.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn print_repo_executor_attempt(decision: &RepoExecutorAttemptDecision) {
    println!("=== Repo Executor Attempt ===");
    println!("status={:?}", decision.status);
    println!("preflight_status={:?}", decision.preflight_status);
    println!(
        "approval_status={}",
        decision
            .approval_status
            .map(|status| format!("{status:?}"))
            .unwrap_or_else(|| "none".to_string())
    );
    println!(
        "recovery_status={}",
        decision
            .recovery_status
            .map(|status| format!("{status:?}"))
            .unwrap_or_else(|| "none".to_string())
    );
    println!("repo_execution_allowed={}", decision.repo_execution_allowed);
    println!(
        "repo_root_execution_enabled={}",
        decision.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        decision.repo_root_mutation_allowed
    );
    println!(
        "production_execution_enabled={}",
        decision.production_execution_enabled
    );
    println!("approval_present={}", decision.approval_present);
    println!("recovery_present={}", decision.recovery_present);
    println!("recovery_ready={}", decision.recovery_ready);
    println!("audit_execution_marked={}", decision.audit_execution_marked);
    println!("no_mutation_performed={}", decision.no_mutation_performed);
    println!("attempt_summary={}", decision.attempt_summary);
    println!("blocker_count={}", decision.blockers.len());
    for blocker in &decision.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn parse_repo_executor_approval_artifact(input: &str) -> Result<RepoExecutorApprovalArtifact> {
    if let Ok(approval) = serde_json::from_str::<RepoExecutorApprovalArtifact>(input) {
        return Ok(approval);
    }

    let fixture_approval: WriteApprovalIssueDecision = serde_json::from_str(input)?;
    Ok(RepoExecutorApprovalArtifact {
        approval_id: fixture_approval
            .token
            .as_ref()
            .map(|token| token.token_id.clone()),
        scope: match fixture_approval.scope {
            WriteApprovalScope::FixtureOnly => RepoExecutorApprovalScope::FixtureOnly,
            WriteApprovalScope::Production => RepoExecutorApprovalScope::RepoRoot,
        },
        approved: fixture_approval.issued,
        product_gate_present: false,
        note: fixture_approval.blocked_reason.clone(),
    })
}

fn read_json_input(input_path: &str, label: &str) -> Result<String> {
    if input_path == "-" {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        if input.trim().is_empty() {
            anyhow::bail!("{label} requires non-empty JSON input");
        }
        return Ok(input);
    }

    let input = std::fs::read_to_string(input_path)?;
    if input.trim().is_empty() {
        anyhow::bail!("{label} requires non-empty JSON input");
    }
    Ok(input)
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
        RepoExecutorApprovalArtifact, RepoExecutorApprovalScope, RepoExecutorApprovalStatus,
        RepoExecutorAttemptStatus, RepoExecutorBlockerCode, RepoExecutorDesignStatus,
        RepoExecutorGateStatus, RepoExecutorMode, RepoExecutorOperation,
        RepoExecutorPreflightStatus, RepoExecutorRecoveryStatus, RepoExecutorTrackedStatus,
        build_repo_executor_approval_decision, build_repo_executor_attempt_decision,
        build_repo_executor_preflight, build_repo_executor_recovery_plan,
        build_repo_executor_status,
    };
    use tempfile::tempdir;

    #[test]
    fn repo_executor_design_reports_disabled_by_default() {
        let status = build_repo_executor_status();

        assert_eq!(status.design.design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(status.design.mode, RepoExecutorMode::RepoRootDesignGate);
        assert_eq!(
            status.design.status,
            RepoExecutorGateStatus::DisabledByDefault
        );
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
        assert!(
            status
                .blockers
                .iter()
                .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled)
        );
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

        assert_eq!(
            decision.preflight_status,
            RepoExecutorPreflightStatus::BlockedByDesign
        );
        assert_eq!(
            decision.target_tracked_status,
            RepoExecutorTrackedStatus::Tracked
        );
        assert!(!decision.repo_root_execution_enabled);
        assert!(!decision.repo_root_mutation_allowed);
        assert!(decision.no_mutation_performed);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled)
        );
    }

    #[test]
    fn repo_executor_approval_reports_modeled_but_blocked() {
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
                requested_by: "test.repo_executor_approval".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "repo executor approval test".to_string(),
                proposed_text: Some("next\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let approval = RepoExecutorApprovalArtifact {
            approval_id: Some("repo-root-approval".to_string()),
            scope: RepoExecutorApprovalScope::RepoRoot,
            approved: true,
            product_gate_present: true,
            note: Some("fake production approval".to_string()),
        };
        let decision = build_repo_executor_approval_decision(&preflight, Some(&approval));

        assert_eq!(
            decision.approval_status,
            RepoExecutorApprovalStatus::Modeled
        );
        assert!(decision.approval_model_ready);
        assert!(!decision.repo_execution_allowed);
        assert_eq!(
            decision.approval_scope,
            Some(RepoExecutorApprovalScope::RepoRoot)
        );
        assert!(decision.product_gate_present);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == RepoExecutorBlockerCode::RepoRootExecutorNotEnabled
        }));
    }

    #[test]
    fn repo_executor_recovery_plan_reports_required_not_enabled() {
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
                requested_by: "test.repo_executor_recovery".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "repo executor recovery test".to_string(),
                proposed_text: Some("next\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let recovery = build_repo_executor_recovery_plan(&preflight);

        assert_eq!(
            recovery.recovery_status,
            RepoExecutorRecoveryStatus::RequiredNotEnabled
        );
        assert!(!recovery.recovery_ready);
        assert!(recovery.fixture_recovery_available);
        assert!(recovery.unsupported_until_product_gate);
        assert!(!recovery.mutates_repo);
    }

    #[test]
    fn repo_executor_attempt_reports_blocked_design_state() {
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
                requested_by: "test.repo_executor_attempt".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "repo executor attempt test".to_string(),
                proposed_text: Some("next\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let approval = RepoExecutorApprovalArtifact {
            approval_id: Some("repo-root-approval".to_string()),
            scope: RepoExecutorApprovalScope::RepoRoot,
            approved: true,
            product_gate_present: true,
            note: Some("fake repo-root approval".to_string()),
        };
        let recovery = build_repo_executor_recovery_plan(&preflight);
        let decision =
            build_repo_executor_attempt_decision(&preflight, Some(&approval), Some(&recovery));

        assert_eq!(decision.status, RepoExecutorAttemptStatus::Blocked);
        assert!(!decision.repo_execution_allowed);
        assert!(!decision.repo_root_execution_enabled);
        assert!(!decision.repo_root_mutation_allowed);
        assert!(!decision.production_execution_enabled);
        assert!(!decision.audit_execution_marked);
        assert!(decision.no_mutation_performed);
    }
}
