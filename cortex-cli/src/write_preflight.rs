#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use cortex_core::{
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_preflight::{
            WritePreflightBlockerCode, WritePreflightRequest, WritePreflightStatus,
            build_write_preflight_decision,
        },
    };

    fn sample_plan(repo_root: &std::path::Path) -> cortex_core::write_plan::WritePlan {
        std::fs::write(repo_root.join("README.md"), "hello\n").unwrap();
        build_dry_run_write_plan(
            repo_root,
            WritePlanRequest {
                requested_by: "test.write_preflight".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "write preflight test".to_string(),
                proposed_text: Some("hello from preflight\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        )
    }

    #[test]
    fn write_preflight_safe_fixture_root_reports_preview_only() {
        let repo_root = tempdir().unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(repo_root.path());

        let decision = build_write_preflight_decision(&WritePreflightRequest::from_plan(
            &plan,
            Some(fixture_root.path()),
        ));

        assert_eq!(decision.status, WritePreflightStatus::PreviewOnly);
        assert!(decision.fixture_available);
        assert!(!decision.production_available);
        assert!(!decision.production_execution_allowed);
        assert!(!decision.repo_mutation_allowed);
        assert!(decision.approval_required);
        assert!(decision.audit_required);
        assert!(decision.recovery_required);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == WritePreflightBlockerCode::MissingApprovalToken })
        );
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == WritePreflightBlockerCode::MissingAuditSummary })
        );
        assert!(
            decision.blockers.iter().any(|blocker| {
                blocker.code == WritePreflightBlockerCode::MissingRecoveryPacket
            })
        );
    }

    #[test]
    fn write_preflight_fixture_root_inside_repo_is_blocked() {
        let repo_root = tempdir().unwrap();
        let fixture_root = repo_root.path().join("fixture-root");
        std::fs::create_dir_all(&fixture_root).unwrap();
        let plan = sample_plan(repo_root.path());

        let decision = build_write_preflight_decision(&WritePreflightRequest::from_plan(
            &plan,
            Some(fixture_root.as_path()),
        ));

        assert_eq!(decision.status, WritePreflightStatus::Blocked);
        assert!(!decision.fixture_available);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WritePreflightBlockerCode::FixtureRootInsideRepository
        }));
    }

    #[test]
    fn write_preflight_fixture_only_ready_requires_all_metadata() {
        let repo_root = tempdir().unwrap();
        let fixture_root = tempdir().unwrap();
        let plan = sample_plan(repo_root.path());
        let mut request = WritePreflightRequest::from_plan(&plan, Some(fixture_root.path()));
        request.approval_token_id = Some("approval-token-1".to_string());
        request.audit_summary_id = Some("audit-summary-1".to_string());
        request.recovery_packet_id = Some("recovery-packet-1".to_string());
        request.staged_confirmation_required = false;
        request.rollback_drill_required = false;

        let decision = build_write_preflight_decision(&request);

        assert_eq!(decision.status, WritePreflightStatus::FixtureOnlyReady);
        assert!(decision.fixture_available);
        assert!(decision.blockers.is_empty());
        assert_eq!(
            decision.approval_token_id.as_deref(),
            Some("approval-token-1")
        );
        assert_eq!(
            decision.audit_summary_id.as_deref(),
            Some("audit-summary-1")
        );
        assert_eq!(
            decision.recovery_packet_id.as_deref(),
            Some("recovery-packet-1")
        );
    }
}
