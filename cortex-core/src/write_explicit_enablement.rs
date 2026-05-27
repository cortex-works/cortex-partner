use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    write_approval_issuer::{ApprovalIssuerStatus, build_approval_issuer_state},
    write_execute_real::{ExecuteRealStatus, build_write_execute_real_state},
    write_patch_application::{PatchApplicationStatus, build_patch_application_state},
    write_production_audit_ledger::{
        ProductionAuditLedgerStatus, build_production_audit_ledger_state,
    },
    write_recovery_snapshot::{RecoverySnapshotStatus, build_recovery_snapshot_state},
    write_repo_executor::{
        RepoExecutorDesignStatus, RepoExecutorGateStatus, build_repo_executor_status,
    },
    write_signing_policy::{SigningPolicyStatus, build_signing_policy_state},
    write_validation_chain::{ValidationChainStatus, build_validation_chain_state},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExplicitEnablementStatus {
    Missing,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExplicitEnablementPrerequisite {
    ExecuteRealAvailable,
    RepoRootExecutionEnabled,
    ApprovalIssuerProductionReady,
    SigningPolicyConfigured,
    ValidationChainPassing,
    RecoverySnapshotEnabled,
    ProductionAuditLedgerEnabled,
    PatchApplicationEnabled,
    HumanEnablementApprovalRecorded,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExplicitEnablementBlocker {
    ExplicitEnablementMissing,
    ExecuteRealStillDisabled,
    RepoRootExecutionStillDisabled,
    ApprovalIssuerStillDraftOnly,
    SigningPolicyStillNotConfigured,
    ValidationChainStillBlocked,
    RecoverySnapshotStillNotEnabled,
    ProductionAuditLedgerStillNotEnabled,
    PatchApplicationStillDesignOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ExplicitEnablementState {
    pub explicit_enablement_status: ExplicitEnablementStatus,
    pub enablement_allowed: bool,
    pub execute_real_allowed: bool,
    pub repo_root_execution_allowed: bool,
    pub execute_real_status: ExecuteRealStatus,
    pub repo_executor_design_status: RepoExecutorDesignStatus,
    pub repo_executor_gate_status: RepoExecutorGateStatus,
    pub approval_issuer_status: ApprovalIssuerStatus,
    pub signing_policy_status: SigningPolicyStatus,
    pub validation_chain_status: ValidationChainStatus,
    pub recovery_snapshot_status: RecoverySnapshotStatus,
    pub production_audit_ledger_status: ProductionAuditLedgerStatus,
    pub patch_application_status: PatchApplicationStatus,
    pub required_prerequisites: Vec<ExplicitEnablementPrerequisite>,
    pub primary_blocker: ExplicitEnablementBlocker,
    pub required_blockers: Vec<ExplicitEnablementBlocker>,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_explicit_enablement_state() -> ExplicitEnablementState {
    let execute_real = build_write_execute_real_state();
    let repo_executor = build_repo_executor_status();
    let approval_issuer = build_approval_issuer_state();
    let signing_policy = build_signing_policy_state();
    let validation_chain = build_validation_chain_state();
    let recovery_snapshot = build_recovery_snapshot_state();
    let production_audit = build_production_audit_ledger_state();
    let patch_application = build_patch_application_state();

    ExplicitEnablementState {
        explicit_enablement_status: ExplicitEnablementStatus::Missing,
        enablement_allowed: false,
        execute_real_allowed: false,
        repo_root_execution_allowed: false,
        execute_real_status: execute_real.execute_real_status,
        repo_executor_design_status: repo_executor.design.design_status,
        repo_executor_gate_status: repo_executor.design.status,
        approval_issuer_status: approval_issuer.approval_issuer_status,
        signing_policy_status: signing_policy.signing_policy_status,
        validation_chain_status: validation_chain.validation_chain_status,
        recovery_snapshot_status: recovery_snapshot.recovery_snapshot_status,
        production_audit_ledger_status: production_audit.production_audit_ledger_status,
        patch_application_status: patch_application.patch_application_status,
        required_prerequisites: vec![
            ExplicitEnablementPrerequisite::ExecuteRealAvailable,
            ExplicitEnablementPrerequisite::RepoRootExecutionEnabled,
            ExplicitEnablementPrerequisite::ApprovalIssuerProductionReady,
            ExplicitEnablementPrerequisite::SigningPolicyConfigured,
            ExplicitEnablementPrerequisite::ValidationChainPassing,
            ExplicitEnablementPrerequisite::RecoverySnapshotEnabled,
            ExplicitEnablementPrerequisite::ProductionAuditLedgerEnabled,
            ExplicitEnablementPrerequisite::PatchApplicationEnabled,
            ExplicitEnablementPrerequisite::HumanEnablementApprovalRecorded,
        ],
        primary_blocker: ExplicitEnablementBlocker::ExplicitEnablementMissing,
        required_blockers: vec![
            ExplicitEnablementBlocker::ExplicitEnablementMissing,
            ExplicitEnablementBlocker::ExecuteRealStillDisabled,
            ExplicitEnablementBlocker::RepoRootExecutionStillDisabled,
            ExplicitEnablementBlocker::ApprovalIssuerStillDraftOnly,
            ExplicitEnablementBlocker::SigningPolicyStillNotConfigured,
            ExplicitEnablementBlocker::ValidationChainStillBlocked,
            ExplicitEnablementBlocker::RecoverySnapshotStillNotEnabled,
            ExplicitEnablementBlocker::ProductionAuditLedgerStillNotEnabled,
            ExplicitEnablementBlocker::PatchApplicationStillDesignOnly,
        ],
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/configuration.md".to_string(),
        ],
        next_human_action: "keep explicit enablement missing until Execute Real is promoted beyond disabled, repo-root execution is deliberately authorized, approval issuance is production-ready, signing is configured, validation can pass, recovery snapshot support is enabled, production audit readiness is enabled, patch application is enabled, and a human enablement approval is recorded".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ExplicitEnablementBlocker, ExplicitEnablementPrerequisite, ExplicitEnablementStatus,
        build_explicit_enablement_state,
    };
    use crate::{
        write_approval_issuer::ApprovalIssuerStatus,
        write_execute_real::ExecuteRealStatus,
        write_patch_application::PatchApplicationStatus,
        write_production_audit_ledger::ProductionAuditLedgerStatus,
        write_recovery_snapshot::RecoverySnapshotStatus,
        write_repo_executor::{RepoExecutorDesignStatus, RepoExecutorGateStatus},
        write_signing_policy::SigningPolicyStatus,
        write_validation_chain::ValidationChainStatus,
    };

    #[test]
    fn explicit_enablement_state_stays_missing() {
        let state = build_explicit_enablement_state();

        assert_eq!(
            state.explicit_enablement_status,
            ExplicitEnablementStatus::Missing
        );
        assert!(!state.enablement_allowed);
        assert!(!state.execute_real_allowed);
        assert!(!state.repo_root_execution_allowed);
        assert_eq!(state.execute_real_status, ExecuteRealStatus::Disabled);
        assert_eq!(
            state.repo_executor_design_status,
            RepoExecutorDesignStatus::Ready
        );
        assert_eq!(
            state.repo_executor_gate_status,
            RepoExecutorGateStatus::DisabledByDefault
        );
        assert_eq!(
            state.approval_issuer_status,
            ApprovalIssuerStatus::DraftOnly
        );
        assert_eq!(
            state.signing_policy_status,
            SigningPolicyStatus::ModeledNotConfigured
        );
        assert_eq!(
            state.validation_chain_status,
            ValidationChainStatus::BlockedByDesign
        );
        assert_eq!(
            state.recovery_snapshot_status,
            RecoverySnapshotStatus::ModeledNotEnabled
        );
        assert_eq!(
            state.production_audit_ledger_status,
            ProductionAuditLedgerStatus::ModeledNotEnabled
        );
        assert_eq!(
            state.patch_application_status,
            PatchApplicationStatus::DesignOnly
        );
        assert_eq!(
            state.primary_blocker,
            ExplicitEnablementBlocker::ExplicitEnablementMissing
        );
        assert!(
            state
                .required_prerequisites
                .contains(&ExplicitEnablementPrerequisite::HumanEnablementApprovalRecorded)
        );
        assert!(
            state
                .required_blockers
                .contains(&ExplicitEnablementBlocker::ValidationChainStillBlocked)
        );
    }
}
