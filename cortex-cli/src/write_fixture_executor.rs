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
                snapshot_path: snapshot_path.as_ref().map(|path| path.display().to_string()),
                original_content_hash: None,
            },
            files: vec![WriteRecoveryFileEntry {
                target_path: target_path.to_string(),
                fixture_path: Some(fixture_path.display().to_string()),
                snapshot_path: snapshot_path.as_ref().map(|path| path.display().to_string()),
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
        assert!(result
            .blockers
            .iter()
            .any(|blocker| blocker.code == FixtureExecutorBlockerCode::FixtureRootMustBeAbsolute));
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
        assert!(result
            .blockers
            .iter()
            .any(|blocker| blocker.code == FixtureExecutorBlockerCode::FixtureRootMissing));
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
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::SensitivePathBlocked
        }));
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
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::SecretContentBlocked
        }));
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
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::MissingRecoveryPacket
        }));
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
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::AuditLedgerUnavailable
        }));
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
        assert!(result.blockers.iter().any(|blocker| {
            blocker.code == FixtureExecutorBlockerCode::UnsupportedOperation
        }));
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
        assert_eq!(std::fs::read_to_string(repo_root.path().join("README.md")).unwrap(), "hello\n");
        assert_eq!(std::fs::read_to_string(&snapshot_path).unwrap(), "hello\n");
        assert_eq!(result.recovery_handle_id.as_deref(), Some("rollback-1"));
        assert!(result
            .mutation_summary
            .as_ref()
            .is_some_and(|summary| summary.replaced_file));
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
        assert!(result
            .mutation_summary
            .as_ref()
            .is_some_and(|summary| summary.created_file && summary.snapshot_path.is_none()));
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
}