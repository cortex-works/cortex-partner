use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use cortex_core::write_execute_real::{WriteExecuteRealState, build_write_execute_real_state};
use cortex_core::write_executor::{
    WriteExecutionDecision, WriteExecutionResult, WriteExecutorMode, WriteProductionGuardStatus,
    build_write_execution_decision, build_write_execution_production_check,
    build_write_production_guard_status, execute_write_plan_in_fixture,
    rollback_write_execution_in_fixture,
};
use cortex_core::write_plan::WritePlan;

use crate::write_audit;

pub fn run_write_executor_decision(
    plan_json: &str,
    mode: WriteExecutorMode,
    json: bool,
) -> Result<()> {
    let plan_json = read_json_input(plan_json, "write executor decision")?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write executor decision expects valid write plan JSON")?;
    let decision = build_write_execution_decision(&plan, mode);
    write_audit::record_write_executor_decision(&decision)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_write_executor_decision(&decision);
    }
    Ok(())
}

pub fn run_write_executor_fixture_apply(
    plan_json: &str,
    fixture_root: &str,
    json: bool,
) -> Result<()> {
    let plan_json = read_json_input(plan_json, "write executor fixture apply")?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write executor fixture apply expects valid write plan JSON")?;
    let result = execute_write_plan_in_fixture(&plan, Path::new(fixture_root));
    write_audit::record_write_execution_result(&result)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        print_write_executor_result(&result);
    }
    Ok(())
}

pub fn run_write_executor_fixture_rollback(execution_json: &str, json: bool) -> Result<()> {
    let execution_json = read_json_input(execution_json, "write executor fixture rollback")?;
    let execution: WriteExecutionResult = serde_json::from_str(&execution_json)
        .context("write executor fixture rollback expects valid write execution JSON")?;
    let result = rollback_write_execution_in_fixture(&execution);
    write_audit::record_write_execution_result(&result)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        print_write_executor_result(&result);
    }
    Ok(())
}

pub fn run_write_executor_production_check(plan_json: &str, json: bool) -> Result<()> {
    let plan_json = read_json_input(plan_json, "write executor production check")?;
    let plan: WritePlan = serde_json::from_str(&plan_json)
        .context("write executor production check expects valid write plan JSON")?;
    let decision = build_write_execution_production_check(&plan);

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_write_executor_decision(&decision);
    }
    Ok(())
}

pub fn run_write_production_guard(json: bool) -> Result<()> {
    let status = build_write_production_guard_status();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_write_production_guard(&status);
    }
    Ok(())
}

pub fn run_execute_real_status(json: bool) -> Result<()> {
    let status = build_write_execute_real_state();

    if json {
        println!("{}", serde_json::to_string_pretty(&status)?);
    } else {
        print_write_execute_real_status(&status);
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
            anyhow::bail!("{} requires non-empty plan JSON input", label);
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(input_path)
            .with_context(|| format!("failed to read plan JSON from {}", input_path))?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty plan JSON input", label);
        }
        Ok(input)
    }
}

fn print_write_executor_decision(decision: &WriteExecutionDecision) {
    println!("=== Write Executor Decision ===");
    println!("plan_id={}", decision.plan_id);
    println!("mode={:?}", decision.mode);
    println!("state={:?}", decision.state);
    println!("execution_enabled={}", decision.execution_enabled);
    println!(
        "production_execution_enabled={}",
        decision.production_execution_enabled
    );
    println!(
        "fixture_execution_enabled={}",
        decision.fixture_execution_enabled
    );
    println!("repo_mutation_allowed={}", decision.repo_mutation_allowed);
    println!("requires_clean_tree={}", decision.requires_clean_tree);
    println!("requires_approval={}", decision.requires_approval);
    println!("requires_snapshot={}", decision.requires_snapshot);
    println!("requires_audit={}", decision.requires_audit);
    println!("blocker_count={}", decision.blockers.len());
    for blocker in &decision.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn print_write_executor_result(result: &WriteExecutionResult) {
    println!("=== Write Executor Result ===");
    println!("plan_id={}", result.plan_id);
    println!("state={:?}", result.state);
    println!("execution_enabled={}", result.execution_enabled);
    println!(
        "production_execution_enabled={}",
        result.production_execution_enabled
    );
    println!(
        "fixture_execution_enabled={}",
        result.fixture_execution_enabled
    );
    println!("repo_mutation_allowed={}", result.repo_mutation_allowed);
    println!("repo_mutated={}", result.repo_mutated);
    println!("production_mutated={}", result.production_mutated);
    println!(
        "fixture_root={}",
        result.fixture_root.as_deref().unwrap_or("none")
    );
    println!("blocker_count={}", result.blockers.len());
    println!("audit_event_count={}", result.audit_events.len());
    println!("file_count={}", result.files.len());
    if let Some(handle) = &result.rollback_handle {
        println!("rollback_id={}", handle.rollback_id);
        println!("rollback_fixture_path={}", handle.fixture_path);
    }
}

fn print_write_production_guard(status: &WriteProductionGuardStatus) {
    println!("=== Write Production Guard ===");
    println!(
        "production_execute_real_available={}",
        status.production_execute_real_available
    );
    println!("repo_root_write_allowed={}", status.repo_root_write_allowed);
    println!(
        "production_executor_status={:?}",
        status.production_executor_status
    );
    println!(
        "production_attempt_result={:?}",
        status.production_attempt_result
    );
    println!("blocker_count={}", status.blockers.len());
    for blocker in &status.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
}

fn print_write_execute_real_status(status: &WriteExecuteRealState) {
    println!("=== Execute Real Status ===");
    println!("execute_real_status={:?}", status.execute_real_status);
    println!("execute_real_available={}", status.execute_real_available);
    println!(
        "repo_root_execution_enabled={}",
        status.repo_root_execution_enabled
    );
    println!(
        "repo_root_mutation_allowed={}",
        status.repo_root_mutation_allowed
    );
    println!("write_tools_enabled={}", status.write_tools_enabled);
    println!("primary_reason={:?}", status.primary_reason);
    println!("required_blocker_count={}", status.required_blockers.len());
    println!(
        "required_approval_count={}",
        status.required_approvals.len()
    );
    println!("required_proof_count={}", status.required_proofs.len());
    println!("proof_command_count={}", status.proof_commands.len());
    println!(
        "required_recovery_capability_count={}",
        status.required_recovery_capabilities.len()
    );
    println!("docs_reference_count={}", status.docs_references.len());
    println!("next_human_action={}", status.next_human_action);
    println!("no_action_control={}", status.no_action_control);
    println!("no_write_performed={}", status.no_write_performed);
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use cortex_core::write_approval::{
        WriteApprovalDenialReason, WriteApprovalIssueRequest, WriteApprovalIssuerMode,
        WriteApprovalScope, issue_write_approval_token,
    };
    use cortex_core::write_execute_real::{
        ExecuteRealApprovalRequirement, ExecuteRealDisabledReason, ExecuteRealStatus,
        build_write_execute_real_state,
    };
    use cortex_core::write_executor::{
        WriteExecutionBlocker, WriteExecutionBlockerCode, WriteExecutionDecision,
        WriteExecutionRequest, WriteExecutorMode, WriteExecutorState,
        build_write_execution_decision, build_write_production_guard_status,
    };
    use cortex_core::write_plan::{
        WriteApprovalStatus, WritePlan, WritePlanApproval, WritePlanDirtyTreePolicyStatus,
        WritePlanOperationKind, WritePlanPathPolicyStatus, WritePlanRequest,
        WritePlanSecretScanStatus, build_dry_run_write_plan,
    };

    fn fixture_request() -> WriteExecutionRequest {
        WriteExecutionRequest {
            plan_id: "plan-fixture".to_string(),
            requested_by: "test.write_executor".to_string(),
            mode: WriteExecutorMode::FixtureOnly,
            path_policy_status: WritePlanPathPolicyStatus::Allowed,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            approval_required: WritePlanApproval::DryRunPlan,
            allow_fixture_dirty_tree: true,
            ..WriteExecutionRequest::default()
        }
    }

    fn sample_plan() -> WritePlan {
        let root = tempdir().unwrap();
        std::fs::write(root.path().join("README.md"), "hello\n").unwrap();
        build_dry_run_write_plan(
            root.path(),
            WritePlanRequest {
                requested_by: "test.write_executor".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "executor decision test".to_string(),
                proposed_text: Some("hello from executor\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        )
    }

    #[test]
    fn write_executor_default_state_blocks() {
        let decision = WriteExecutionDecision::default();

        assert_eq!(decision.mode, WriteExecutorMode::Disabled);
        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(!decision.execution_enabled);
        assert!(!decision.production_execution_enabled);
        assert!(!decision.fixture_execution_enabled);
        assert!(!decision.repo_mutation_allowed);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| blocker.code == WriteExecutionBlockerCode::DisabledByDefault)
        );
    }

    #[test]
    fn write_executor_production_mode_blocks() {
        let request = WriteExecutionRequest {
            mode: WriteExecutorMode::ProductionBlocked,
            ..fixture_request()
        };
        let decision = WriteExecutionDecision::from_request(&request);

        assert_eq!(decision.mode, WriteExecutorMode::ProductionBlocked);
        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(!decision.production_execution_enabled);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteExecutionBlockerCode::ProductionExecutionBlocked
        }));
    }

    #[test]
    fn write_executor_fixture_mode_allowed_only_when_explicit() {
        let disabled = WriteExecutionDecision::default();
        let fixture = WriteExecutionDecision::from_request(&fixture_request());

        assert!(!disabled.fixture_execution_enabled);
        assert!(fixture.fixture_execution_enabled);
        assert_eq!(fixture.state, WriteExecutorState::Planned);
        assert!(fixture.blockers.is_empty());
        assert!(!fixture.execution_enabled);
    }

    #[test]
    fn write_executor_unsafe_path_blocks() {
        let mut decision = WriteExecutionDecision::from_request(&fixture_request());
        decision.add_blocker(WriteExecutionBlocker::unsafe_path());

        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| blocker.code == WriteExecutionBlockerCode::UnsafePath)
        );
    }

    #[test]
    fn write_executor_missing_approval_blocks() {
        let mut decision = WriteExecutionDecision::from_request(&fixture_request());
        decision.add_blocker(WriteExecutionBlocker::missing_approval());

        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == WriteExecutionBlockerCode::MissingApproval })
        );
    }

    #[test]
    fn write_executor_dirty_tree_blocks_production_but_not_allowed_fixture_preview() {
        let production_blockers = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::ProductionBlocked,
            WritePlanDirtyTreePolicyStatus::Dirty,
            true,
        );
        let fixture_blockers = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::FixtureOnly,
            WritePlanDirtyTreePolicyStatus::Dirty,
            true,
        );
        let fixture_blocked = WriteExecutionDecision::dirty_tree_blockers(
            WriteExecutorMode::FixtureOnly,
            WritePlanDirtyTreePolicyStatus::Dirty,
            false,
        );

        assert!(
            production_blockers
                .iter()
                .any(|blocker| { blocker.code == WriteExecutionBlockerCode::DirtyTreeNotClean })
        );
        assert!(fixture_blockers.is_empty());
        assert!(
            fixture_blocked
                .iter()
                .any(|blocker| { blocker.code == WriteExecutionBlockerCode::DirtyTreeNotClean })
        );
    }

    #[test]
    fn write_executor_production_execution_enabled_is_always_false() {
        let disabled = WriteExecutionDecision::default();
        let fixture = WriteExecutionDecision::from_request(&fixture_request());
        let production = WriteExecutionDecision::from_request(&WriteExecutionRequest {
            mode: WriteExecutorMode::ProductionBlocked,
            ..fixture_request()
        });

        assert!(!disabled.production_execution_enabled);
        assert!(!fixture.production_execution_enabled);
        assert!(!production.production_execution_enabled);
    }

    #[test]
    fn write_executor_decision_fixture_only_safe_plan_is_planned() {
        let plan = sample_plan();
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);

        assert_eq!(decision.state, WriteExecutorState::Planned);
        assert!(decision.blockers.is_empty());
        assert!(decision.fixture_execution_enabled);
        assert!(!decision.repo_mutation_allowed);
    }

    #[test]
    fn write_executor_decision_collects_multiple_blockers() {
        let mut plan = sample_plan();
        plan.sandbox_eligible = false;
        plan.sandbox_reason = "fixture execution is not allowed".to_string();
        plan.safety_report.secret_scan_status = WritePlanSecretScanStatus::BlockedSecretContent;
        plan.audit_summary.raw_secret_present = true;
        plan.approval_required = WritePlanApproval::UserConfirmedSingleFile;
        plan.approval_request.status = WriteApprovalStatus::BlockedMissingApproval;
        plan.rollback_manifest.entries.clear();
        plan.audit_summary.events.clear();
        plan.audit_summary.event_count = 0;

        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        let codes = decision
            .blockers
            .iter()
            .map(|blocker| blocker.code)
            .collect::<Vec<_>>();

        assert_eq!(decision.state, WriteExecutorState::Blocked);
        assert!(codes.contains(&WriteExecutionBlockerCode::SecretContentDetected));
        assert!(codes.contains(&WriteExecutionBlockerCode::MissingApproval));
        assert!(codes.contains(&WriteExecutionBlockerCode::MissingRollbackManifest));
        assert!(codes.contains(&WriteExecutionBlockerCode::MissingAuditPlan));
        assert!(codes.contains(&WriteExecutionBlockerCode::SandboxIneligible));
    }

    #[test]
    fn write_production_guard_reports_not_implemented() {
        let status = build_write_production_guard_status();
        let codes = status
            .blockers
            .iter()
            .map(|blocker| blocker.code)
            .collect::<Vec<_>>();

        assert!(!status.production_execute_real_available);
        assert!(!status.repo_root_write_allowed);
        assert!(codes.contains(&WriteExecutionBlockerCode::ProductionExecutorNotImplemented));
    }

    #[test]
    fn execute_real_state_reports_design_gated_disabled_status() {
        let state = build_write_execute_real_state();

        assert_eq!(state.execute_real_status, ExecuteRealStatus::Disabled);
        assert!(!state.execute_real_available);
        assert!(!state.repo_root_execution_enabled);
        assert!(!state.repo_root_mutation_allowed);
        assert!(!state.write_tools_enabled);
        assert_eq!(
            state.primary_reason,
            ExecuteRealDisabledReason::RepoRootExecutorDesignGated
        );
        assert!(
            state
                .required_approvals
                .contains(&ExecuteRealApprovalRequirement::OperatorApprovalCeremonyDraft)
        );
        assert!(state.no_action_control);
        assert!(state.no_write_performed);
    }

    #[test]
    fn write_approval_issuer_defaults_disabled() {
        let request = WriteApprovalIssueRequest::default();

        assert_eq!(request.issuer_mode, WriteApprovalIssuerMode::Disabled);
        assert_eq!(request.scope, WriteApprovalScope::FixtureOnly);
        assert_eq!(request.ttl_seconds, 0);
    }

    #[test]
    fn write_approval_fixture_only_token_issues_for_safe_fixture_decision() {
        let plan = sample_plan();
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        let request = WriteApprovalIssueRequest::from_decision(
            &decision,
            WriteApprovalScope::FixtureOnly,
            300,
            WriteApprovalIssuerMode::FixtureOnly,
            "test.write_approval",
        );

        let issued = issue_write_approval_token(&decision, request);
        let token = issued
            .token
            .as_ref()
            .expect("fixture token should be present");
        let token_json = serde_json::to_string(token).unwrap();

        assert!(issued.issued);
        assert!(issued.denial_reason.is_none());
        assert!(!token.production_allowed);
        assert!(token.fixture_only);
        assert_eq!(token.scope, WriteApprovalScope::FixtureOnly);
        assert_eq!(token.issuer_mode, WriteApprovalIssuerMode::FixtureOnly);
        assert_eq!(token.plan_id, plan.plan_id);
        assert_eq!(
            token.decision_id.as_deref(),
            Some(decision.execution_id.as_str())
        );
        assert!(token.execution_id.is_none());
        assert!(token.repo_context_hash.is_some());
        assert!(!token.proof_hash.is_empty());
        assert!(!token_json.contains("hello from executor"));
        assert!(!token_json.contains("sk-"));
    }

    #[test]
    fn write_approval_production_scope_is_always_denied() {
        let plan = sample_plan();
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        let request = WriteApprovalIssueRequest::from_decision(
            &decision,
            WriteApprovalScope::Production,
            300,
            WriteApprovalIssuerMode::FixtureOnly,
            "test.write_approval",
        );

        let issued = issue_write_approval_token(&decision, request);

        assert!(!issued.issued);
        assert!(issued.token.is_none());
        assert_eq!(
            issued.denial_reason,
            Some(WriteApprovalDenialReason::ProductionApprovalUnavailable)
        );
    }

    #[test]
    fn write_approval_blocked_decision_is_denied() {
        let mut plan = sample_plan();
        plan.approval_required = WritePlanApproval::UserConfirmedSingleFile;
        plan.approval_request.status = WriteApprovalStatus::BlockedMissingApproval;
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        let request = WriteApprovalIssueRequest::from_decision(
            &decision,
            WriteApprovalScope::FixtureOnly,
            300,
            WriteApprovalIssuerMode::FixtureOnly,
            "test.write_approval",
        );

        let issued = issue_write_approval_token(&decision, request);

        assert!(!issued.issued);
        assert!(issued.token.is_none());
        assert_eq!(
            issued.denial_reason,
            Some(WriteApprovalDenialReason::BlockedDecision)
        );
    }

    #[test]
    fn write_approval_token_is_unique_per_issue_call() {
        let plan = sample_plan();
        let decision = build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly);
        let first_request = WriteApprovalIssueRequest::from_decision(
            &decision,
            WriteApprovalScope::FixtureOnly,
            300,
            WriteApprovalIssuerMode::FixtureOnly,
            "test.write_approval",
        );
        let second_request = WriteApprovalIssueRequest::from_decision(
            &decision,
            WriteApprovalScope::FixtureOnly,
            300,
            WriteApprovalIssuerMode::FixtureOnly,
            "test.write_approval",
        );

        let first = issue_write_approval_token(&decision, first_request);
        let second = issue_write_approval_token(&decision, second_request);

        assert_ne!(
            first.token.as_ref().unwrap().token_id,
            second.token.as_ref().unwrap().token_id
        );
        assert_eq!(
            first.token.as_ref().unwrap().repo_context_hash,
            second.token.as_ref().unwrap().repo_context_hash
        );
    }
}
