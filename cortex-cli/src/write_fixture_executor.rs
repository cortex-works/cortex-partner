use std::{io::Read, path::Path};

use anyhow::{Context, Result};
use cortex_core::{
    valve::hash_input,
    write_approval::WriteApprovalIssueDecision,
    write_confirmation::WriteConfirmationDecision,
    write_executor::WriteExecutionDecision,
    write_fixture_executor::{
        FixtureExecutorOperation, FixtureExecutorRequest, FixtureExecutorResult,
        execute_fixture_executor_request, rollback_fixture_executor_result,
    },
    write_plan::{WritePlan, WritePlanOperationKind},
    write_preflight::{WritePreflightBlockerCode, WritePreflightDecision, WritePreflightStatus},
    write_recovery::WriteRecoveryPacket,
};

use crate::write_audit;

pub fn run_write_fixture_apply(
    execution_json: &str,
    preflight_json: &str,
    confirmation_json: &str,
    approval_json: &str,
    recovery_json: &str,
    fixture_root: &str,
    json: bool,
) -> Result<()> {
    let execution_json = read_json_input(execution_json, "write fixture apply")?;
    let execution_input = parse_execution_input(&execution_json)?;
    let preflight_json = read_json_input(preflight_json, "write fixture apply preflight")?;
    let preflight: WritePreflightDecision = serde_json::from_str(&preflight_json)
        .context("write fixture apply expects valid write preflight JSON")?;
    let confirmation_json = read_json_input(confirmation_json, "write fixture apply confirmation")?;
    let confirmation: WriteConfirmationDecision = serde_json::from_str(&confirmation_json)
        .context("write fixture apply expects valid write confirmation JSON")?;
    let approval_json = read_json_input(approval_json, "write fixture apply approval")?;
    let approval: WriteApprovalIssueDecision = serde_json::from_str(&approval_json)
        .context("write fixture apply expects valid write approval JSON")?;
    let recovery_json = read_json_input(recovery_json, "write fixture apply recovery")?;
    let recovery: WriteRecoveryPacket = serde_json::from_str(&recovery_json)
        .context("write fixture apply expects valid write recovery packet JSON")?;

    let audit_token_id = approval.token.as_ref().map(|token| token.token_id.clone());
    let request = build_fixture_executor_request(
        &execution_input,
        &preflight,
        &confirmation,
        &approval,
        &recovery,
        fixture_root,
        true,
    );

    let requested_event_id = write_audit::record_fixture_executor_apply_request(
        &request.plan_id,
        &request.execution_id,
        audit_token_id.as_deref(),
        &request.target_path,
    )?;
    let mut result = execute_fixture_executor_request(&request);
    let completed_event_id =
        write_audit::record_fixture_executor_result(&result, audit_token_id.as_deref())?;
    result.audit_event_ids = vec![requested_event_id, completed_event_id];

    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        print_fixture_executor_result(&result);
    }
    Ok(())
}

pub fn run_write_fixture_rollback(
    apply_result_json: &str,
    recovery_json: &str,
    fixture_root: &str,
    json: bool,
) -> Result<()> {
    let apply_result_json = read_json_input(apply_result_json, "write fixture rollback")?;
    let apply_result: FixtureExecutorResult = serde_json::from_str(&apply_result_json)
        .context("write fixture rollback expects valid fixture executor result JSON")?;
    let recovery_json = read_json_input(recovery_json, "write fixture rollback recovery")?;
    let recovery: WriteRecoveryPacket = serde_json::from_str(&recovery_json)
        .context("write fixture rollback expects valid write recovery packet JSON")?;

    let requested_event_id = write_audit::record_fixture_executor_rollback_request(
        &apply_result.plan_id,
        &apply_result.execution_id,
        &apply_result.target_path,
    )?;
    let mut result =
        rollback_fixture_executor_result(&apply_result, &recovery, Path::new(fixture_root));
    let completed_event_id = write_audit::record_fixture_executor_result(&result, None)?;
    result.audit_event_ids = vec![requested_event_id, completed_event_id];

    if json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        print_fixture_executor_result(&result);
    }
    Ok(())
}

fn build_fixture_executor_request(
    execution_input: &FixtureExecutionInput,
    preflight: &WritePreflightDecision,
    confirmation: &WriteConfirmationDecision,
    approval: &WriteApprovalIssueDecision,
    recovery: &WriteRecoveryPacket,
    fixture_root: &str,
    audit_storage_available: bool,
) -> FixtureExecutorRequest {
    let (plan_id, execution_id, repo_root, operation, target_path, proposed_text) =
        match execution_input {
            FixtureExecutionInput::Plan(plan) => {
                let (operation, target_path, proposed_text) = plan_details(plan);
                let execution_id = preflight
                    .decision_id
                    .clone()
                    .or(confirmation.decision_id.clone())
                    .or(approval.execution_id.clone())
                    .or(approval.decision_id.clone())
                    .unwrap_or_else(|| recovery.execution_id.clone());
                (
                    plan.plan_id.clone(),
                    execution_id,
                    plan.path_policy.project_root_display.clone(),
                    operation,
                    target_path,
                    proposed_text,
                )
            }
            FixtureExecutionInput::Decision(decision) => (
                decision.plan_id.clone(),
                decision.execution_id.clone(),
                recovery.rollback_handle.repo_root.clone(),
                if recovery.rollback_handle.snapshot_path.is_some() {
                    FixtureExecutorOperation::ReplaceFile
                } else {
                    FixtureExecutorOperation::CreateFile
                },
                recovery.rollback_handle.target_path.clone(),
                None,
            ),
        };

    let approval_token_id = approval.token.as_ref().map(|token| token.token_id.clone());
    let recovery_packet_id = write_recovery_packet_id(recovery);
    let audit_ids_match = preflight.audit_summary_id.is_some()
        && preflight.audit_summary_id == confirmation.audit_summary_id;
    let preflight_passed = matches!(
        preflight.status,
        WritePreflightStatus::FixtureOnlyReady | WritePreflightStatus::PreviewOnly
    ) && preflight.fixture_available
        && !preflight.production_execution_allowed
        && !preflight.repo_mutation_allowed
        && preflight.plan_id == plan_id
        && preflight.decision_id.as_deref() == Some(execution_id.as_str())
        && preflight.approval_token_id == approval_token_id
        && preflight.recovery_packet_id.as_deref() == Some(recovery_packet_id.as_str())
        && audit_ids_match
        && preflight.blockers.iter().all(|blocker| {
            matches!(
                blocker.code,
                WritePreflightBlockerCode::StagedConfirmationRequired
                    | WritePreflightBlockerCode::RollbackDrillRequired
            )
        });
    let confirmation_passed = confirmation.fixture_drill_allowed
        && !confirmation.production_execution_allowed
        && !confirmation.repo_mutation_allowed
        && confirmation.plan_id == plan_id
        && confirmation.decision_id.as_deref() == Some(execution_id.as_str())
        && confirmation.approval_token_id == approval_token_id
        && confirmation.recovery_packet_id.as_deref() == Some(recovery_packet_id.as_str())
        && confirmation.audit_summary_id == preflight.audit_summary_id;

    FixtureExecutorRequest {
        request_id: format!(
            "fixture-apply:{}",
            hash_input(&format!("{}:{}", plan_id, execution_id))
        ),
        plan_id,
        execution_id,
        repo_root,
        fixture_root: fixture_root.to_string(),
        operation,
        target_path,
        proposed_text,
        preflight_passed,
        confirmation_passed,
        approval_token_id,
        approval_scope: approval.scope,
        approval_fixture_only: approval.issued
            && approval.fixture_only
            && !approval.production_allowed,
        recovery_packet: Some(recovery.clone()),
        audit_storage_available,
        production_mode: false,
    }
}

fn plan_details(plan: &WritePlan) -> (FixtureExecutorOperation, String, Option<String>) {
    let operation = plan.operations.first();
    let operation_kind = operation
        .map(|operation| match operation.operation_kind {
            WritePlanOperationKind::Create => FixtureExecutorOperation::CreateFile,
            WritePlanOperationKind::Replace => FixtureExecutorOperation::ReplaceFile,
            _ => FixtureExecutorOperation::Unsupported,
        })
        .unwrap_or(FixtureExecutorOperation::Unsupported);
    let target_path = plan
        .path_policy
        .normalized_relative_path
        .clone()
        .or_else(|| operation.map(|operation| operation.target_path.clone()))
        .unwrap_or_default();
    let proposed_text = operation.and_then(|operation| operation.proposed_text.clone());

    (operation_kind, target_path, proposed_text)
}

fn print_fixture_executor_result(result: &FixtureExecutorResult) {
    println!("=== Fixture Executor Result ===");
    println!("plan_id={}", result.plan_id);
    println!("execution_id={}", result.execution_id);
    println!("state={:?}", result.state);
    println!("fixture_root={}", result.fixture_root);
    println!("target_path={}", result.target_path);
    println!("repo_mutation={}", result.repo_mutation);
    println!("production_execution={}", result.production_execution);
    println!(
        "recovery_handle_id={}",
        result.recovery_handle_id.as_deref().unwrap_or("none")
    );
    println!("audit_event_count={}", result.audit_event_ids.len());
    println!("blocker_count={}", result.blockers.len());
}

fn write_recovery_packet_id(packet: &WriteRecoveryPacket) -> String {
    hash_input(&format!(
        "write_recovery_packet:plan_id={} execution_id={} repo_root_hash={} fixture_root={} files={} repo_mutation_detected={} production_supported={}",
        packet.plan_id,
        packet.execution_id,
        packet.repo_root_hash,
        packet.fixture_root,
        packet.files.len(),
        packet.repo_mutation_detected,
        packet.production_recovery_supported,
    ))
}

enum FixtureExecutionInput {
    Plan(Box<WritePlan>),
    Decision(WriteExecutionDecision),
}

fn parse_execution_input(input: &str) -> Result<FixtureExecutionInput> {
    if let Ok(plan) = serde_json::from_str::<WritePlan>(input) {
        return Ok(FixtureExecutionInput::Plan(Box::new(plan)));
    }
    if let Ok(decision) = serde_json::from_str::<WriteExecutionDecision>(input) {
        return Ok(FixtureExecutionInput::Decision(decision));
    }

    anyhow::bail!(
        "write fixture apply expects write plan JSON or write executor decision JSON for --execution-json"
    )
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
            .with_context(|| format!("failed to read {} JSON from {}", label, input_path))?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    }
}

#[cfg(test)]
mod tests {
    use std::{os::unix::fs::symlink, path::Path};

    use tempfile::tempdir;

    use cortex_core::{
        write_approval::WriteApprovalScope,
        write_executor::WriteExecutionRollbackHandle,
        write_fixture_executor::{
            FixtureExecutorBlockerCode, FixtureExecutorOperation, FixtureExecutorRequest,
            FixtureExecutorState, execute_fixture_executor_request,
            rollback_fixture_executor_result,
        },
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_recovery::{
            WriteRecoveryFileEntry, WriteRecoveryInstruction, WriteRecoveryPacket,
            WriteRecoverySafetyCheck, WriteRecoveryStatus,
        },
    };

    fn sample_plan(
        repo_root: &Path,
        operation_kind: WritePlanOperationKind,
        target_path: &str,
        proposed_text: &str,
    ) -> cortex_core::write_plan::WritePlan {
        build_dry_run_write_plan(
            repo_root,
            WritePlanRequest {
                requested_by: "test.fixture_executor".to_string(),
                operation_kind,
                target_path_display: target_path.to_string(),
                summary: "fixture executor test".to_string(),
                proposed_text: Some(proposed_text.to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        )
    }

    fn sample_recovery_packet(
        plan_id: &str,
        execution_id: &str,
        repo_root: &Path,
        fixture_root: &Path,
        target_path: &str,
        include_snapshot: bool,
    ) -> WriteRecoveryPacket {
        let fixture_path = fixture_root.join(target_path);
        let snapshot_path = include_snapshot.then(|| {
            fixture_root
                .join(".cortex-write-executor")
                .join(execution_id)
                .join("snapshot")
                .join(target_path)
        });

        WriteRecoveryPacket {
            plan_id: plan_id.to_string(),
            execution_id: execution_id.to_string(),
            status: WriteRecoveryStatus::FixtureOnlyReady,
            fixture_root: fixture_root.display().to_string(),
            rollback_handle: WriteExecutionRollbackHandle {
                rollback_id: "rollback-1".to_string(),
                plan_id: plan_id.to_string(),
                repo_root: repo_root.display().to_string(),
                fixture_root: fixture_root.display().to_string(),
                target_path: target_path.to_string(),
                fixture_path: fixture_path.display().to_string(),
                snapshot_path: snapshot_path
                    .as_ref()
                    .map(|path| path.display().to_string()),
                original_content_hash: None,
            },
            files: vec![WriteRecoveryFileEntry {
                target_path: target_path.to_string(),
                fixture_path: Some(fixture_path.display().to_string()),
                snapshot_path: snapshot_path
                    .as_ref()
                    .map(|path| path.display().to_string()),
                original_content_hash: None,
                content_hash_after: None,
                rollback_available: true,
                blocked_reason: None,
            }],
            repo_root_hash: "repo-root-hash".to_string(),
            recovery_instructions: vec![WriteRecoveryInstruction {
                step: "inspect".to_string(),
                detail: "fixture only".to_string(),
            }],
            safety_checks: vec![WriteRecoverySafetyCheck {
                name: "fixture_only_execution".to_string(),
                passed: true,
                detail: "fixture only".to_string(),
            }],
            production_recovery_supported: false,
            repo_mutation_detected: false,
        }
    }

    fn sample_request(
        repo_root: &Path,
        fixture_root: &Path,
        operation: FixtureExecutorOperation,
        target_path: &str,
        proposed_text: Option<&str>,
        recovery_packet: Option<WriteRecoveryPacket>,
    ) -> FixtureExecutorRequest {
        FixtureExecutorRequest {
            request_id: "request-1".to_string(),
            plan_id: "plan-1".to_string(),
            execution_id: "execution-1".to_string(),
            repo_root: repo_root.display().to_string(),
            fixture_root: fixture_root.display().to_string(),
            operation,
            target_path: target_path.to_string(),
            proposed_text: proposed_text.map(str::to_string),
            preflight_passed: true,
            confirmation_passed: true,
            approval_token_id: Some("approval-token-1".to_string()),
            approval_scope: WriteApprovalScope::FixtureOnly,
            approval_fixture_only: true,
            recovery_packet,
            audit_storage_available: true,
            production_mode: false,
        }
    }

    #[test]
    fn fixture_executor_blocks_relative_fixture_root() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );
        request.fixture_root = "relative-fixture-root".to_string();

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(
                |blocker| blocker.code == FixtureExecutorBlockerCode::FixtureRootMustBeAbsolute
            )
        );
    }

    #[test]
    fn fixture_executor_blocks_missing_fixture_directory() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let missing_root = fixture_root.path().join("missing");
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            missing_root.as_path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result
                .blockers
                .iter()
                .any(|blocker| blocker.code == FixtureExecutorBlockerCode::FixtureRootMissing)
        );
    }

    #[test]
    fn fixture_executor_blocks_fixture_root_inside_repo() {
        let repo_root = tempdir().unwrap();
        std::fs::create_dir_all(repo_root.path().join("fixture-root")).unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            repo_root.path().join("fixture-root").as_path(),
            "README.md",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            repo_root.path().join("fixture-root").as_path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::FixtureRootInsideRepository
        }));
    }

    #[test]
    fn fixture_executor_blocks_target_path_escape() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "../escape.txt",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "../escape.txt",
            Some("updated\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::TargetPathOutsideFixtureRoot
        }));
    }

    #[test]
    fn fixture_executor_blocks_secret_like_path() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join(".env"), "OLD=value\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            ".env",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            ".env",
            Some("NEW=value\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(|blocker| {
                blocker.code == FixtureExecutorBlockerCode::SensitivePathBlocked
            })
        );
    }

    #[test]
    fn fixture_executor_blocks_secret_like_content() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("OPENAI_API_KEY=sk-1234567890abcdefghijkl\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(|blocker| {
                blocker.code == FixtureExecutorBlockerCode::SecretContentBlocked
            })
        );
    }

    #[test]
    fn fixture_executor_blocks_missing_recovery_packet() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            None,
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(|blocker| {
                blocker.code == FixtureExecutorBlockerCode::MissingRecoveryPacket
            })
        );
    }

    #[test]
    fn fixture_executor_blocks_audit_unavailable() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );
        request.audit_storage_available = false;

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(|blocker| {
                blocker.code == FixtureExecutorBlockerCode::AuditLedgerUnavailable
            })
        );
    }

    #[test]
    fn fixture_executor_blocks_production_mode() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );
        request.production_mode = true;

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::ProductionExecutionUnavailable
        }));
    }

    #[test]
    fn fixture_executor_blocks_unsupported_operation() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::Unsupported,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(
            result.blockers.iter().any(|blocker| {
                blocker.code == FixtureExecutorBlockerCode::UnsupportedOperation
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn fixture_executor_blocks_symlink_traversal() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let outside_root = tempdir().unwrap();
        std::fs::create_dir_all(fixture_root.path().join("nested")).unwrap();
        std::fs::remove_dir(fixture_root.path().join("nested")).unwrap();
        symlink(outside_root.path(), fixture_root.path().join("nested")).unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "nested/escape.txt",
            false,
        );
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::CreateFile,
            "nested/escape.txt",
            Some("created\n"),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::SymlinkTraversalBlocked
        }));
    }

    #[test]
    fn fixture_executor_replace_file_succeeds() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(
            repo_root.path(),
            WritePlanOperationKind::Replace,
            "README.md",
            "updated\n",
        );
        let packet = sample_recovery_packet(
            &plan.plan_id,
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet),
        );
        request.plan_id = plan.plan_id.clone();

        let result = execute_fixture_executor_request(&request);
        let fixture_path = fixture_root.path().join("README.md");
        let snapshot_path = fixture_root
            .path()
            .join(".cortex-write-executor")
            .join("execution-1")
            .join("snapshot")
            .join("README.md");

        assert_eq!(result.state, FixtureExecutorState::AppliedFixtureOnly);
        assert_eq!(std::fs::read_to_string(&fixture_path).unwrap(), "updated\n");
        assert_eq!(
            std::fs::read_to_string(repo_root.path().join("README.md")).unwrap(),
            "hello\n"
        );
        assert_eq!(std::fs::read_to_string(&snapshot_path).unwrap(), "hello\n");
        assert_eq!(result.recovery_handle_id.as_deref(), Some("rollback-1"));
        assert!(
            result
                .mutation_summary
                .as_ref()
                .is_some_and(|summary| summary.replaced_file)
        );
    }

    #[test]
    fn fixture_executor_create_file_succeeds() {
        let repo_root = tempdir().unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(
            repo_root.path(),
            WritePlanOperationKind::Create,
            "docs/new.md",
            "created\n",
        );
        let packet = sample_recovery_packet(
            &plan.plan_id,
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "docs/new.md",
            false,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::CreateFile,
            "docs/new.md",
            Some("created\n"),
            Some(packet),
        );
        request.plan_id = plan.plan_id.clone();

        let result = execute_fixture_executor_request(&request);
        let fixture_path = fixture_root.path().join("docs/new.md");

        assert_eq!(result.state, FixtureExecutorState::AppliedFixtureOnly);
        assert_eq!(std::fs::read_to_string(&fixture_path).unwrap(), "created\n");
        assert!(!repo_root.path().join("docs/new.md").exists());
        assert!(
            result
                .mutation_summary
                .as_ref()
                .is_some_and(|summary| summary.created_file && summary.snapshot_path.is_none())
        );
    }

    #[test]
    fn fixture_executor_output_omits_raw_secret_content() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let packet = sample_recovery_packet(
            "plan-1",
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let secret_text = "OPENAI_API_KEY=sk-1234567890abcdefghijkl\n";
        let request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some(secret_text),
            Some(packet),
        );

        let result = execute_fixture_executor_request(&request);
        let json = serde_json::to_string(&result).unwrap();

        assert_eq!(result.state, FixtureExecutorState::Blocked);
        assert!(!json.contains(secret_text.trim()));
        assert!(!json.contains("sk-1234567890abcdefghijkl"));
    }

    #[test]
    fn write_fixture_rollback_restores_snapshot() {
        let repo_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(
            repo_root.path(),
            WritePlanOperationKind::Replace,
            "README.md",
            "updated\n",
        );
        let packet = sample_recovery_packet(
            &plan.plan_id,
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "README.md",
            true,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::ReplaceFile,
            "README.md",
            Some("updated\n"),
            Some(packet.clone()),
        );
        request.plan_id = plan.plan_id.clone();
        let apply_result = execute_fixture_executor_request(&request);

        let rollback_result =
            rollback_fixture_executor_result(&apply_result, &packet, fixture_root.path());

        assert_eq!(
            rollback_result.state,
            FixtureExecutorState::RolledBackFixtureOnly
        );
        assert_eq!(
            std::fs::read_to_string(fixture_root.path().join("README.md")).unwrap(),
            "hello\n"
        );
        assert!(
            rollback_result
                .mutation_summary
                .as_ref()
                .is_some_and(|summary| summary.restored_file)
        );
    }

    #[test]
    fn write_fixture_rollback_deletes_created_file() {
        let repo_root = tempdir().unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(
            repo_root.path(),
            WritePlanOperationKind::Create,
            "docs/new.md",
            "created\n",
        );
        let packet = sample_recovery_packet(
            &plan.plan_id,
            "execution-1",
            repo_root.path(),
            fixture_root.path(),
            "docs/new.md",
            false,
        );
        let mut request = sample_request(
            repo_root.path(),
            fixture_root.path(),
            FixtureExecutorOperation::CreateFile,
            "docs/new.md",
            Some("created\n"),
            Some(packet.clone()),
        );
        request.plan_id = plan.plan_id.clone();
        let apply_result = execute_fixture_executor_request(&request);

        let rollback_result =
            rollback_fixture_executor_result(&apply_result, &packet, fixture_root.path());

        assert_eq!(
            rollback_result.state,
            FixtureExecutorState::RolledBackFixtureOnly
        );
        assert!(!fixture_root.path().join("docs/new.md").exists());
        assert!(
            rollback_result
                .mutation_summary
                .as_ref()
                .is_some_and(|summary| summary.deleted_file)
        );
    }
}
