use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValidationChainStatus {
    BlockedByDesign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValidationChainCheck {
    CleanWorktree,
    TargetPathPolicy,
    TrackedFilePolicy,
    SecretScan,
    BinaryFileBlock,
    SymlinkBlock,
    PatchSizeLimit,
    LineCountLimit,
    ApprovalTokenPresent,
    SigningPolicyConfigured,
    RecoverySnapshotAvailable,
    ProductionAuditLedgerAvailable,
    DryRunPlanMatchesPatch,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ValidationChainBlocker {
    ValidationExecutionBlockedByDesign,
    ApprovalTokenMissing,
    SigningPolicyNotConfigured,
    RecoverySnapshotNotAvailable,
    ProductionAuditLedgerNotAvailable,
    DryRunPlanPatchBindingUnavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ValidationChainState {
    pub validation_chain_status: ValidationChainStatus,
    pub validation_passed: bool,
    pub required_checks: Vec<ValidationChainCheck>,
    pub primary_blocker: ValidationChainBlocker,
    pub required_blockers: Vec<ValidationChainBlocker>,
    pub repo_mutation_detected: bool,
    pub no_write_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_validation_chain_state() -> ValidationChainState {
    ValidationChainState {
        validation_chain_status: ValidationChainStatus::BlockedByDesign,
        validation_passed: false,
        required_checks: vec![
            ValidationChainCheck::CleanWorktree,
            ValidationChainCheck::TargetPathPolicy,
            ValidationChainCheck::TrackedFilePolicy,
            ValidationChainCheck::SecretScan,
            ValidationChainCheck::BinaryFileBlock,
            ValidationChainCheck::SymlinkBlock,
            ValidationChainCheck::PatchSizeLimit,
            ValidationChainCheck::LineCountLimit,
            ValidationChainCheck::ApprovalTokenPresent,
            ValidationChainCheck::SigningPolicyConfigured,
            ValidationChainCheck::RecoverySnapshotAvailable,
            ValidationChainCheck::ProductionAuditLedgerAvailable,
            ValidationChainCheck::DryRunPlanMatchesPatch,
        ],
        primary_blocker: ValidationChainBlocker::ValidationExecutionBlockedByDesign,
        required_blockers: vec![
            ValidationChainBlocker::ValidationExecutionBlockedByDesign,
            ValidationChainBlocker::ApprovalTokenMissing,
            ValidationChainBlocker::SigningPolicyNotConfigured,
            ValidationChainBlocker::RecoverySnapshotNotAvailable,
            ValidationChainBlocker::ProductionAuditLedgerNotAvailable,
            ValidationChainBlocker::DryRunPlanPatchBindingUnavailable,
        ],
        repo_mutation_detected: false,
        no_write_performed: true,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/mcp-server-setup.md".to_string(),
        ],
        next_human_action: "keep validation blocked by design until clean-worktree enforcement, path and tracked-file policy enforcement, secret and binary safety checks, approval token issuance, signing policy configuration, recovery snapshot availability, production audit ledger availability, and dry-run patch binding are all architecture-complete".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ValidationChainBlocker, ValidationChainCheck, ValidationChainStatus,
        build_validation_chain_state,
    };

    #[test]
    fn validation_chain_state_stays_blocked_by_design() {
        let state = build_validation_chain_state();

        assert_eq!(
            state.validation_chain_status,
            ValidationChainStatus::BlockedByDesign
        );
        assert!(!state.validation_passed);
        assert_eq!(
            state.primary_blocker,
            ValidationChainBlocker::ValidationExecutionBlockedByDesign
        );
        assert!(
            state
                .required_checks
                .contains(&ValidationChainCheck::CleanWorktree)
        );
        assert!(
            state
                .required_checks
                .contains(&ValidationChainCheck::DryRunPlanMatchesPatch)
        );
        assert!(
            state
                .required_blockers
                .contains(&ValidationChainBlocker::ApprovalTokenMissing)
        );
        assert!(!state.repo_mutation_detected);
        assert!(state.no_write_performed);
    }
}
