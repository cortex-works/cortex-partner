#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use cortex_core::{
        write_confirmation::{
            WriteConfirmationBlockerCode, WriteConfirmationRequest, WriteConfirmationStage,
            WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE,
            WRITE_CONFIRMATION_PRODUCTION_PHRASE, build_write_confirmation_preview,
        },
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_preflight::{WritePreflightRequest, build_write_preflight_decision},
    };

    fn sample_preflight(include_metadata: bool) -> cortex_core::write_preflight::WritePreflightDecision {
        let repo_root = tempdir().unwrap();
        let fixture_root = tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.write_confirmation".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "write confirmation test".to_string(),
                proposed_text: Some("hello from confirmation\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );

        let mut request = WritePreflightRequest::from_plan(&plan, Some(fixture_root.path()));
        if include_metadata {
            request.decision_id = Some("decision-1".to_string());
            request.approval_token_id = Some("approval-token-1".to_string());
            request.audit_summary_id = Some("audit-summary-1".to_string());
            request.recovery_packet_id = Some("recovery-packet-1".to_string());
        }
        build_write_preflight_decision(&request)
    }

    #[test]
    fn write_confirmation_fixture_phrase_allows_fixture_drill_only() {
        let preflight = sample_preflight(true);
        let request = WriteConfirmationRequest::from_preflight(
            &preflight,
            Some(WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string()),
            "test.write_confirmation",
        );

        let decision = build_write_confirmation_preview(&preflight, request);

        assert!(decision.fixture_drill_allowed);
        assert!(!decision.production_execution_allowed);
        assert!(!decision.repo_mutation_allowed);
        assert!(decision.blockers.is_empty());
        assert!(decision.completed_stages.contains(&WriteConfirmationStage::ReviewPlan));
        assert!(decision.completed_stages.contains(&WriteConfirmationStage::ReviewDiff));
        assert!(decision.completed_stages.contains(&WriteConfirmationStage::ReviewApproval));
        assert!(decision.completed_stages.contains(&WriteConfirmationStage::ReviewRecovery));
        assert!(decision
            .completed_stages
            .contains(&WriteConfirmationStage::FinalUserConfirmation));
        assert!(decision.phrase.accepted);
    }

    #[test]
    fn write_confirmation_production_phrase_is_rejected() {
        let preflight = sample_preflight(true);
        let request = WriteConfirmationRequest::from_preflight(
            &preflight,
            Some(WRITE_CONFIRMATION_PRODUCTION_PHRASE.to_string()),
            "test.write_confirmation",
        );

        let decision = build_write_confirmation_preview(&preflight, request);

        assert!(!decision.fixture_drill_allowed);
        assert!(!decision.production_execution_allowed);
        assert!(!decision.repo_mutation_allowed);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::ProductionPhraseRejected
        }));
        assert!(!decision.phrase.accepted);
    }

    #[test]
    fn write_confirmation_missing_metadata_is_blocked() {
        let preflight = sample_preflight(false);
        let request = WriteConfirmationRequest::from_preflight(
            &preflight,
            Some(WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE.to_string()),
            "test.write_confirmation",
        );

        let decision = build_write_confirmation_preview(&preflight, request);

        assert!(!decision.fixture_drill_allowed);
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingDecisionId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingApprovalTokenId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingAuditSummaryId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingRecoveryPacketId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::PreflightBlocked
        }));
    }
}