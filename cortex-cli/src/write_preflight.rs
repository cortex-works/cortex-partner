use std::{io::Read, path::Path};

use anyhow::{Context, Result};
use cortex_core::{
    valve::hash_input,
    write_approval::WriteApprovalIssueDecision,
    write_executor::{WriteExecutionBlockerCode, WriteExecutionDecision},
    write_plan::{WritePlan, WritePlanDirtyTreePolicyStatus, WritePlanPathPolicyStatus},
    write_preflight::{
        WritePreflightDecision, WritePreflightRequest, build_write_preflight_decision,
    },
    write_recovery::WriteRecoveryPacket,
};
use serde::Deserialize;

pub struct WritePreflightPreviewArgs<'a> {
    pub plan_json: Option<&'a str>,
    pub decision_json: Option<&'a str>,
    pub approval_json: Option<&'a str>,
    pub audit_status_json: Option<&'a str>,
    pub recovery_json: Option<&'a str>,
    pub fixture_root: Option<&'a str>,
    pub repo_root: &'a str,
    pub json: bool,
}

pub fn run_write_preflight_preview(args: WritePreflightPreviewArgs<'_>) -> Result<()> {
    let WritePreflightPreviewArgs {
        plan_json,
        decision_json,
        approval_json,
        audit_status_json,
        recovery_json,
        fixture_root,
        repo_root,
        json,
    } = args;

    let fixture_root_path = fixture_root.map(Path::new);
    let mut request = if let Some(plan_json) = plan_json {
        let plan_json = read_json_input(plan_json, "write preflight")?;
        let plan: WritePlan = serde_json::from_str(&plan_json)
            .context("write preflight expects valid write plan JSON")?;
        WritePreflightRequest::from_plan(&plan, fixture_root_path)
    } else {
        let decision_json = read_json_input(
            decision_json.expect("decision_json required when plan_json is missing"),
            "write preflight",
        )?;
        let decision: WriteExecutionDecision = serde_json::from_str(&decision_json)
            .context("write preflight expects valid write executor decision JSON")?;
        WritePreflightRequest::from_decision(
            &decision,
            repo_root,
            dirty_tree_status_from_decision(&decision),
            path_policy_status_from_decision(&decision),
            sandbox_eligible_from_decision(&decision),
            fixture_root_path,
        )
    };

    if let Some(approval_json) = approval_json {
        let approval_json = read_json_input(approval_json, "write preflight approval")?;
        let approval: WriteApprovalIssueDecision = serde_json::from_str(&approval_json)
            .context("write preflight expects valid write approval JSON")?;
        request.decision_id = request
            .decision_id
            .or(approval.decision_id.clone())
            .or(approval.execution_id.clone());
        request.approval_token_id = approval.token.as_ref().map(|token| token.token_id.clone());
        request.approval_fixture_only =
            approval.issued && approval.fixture_only && !approval.production_allowed;
    }

    if let Some(audit_status_json) = audit_status_json {
        let audit_status_json = read_json_input(audit_status_json, "write preflight audit status")?;
        let summary: AuditStatusSummarySnapshot = serde_json::from_str(&audit_status_json)
            .context("write preflight expects valid write audit status JSON")?;
        request.audit_summary_id = Some(write_audit_summary_id(&summary));
        request.audit_fixture_only = !summary.production_event_insert_available;
    }

    if let Some(recovery_json) = recovery_json {
        let recovery_json = read_json_input(recovery_json, "write preflight recovery")?;
        let recovery: WriteRecoveryPacket = serde_json::from_str(&recovery_json)
            .context("write preflight expects valid write recovery packet JSON")?;
        request.decision_id = request.decision_id.or(Some(recovery.execution_id.clone()));
        request.recovery_packet_id = Some(write_recovery_packet_id(&recovery));
        request.recovery_fixture_only =
            !recovery.production_recovery_supported && !recovery.repo_mutation_detected;
    }

    let decision = build_write_preflight_decision(&request);

    if json {
        println!("{}", serde_json::to_string_pretty(&decision)?);
    } else {
        print_write_preflight_decision(&decision);
    }

    Ok(())
}

fn write_audit_summary_id(summary: &AuditStatusSummarySnapshot) -> String {
    hash_input(&format!(
        "write_audit_summary:total={} preview={} fixture={} oldest={:?} newest={:?} production_insert={}",
        summary.total_events,
        summary.preview_event_count,
        summary.fixture_event_count,
        summary.oldest_created_at,
        summary.newest_created_at,
        summary.production_event_insert_available,
    ))
}

#[derive(Debug, Deserialize)]
struct AuditStatusSummarySnapshot {
    total_events: i64,
    preview_event_count: i64,
    fixture_event_count: i64,
    production_event_insert_available: bool,
    oldest_created_at: Option<String>,
    newest_created_at: Option<String>,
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

fn dirty_tree_status_from_decision(
    decision: &WriteExecutionDecision,
) -> WritePlanDirtyTreePolicyStatus {
    if decision
        .blockers
        .iter()
        .any(|blocker| blocker.code == WriteExecutionBlockerCode::DirtyTreeNotClean)
    {
        WritePlanDirtyTreePolicyStatus::Dirty
    } else {
        WritePlanDirtyTreePolicyStatus::Unknown
    }
}

fn path_policy_status_from_decision(
    decision: &WriteExecutionDecision,
) -> WritePlanPathPolicyStatus {
    if decision
        .blockers
        .iter()
        .any(|blocker| blocker.code == WriteExecutionBlockerCode::UnsafePath)
    {
        WritePlanPathPolicyStatus::BlockedInvalidPath
    } else {
        WritePlanPathPolicyStatus::Allowed
    }
}

fn sandbox_eligible_from_decision(decision: &WriteExecutionDecision) -> bool {
    !decision
        .blockers
        .iter()
        .any(|blocker| blocker.code == WriteExecutionBlockerCode::SandboxIneligible)
}

fn print_write_preflight_decision(decision: &WritePreflightDecision) {
    println!("=== Write Preflight Preview ===");
    println!("plan_id={}", decision.plan_id);
    println!(
        "decision_id={}",
        decision.decision_id.as_deref().unwrap_or("none")
    );
    println!("status={:?}", decision.status);
    println!("production_available={}", decision.production_available);
    println!(
        "production_execution_allowed={}",
        decision.production_execution_allowed
    );
    println!("fixture_available={}", decision.fixture_available);
    println!(
        "fixture_execution_allowed={}",
        decision.fixture_execution_allowed
    );
    println!("repo_mutation_allowed={}", decision.repo_mutation_allowed);
    println!("approval_required={}", decision.approval_required);
    println!("audit_required={}", decision.audit_required);
    println!("recovery_required={}", decision.recovery_required);
    println!("blocker_count={}", decision.blockers.len());
    println!(
        "required_confirmation_count={}",
        decision.required_confirmations.len()
    );
    println!(
        "required_recovery_step_count={}",
        decision.required_recovery_steps.len()
    );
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
