use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    write_approval_issuer::{ApprovalIssuerState, ApprovalIssuerStatus},
    write_operator_approval::{OperatorApprovalCeremony, OperatorApprovalCeremonyStatus},
    write_repo_executor::{
        RepoExecutorPreflightDecision, RepoExecutorPreflightStatus, RepoExecutorRecoveryPlan,
        RepoExecutorRecoveryStatus,
    },
    write_signing_policy::{SigningPolicyState, SigningPolicyStatus},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalValidationStatus {
    BlockedByDesign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalValidationBlocker {
    ExecuteRealDisabled,
    ApprovalIssuerDraftOnly,
    SigningPolicyNotConfigured,
    RecoveryNotEnabled,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ApprovalValidationChain {
    pub validation_status: ApprovalValidationStatus,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub operator_approval_ceremony_status: OperatorApprovalCeremonyStatus,
    pub approval_issuer_status: ApprovalIssuerStatus,
    pub signing_policy_status: SigningPolicyStatus,
    pub recovery_status: RepoExecutorRecoveryStatus,
    pub proof_health_execute_real_status: String,
    pub proof_health_mcp_execute_real_metadata_only: bool,
    pub token_valid: bool,
    pub signature_valid: bool,
    pub production_execution_allowed: bool,
    pub no_token_issued: bool,
    pub no_signature_created: bool,
    pub no_write_performed: bool,
    pub required_blockers: Vec<ApprovalValidationBlocker>,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_approval_validation_chain(
    preflight: &RepoExecutorPreflightDecision,
    ceremony: &OperatorApprovalCeremony,
    issuer: &ApprovalIssuerState,
    signing: &SigningPolicyState,
    recovery: &RepoExecutorRecoveryPlan,
    proof_health: &Value,
) -> ApprovalValidationChain {
    let proof_health_execute_real_status = proof_health
        .get("execute_real_status")
        .and_then(Value::as_str)
        .unwrap_or("missing")
        .to_string();
    let proof_health_mcp_execute_real_metadata_only = proof_health
        .get("mcp_execute_real_metadata_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    ApprovalValidationChain {
        validation_status: ApprovalValidationStatus::BlockedByDesign,
        preflight_status: preflight.preflight_status,
        operator_approval_ceremony_status: ceremony.operator_approval_ceremony_status,
        approval_issuer_status: issuer.approval_issuer_status,
        signing_policy_status: signing.signing_policy_status,
        recovery_status: recovery.recovery_status,
        proof_health_execute_real_status,
        proof_health_mcp_execute_real_metadata_only,
        token_valid: false,
        signature_valid: false,
        production_execution_allowed: false,
        no_token_issued: ceremony.no_token_issued && issuer.no_token_issued,
        no_signature_created: ceremony.no_signature_created
            && issuer.no_signature_created
            && signing.no_signature_created,
        no_write_performed: preflight.no_mutation_performed
            && ceremony.no_write_performed
            && issuer.no_write_performed
            && signing.no_write_performed
            && !recovery.mutates_repo,
        required_blockers: vec![
            ApprovalValidationBlocker::ExecuteRealDisabled,
            ApprovalValidationBlocker::ApprovalIssuerDraftOnly,
            ApprovalValidationBlocker::SigningPolicyNotConfigured,
            ApprovalValidationBlocker::RecoveryNotEnabled,
            ApprovalValidationBlocker::ExplicitEnablementMissing,
        ],
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/mcp-server-setup.md".to_string(),
        ],
        next_human_action: "keep approval validation blocked until production approval issuance, signing policy configuration, recovery enablement, and explicit write enablement approval are all available".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{
        write_approval_issuer::build_approval_issuer_state,
        write_approval_validation::{
            ApprovalValidationBlocker, ApprovalValidationStatus, build_approval_validation_chain,
        },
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
    fn approval_validation_chain_stays_blocked_by_design() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.approval_validation".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "approval validation chain".to_string(),
                proposed_text: Some("hello from validation\n".to_string()),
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

        let chain = build_approval_validation_chain(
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
        assert!(
            chain
                .required_blockers
                .contains(&ApprovalValidationBlocker::SigningPolicyNotConfigured)
        );
    }
}
