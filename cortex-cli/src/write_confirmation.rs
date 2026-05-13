use std::io::Read;

use anyhow::{Context, Result};
use cortex_core::write_confirmation::{
    WriteConfirmationDecision, WriteConfirmationRequest, build_write_confirmation_preview,
};
use cortex_core::write_preflight::WritePreflightDecision;

pub fn run_write_confirmation_preview(
    preflight_json: &str,
    phrase: Option<String>,
    json: bool,
) -> Result<()> {
    let preflight_json = read_json_input(preflight_json, "write confirmation preview")?;
    let preflight: WritePreflightDecision = serde_json::from_str(&preflight_json)
        .context("write confirmation preview expects valid write preflight JSON")?;
    let request = WriteConfirmationRequest::from_preflight(
        &preflight,
        phrase,
        "cli.tools.write_confirmation_preview",
    );
    let decision = build_write_confirmation_preview(&preflight, request);

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_write_confirmation_decision(&decision);
    }

    Ok(())
}

fn print_write_confirmation_decision(decision: &WriteConfirmationDecision) {
    println!("=== Write Confirmation Preview ===");
    println!("preflight_id={}", decision.preflight_id);
    println!("plan_id={}", decision.plan_id);
    println!(
        "decision_id={}",
        decision.decision_id.as_deref().unwrap_or("none")
    );
    println!(
        "approval_token_id={}",
        decision.approval_token_id.as_deref().unwrap_or("none")
    );
    println!(
        "audit_summary_id={}",
        decision.audit_summary_id.as_deref().unwrap_or("none")
    );
    println!(
        "recovery_packet_id={}",
        decision.recovery_packet_id.as_deref().unwrap_or("none")
    );
    println!("fixture_drill_allowed={}", decision.fixture_drill_allowed);
    println!(
        "production_execution_allowed={}",
        decision.production_execution_allowed
    );
    println!("repo_mutation_allowed={}", decision.repo_mutation_allowed);
    println!("blocker_count={}", decision.blockers.len());
    for blocker in &decision.blockers {
        println!("blocker_code={:?}", blocker.code);
        println!("blocker_message={}", blocker.message);
    }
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
    use tempfile::tempdir;

    use cortex_core::{
        write_confirmation::{
            WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE, WRITE_CONFIRMATION_PRODUCTION_PHRASE,
            WriteConfirmationBlockerCode, WriteConfirmationRequest, WriteConfirmationStage,
            build_write_confirmation_preview,
        },
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_preflight::{WritePreflightRequest, build_write_preflight_decision},
    };

    fn sample_preflight(
        include_metadata: bool,
    ) -> cortex_core::write_preflight::WritePreflightDecision {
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
        assert!(
            decision
                .completed_stages
                .contains(&WriteConfirmationStage::ReviewPlan)
        );
        assert!(
            decision
                .completed_stages
                .contains(&WriteConfirmationStage::ReviewDiff)
        );
        assert!(
            decision
                .completed_stages
                .contains(&WriteConfirmationStage::ReviewApproval)
        );
        assert!(
            decision
                .completed_stages
                .contains(&WriteConfirmationStage::ReviewRecovery)
        );
        assert!(
            decision
                .completed_stages
                .contains(&WriteConfirmationStage::FinalUserConfirmation)
        );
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
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == WriteConfirmationBlockerCode::MissingDecisionId })
        );
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingApprovalTokenId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingAuditSummaryId
        }));
        assert!(decision.blockers.iter().any(|blocker| {
            blocker.code == WriteConfirmationBlockerCode::MissingRecoveryPacketId
        }));
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == WriteConfirmationBlockerCode::PreflightBlocked })
        );
    }
}
