use std::io::Read;

use anyhow::Result;
use cortex_core::{
    write_approval_issuer::ApprovalIssuerState,
    write_approval_validation::{ApprovalValidationChain, build_approval_validation_chain},
    write_operator_approval::OperatorApprovalCeremony,
    write_repo_executor::{RepoExecutorPreflightDecision, RepoExecutorRecoveryPlan},
    write_signing_policy::SigningPolicyState,
};
use serde_json::Value;

pub fn run_approval_validation_chain(
    preflight_json: &str,
    ceremony_json: &str,
    issuer_json: &str,
    signing_json: &str,
    recovery_json: &str,
    proof_health_json: &str,
    json: bool,
) -> Result<()> {
    let preflight: RepoExecutorPreflightDecision = serde_json::from_str(&read_json_input(
        preflight_json,
        "approval validation preflight",
    )?)?;
    let ceremony: OperatorApprovalCeremony = serde_json::from_str(&read_json_input(
        ceremony_json,
        "approval validation ceremony",
    )?)?;
    let issuer: ApprovalIssuerState =
        serde_json::from_str(&read_json_input(issuer_json, "approval validation issuer")?)?;
    let signing: SigningPolicyState = serde_json::from_str(&read_json_input(
        signing_json,
        "approval validation signing",
    )?)?;
    let recovery: RepoExecutorRecoveryPlan = serde_json::from_str(&read_json_input(
        recovery_json,
        "approval validation recovery",
    )?)?;
    let proof_health: Value = serde_json::from_str(&read_json_input(
        proof_health_json,
        "approval validation proof health",
    )?)?;

    let chain = build_approval_validation_chain(
        &preflight,
        &ceremony,
        &issuer,
        &signing,
        &recovery,
        &proof_health,
    );

    if json {
        println!("{}", serde_json::to_string_pretty(&chain)?);
    } else {
        print_approval_validation_chain(&chain);
    }

    Ok(())
}

fn read_json_input(input_path: &str, label: &str) -> Result<String> {
    if input_path == "-" {
        let mut input = String::new();
        std::io::stdin().read_to_string(&mut input)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    } else {
        let input = std::fs::read_to_string(input_path)?;
        if input.trim().is_empty() {
            anyhow::bail!("{} requires non-empty JSON input", label);
        }
        Ok(input)
    }
}

fn print_approval_validation_chain(chain: &ApprovalValidationChain) {
    println!("=== Approval Validation Chain ===");
    println!("validation_status={:?}", chain.validation_status);
    println!("preflight_status={:?}", chain.preflight_status);
    println!(
        "operator_approval_ceremony_status={:?}",
        chain.operator_approval_ceremony_status
    );
    println!("approval_issuer_status={:?}", chain.approval_issuer_status);
    println!("signing_policy_status={:?}", chain.signing_policy_status);
    println!("recovery_status={:?}", chain.recovery_status);
    println!(
        "proof_health_execute_real_status={}",
        chain.proof_health_execute_real_status
    );
    println!(
        "proof_health_mcp_execute_real_metadata_only={}",
        chain.proof_health_mcp_execute_real_metadata_only
    );
    println!("token_valid={}", chain.token_valid);
    println!("signature_valid={}", chain.signature_valid);
    println!(
        "production_execution_allowed={}",
        chain.production_execution_allowed
    );
    println!("no_token_issued={}", chain.no_token_issued);
    println!("no_signature_created={}", chain.no_signature_created);
    println!("no_write_performed={}", chain.no_write_performed);
    println!("required_blocker_count={}", chain.required_blockers.len());
    println!("docs_reference_count={}", chain.docs_references.len());
    println!("next_human_action={}", chain.next_human_action);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use cortex_core::{
        write_approval_issuer::build_approval_issuer_state,
        write_approval_validation::ApprovalValidationStatus,
        write_operator_approval::build_operator_approval_ceremony,
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_repo_executor::{
            RepoExecutorOperation, build_repo_executor_preflight, build_repo_executor_recovery_plan,
        },
        write_signing_policy::build_signing_policy_state,
    };

    #[test]
    fn approval_validation_chain_reports_blocked_design_state() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.approval_validation_cli".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "approval validation cli".to_string(),
                proposed_text: Some("hello from cli validation\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let ceremony = build_operator_approval_ceremony(&preflight);
        let issuer = build_approval_issuer_state();
        let signing = build_signing_policy_state();
        let recovery = build_repo_executor_recovery_plan(&preflight);
        let proof_health = json!({
            "execute_real_status": "disabled",
            "mcp_execute_real_metadata_only": true
        });

        let chain = cortex_core::write_approval_validation::build_approval_validation_chain(
            &preflight,
            &ceremony,
            &issuer,
            &signing,
            &recovery,
            &proof_health,
        );

        assert_eq!(
            chain.validation_status,
            ApprovalValidationStatus::BlockedByDesign
        );
        assert!(!chain.token_valid);
        assert!(!chain.signature_valid);
        assert!(!chain.production_execution_allowed);
        assert!(chain.no_token_issued);
        assert!(chain.no_signature_created);
        assert!(chain.no_write_performed);
    }
}
