use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    valve::hash_input,
    write_execute_real::{ExecuteRealStatus, build_write_execute_real_state},
    write_repo_executor::{RepoExecutorOperation, RepoExecutorPreflightDecision},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperatorApprovalCeremonyStatus {
    DraftOnly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperatorApprovalSignability {
    NotSignable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperatorApprovalExecutability {
    NotExecutable,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct OperatorApprovalReferenceSet {
    pub plan_id: Option<String>,
    pub preflight_id: String,
    pub recovery_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct OperatorApprovalCeremony {
    pub ceremony_id: String,
    pub target_repo_root: String,
    pub operation_type: RepoExecutorOperation,
    pub references: OperatorApprovalReferenceSet,
    pub required_human_checks: Vec<String>,
    pub required_approval_phrase: String,
    pub operator_approval_ceremony_status: OperatorApprovalCeremonyStatus,
    pub signability: OperatorApprovalSignability,
    pub executability: OperatorApprovalExecutability,
    pub execute_real_status: ExecuteRealStatus,
    pub operator_approval_token_issued: bool,
    pub production_signature_available: bool,
    pub execution_enabled: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub write_tools_enabled: bool,
    pub no_token_issued: bool,
    pub no_signature_created: bool,
    pub no_execution_enabled: bool,
    pub no_write_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_operator_approval_ceremony(
    preflight: &RepoExecutorPreflightDecision,
) -> OperatorApprovalCeremony {
    let execute_real = build_write_execute_real_state();
    let preflight_id = hash_input(&format!(
        "repo_root={} target_path={} operation={:?} preflight_status={:?} repo_root_execution_enabled={} repo_root_mutation_allowed={}",
        preflight.repo_root,
        preflight.target_path,
        preflight.operation,
        preflight.preflight_status,
        preflight.repo_root_execution_enabled,
        preflight.repo_root_mutation_allowed,
    ));
    let ceremony_id = hash_input(&format!(
        "operator_approval_ceremony:{}:{}:{:?}",
        preflight.repo_root, preflight_id, preflight.operation
    ));
    let required_approval_phrase = format!(
        "I reviewed operator approval ceremony {} and understand Execute Real remains disabled until explicit enablement is approved.",
        ceremony_id
    );

    OperatorApprovalCeremony {
        ceremony_id,
        target_repo_root: preflight.repo_root.clone(),
        operation_type: preflight.operation,
        references: OperatorApprovalReferenceSet {
            plan_id: None,
            preflight_id,
            recovery_id: None,
        },
        required_human_checks: vec![
            "confirm repo-root executor remains design-gated".to_string(),
            "confirm production approval issuer or signing is not available".to_string(),
            "confirm repo-root recovery remains required and not enabled".to_string(),
            "confirm production audit ledger is not production-ready".to_string(),
            "confirm policy review for real repo-root writes is incomplete".to_string(),
            "confirm explicit enablement approval is still missing".to_string(),
        ],
        required_approval_phrase,
        operator_approval_ceremony_status: OperatorApprovalCeremonyStatus::DraftOnly,
        signability: OperatorApprovalSignability::NotSignable,
        executability: OperatorApprovalExecutability::NotExecutable,
        execute_real_status: execute_real.execute_real_status,
        operator_approval_token_issued: false,
        production_signature_available: false,
        execution_enabled: false,
        repo_root_execution_enabled: execute_real.repo_root_execution_enabled,
        repo_root_mutation_allowed: execute_real.repo_root_mutation_allowed,
        write_tools_enabled: execute_real.write_tools_enabled,
        no_token_issued: true,
        no_signature_created: true,
        no_execution_enabled: true,
        no_write_performed: true,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/install.md".to_string(),
        ],
        next_human_action: "keep the ceremony draft-only until product-approved Execute Real UX, production approval signing, repo-root recovery, production audit ledger, reviewed patch application, and explicit enablement approval are all available".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        write_operator_approval::{
            OperatorApprovalCeremonyStatus, OperatorApprovalExecutability,
            OperatorApprovalSignability, build_operator_approval_ceremony,
        },
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_repo_executor::{RepoExecutorOperation, build_repo_executor_preflight},
    };

    #[test]
    fn operator_approval_ceremony_stays_draft_only() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.operator_approval".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "operator approval ceremony".to_string(),
                proposed_text: Some("hello from ceremony\n".to_string()),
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

        assert_eq!(
            ceremony.operator_approval_ceremony_status,
            OperatorApprovalCeremonyStatus::DraftOnly
        );
        assert_eq!(
            ceremony.signability,
            OperatorApprovalSignability::NotSignable
        );
        assert_eq!(
            ceremony.executability,
            OperatorApprovalExecutability::NotExecutable
        );
        assert!(!ceremony.operator_approval_token_issued);
        assert!(!ceremony.production_signature_available);
        assert!(!ceremony.execution_enabled);
        assert!(!ceremony.repo_root_execution_enabled);
        assert!(!ceremony.repo_root_mutation_allowed);
        assert!(
            ceremony
                .required_approval_phrase
                .contains(&ceremony.ceremony_id)
        );
        assert!(!ceremony.references.preflight_id.is_empty());
        assert!(ceremony.references.plan_id.is_none());
        assert!(ceremony.references.recovery_id.is_none());
    }
}
