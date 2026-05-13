use std::io::Read;

use anyhow::{Context, Result};
use cortex_core::write_approval::{
    WriteApprovalIssueDecision, WriteApprovalIssueRequest, WriteApprovalIssuerMode,
    WriteApprovalScope, issue_write_approval_token,
};
use cortex_core::write_executor::WriteExecutionDecision;

use crate::write_audit;

pub fn run_write_approval_issue(
    decision_json: &str,
    scope: WriteApprovalScope,
    ttl_seconds: i64,
    json: bool,
) -> Result<()> {
    let decision_json = read_json_input(decision_json, "write approval issue")?;
    let decision: WriteExecutionDecision = serde_json::from_str(&decision_json)
        .context("write approval issue expects valid write executor decision JSON")?;
    let request = WriteApprovalIssueRequest::from_decision(
        &decision,
        scope,
        ttl_seconds,
        issuer_mode_for_scope(scope),
        "cli.tools.write_approval_issue",
    );
    let issued = issue_write_approval_token(&decision, request);
    write_audit::record_write_approval_issue(&issued)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&issued)?);
    } else {
        print_write_approval_issue(&issued);
    }
    Ok(())
}

fn issuer_mode_for_scope(scope: WriteApprovalScope) -> WriteApprovalIssuerMode {
    match scope {
        WriteApprovalScope::FixtureOnly => WriteApprovalIssuerMode::FixtureOnly,
        WriteApprovalScope::Production => WriteApprovalIssuerMode::ProductionBlocked,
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
            .with_context(|| format!("failed to read JSON from {}", input_path))?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    }
}

fn print_write_approval_issue(issued: &WriteApprovalIssueDecision) {
    println!("=== Write Approval Issue ===");
    println!("plan_id={}", issued.plan_id);
    println!("issued={}", issued.issued);
    println!("scope={:?}", issued.scope);
    println!("issuer_mode={:?}", issued.issuer_mode);
    println!("production_allowed={}", issued.production_allowed);
    println!("fixture_only={}", issued.fixture_only);
    println!(
        "decision_id={}",
        issued.decision_id.as_deref().unwrap_or("none")
    );
    println!(
        "execution_id={}",
        issued.execution_id.as_deref().unwrap_or("none")
    );
    println!(
        "denial_reason={}",
        issued
            .denial_reason
            .map(|reason| format!("{:?}", reason))
            .unwrap_or_else(|| "none".to_string())
    );
    println!(
        "blocked_reason={}",
        issued.blocked_reason.as_deref().unwrap_or("none")
    );
    if let Some(token) = &issued.token {
        println!("token_id={}", token.token_id);
        println!("proof_hash={}", token.proof_hash);
    }
}
