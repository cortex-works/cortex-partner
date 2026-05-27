use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecuteRealStatus {
    Disabled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecuteRealDisabledReason {
    RepoRootExecutorDesignGated,
    ProductionApprovalUnavailable,
    RecoveryNotEnabled,
    AuditLedgerNotProductionReady,
    PolicyReviewRequired,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecuteRealApprovalRequirement {
    OperatorApprovalCeremonyDraft,
    ProductApprovedExecuteRealUx,
    ExplicitEnablementApproval,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecuteRealProofRequirement {
    RepoExecutorPreflightProof,
    RepoExecutorApprovalProof,
    RepoExecutorRecoveryPlanProof,
    RepoExecutorDisabledProof,
    McpRepoExecutorBoundaryProof,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecuteRealRecoveryCapability {
    RepoRootSnapshotCapture,
    RepoRootRestoreRollback,
    DirtyTreeOperatorFlow,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecuteRealState {
    pub execute_real_status: ExecuteRealStatus,
    pub execute_real_available: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub write_tools_enabled: bool,
    pub primary_reason: ExecuteRealDisabledReason,
    pub required_blockers: Vec<ExecuteRealDisabledReason>,
    pub required_approvals: Vec<ExecuteRealApprovalRequirement>,
    pub required_proofs: Vec<ExecuteRealProofRequirement>,
    pub proof_commands: Vec<String>,
    pub required_recovery_capabilities: Vec<ExecuteRealRecoveryCapability>,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
    pub no_action_control: bool,
    pub no_write_performed: bool,
}

pub fn build_write_execute_real_state() -> WriteExecuteRealState {
    WriteExecuteRealState {
        execute_real_status: ExecuteRealStatus::Disabled,
        execute_real_available: false,
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        write_tools_enabled: false,
        primary_reason: ExecuteRealDisabledReason::RepoRootExecutorDesignGated,
        required_blockers: vec![
            ExecuteRealDisabledReason::RepoRootExecutorDesignGated,
            ExecuteRealDisabledReason::ProductionApprovalUnavailable,
            ExecuteRealDisabledReason::RecoveryNotEnabled,
            ExecuteRealDisabledReason::AuditLedgerNotProductionReady,
            ExecuteRealDisabledReason::PolicyReviewRequired,
            ExecuteRealDisabledReason::ExplicitEnablementMissing,
        ],
        required_approvals: vec![
            ExecuteRealApprovalRequirement::OperatorApprovalCeremonyDraft,
            ExecuteRealApprovalRequirement::ProductApprovedExecuteRealUx,
            ExecuteRealApprovalRequirement::ExplicitEnablementApproval,
        ],
        required_proofs: vec![
            ExecuteRealProofRequirement::RepoExecutorPreflightProof,
            ExecuteRealProofRequirement::RepoExecutorApprovalProof,
            ExecuteRealProofRequirement::RepoExecutorRecoveryPlanProof,
            ExecuteRealProofRequirement::RepoExecutorDisabledProof,
            ExecuteRealProofRequirement::McpRepoExecutorBoundaryProof,
        ],
        proof_commands: vec![
            "CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-preflight-proof.sh".to_string(),
            "CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-approval-proof.sh".to_string(),
            "CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-recovery-plan-proof.sh"
                .to_string(),
            "CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-disabled-proof.sh".to_string(),
            "CORTEX_BIN=target/debug/cortex ./scripts/mcp-repo-executor-boundary-proof.sh"
                .to_string(),
        ],
        required_recovery_capabilities: vec![
            ExecuteRealRecoveryCapability::RepoRootSnapshotCapture,
            ExecuteRealRecoveryCapability::RepoRootRestoreRollback,
            ExecuteRealRecoveryCapability::DirtyTreeOperatorFlow,
        ],
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/install.md".to_string(),
        ],
        next_human_action: "keep Execute Real disabled until product-approved UX, production approval signing, repo-root recovery, production audit ledger, reviewed patch application, and explicit enablement approval are all available".to_string(),
        no_action_control: true,
        no_write_performed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ExecuteRealApprovalRequirement, ExecuteRealDisabledReason, ExecuteRealProofRequirement,
        ExecuteRealRecoveryCapability, ExecuteRealStatus, build_write_execute_real_state,
    };

    #[test]
    fn execute_real_state_is_disabled_and_inert() {
        let state = build_write_execute_real_state();

        assert_eq!(state.execute_real_status, ExecuteRealStatus::Disabled);
        assert!(!state.execute_real_available);
        assert!(!state.repo_root_execution_enabled);
        assert!(!state.repo_root_mutation_allowed);
        assert!(!state.write_tools_enabled);
        assert_eq!(
            state.primary_reason,
            ExecuteRealDisabledReason::RepoRootExecutorDesignGated
        );
        assert!(
            state
                .required_blockers
                .contains(&ExecuteRealDisabledReason::ExplicitEnablementMissing)
        );
        assert!(
            state
                .required_approvals
                .contains(&ExecuteRealApprovalRequirement::ProductApprovedExecuteRealUx)
        );
        assert!(
            state
                .required_proofs
                .contains(&ExecuteRealProofRequirement::McpRepoExecutorBoundaryProof)
        );
        assert!(
            state
                .required_recovery_capabilities
                .contains(&ExecuteRealRecoveryCapability::RepoRootRestoreRollback)
        );
        assert!(state.no_action_control);
        assert!(state.no_write_performed);
        assert!(
            state
                .next_human_action
                .contains("keep Execute Real disabled")
        );
    }
}
