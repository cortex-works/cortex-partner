use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    write_approval_issuer::{ApprovalIssuerStatus, build_approval_issuer_state},
    write_execute_real::{ExecuteRealStatus, build_write_execute_real_state},
    write_explicit_enablement::{ExplicitEnablementStatus, build_explicit_enablement_state},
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
pub enum WriteReadinessStatus {
    NotReady,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteReadinessBlocker {
    ExecuteRealDisabled,
    RepoRootExecutionDisabled,
    ApprovalIssuerDraftOnly,
    SigningPolicyNotConfigured,
    ValidationChainBlockedByDesign,
    RecoverySnapshotNotEnabled,
    ProductionAuditLedgerNotEnabled,
    PatchApplicationDesignOnly,
    ExplicitEnablementMissing,
    ProofHealthUnavailable,
    ProofHealthWriteToolsEnabled,
    ProofHealthMcpExecutableWriteToolsEnabled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteReadinessHumanDecision {
    ApproveNextArchitectureBatchOrStop,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteReadinessDecision {
    pub write_readiness_status: WriteReadinessStatus,
    pub enablement_allowed: bool,
    pub execute_real_status: ExecuteRealStatus,
    pub repo_executor_design_status: RepoExecutorDesignStatus,
    pub repo_executor_gate_status: RepoExecutorGateStatus,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub approval_issuer_status: ApprovalIssuerStatus,
    pub signing_policy_status: SigningPolicyStatus,
    pub validation_chain_status: ValidationChainStatus,
    pub explicit_enablement_status: ExplicitEnablementStatus,
    pub execute_real_allowed: bool,
    pub repo_root_execution_allowed: bool,
    pub recovery_snapshot_status: RecoverySnapshotStatus,
    pub production_audit_ledger_status: ProductionAuditLedgerStatus,
    pub patch_application_status: PatchApplicationStatus,
    pub proof_health_status: String,
    pub proof_health_write_tools_enabled: bool,
    pub proof_health_mcp_executable_write_tools: bool,
    pub remaining_blockers: Vec<WriteReadinessBlocker>,
    pub next_required_human_decision: WriteReadinessHumanDecision,
    pub docs_references: Vec<String>,
}

pub fn build_write_readiness_decision(proof_health: &Value) -> WriteReadinessDecision {
    let execute_real = build_write_execute_real_state();
    let repo_executor = build_repo_executor_status();
    let approval_issuer = build_approval_issuer_state();
    let signing = build_signing_policy_state();
    let validation_chain = build_validation_chain_state();
    let explicit_enablement = build_explicit_enablement_state();
    let recovery_snapshot = build_recovery_snapshot_state();
    let production_audit = build_production_audit_ledger_state();
    let patch_application = build_patch_application_state();

    let proof_health_status = proof_health
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("missing")
        .to_string();
    let proof_health_write_tools_enabled = proof_health
        .get("write_tools_enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let proof_health_mcp_executable_write_tools = proof_health
        .get("mcp_executable_write_tools")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut remaining_blockers = Vec::new();

    if execute_real.execute_real_status == ExecuteRealStatus::Disabled {
        remaining_blockers.push(WriteReadinessBlocker::ExecuteRealDisabled);
    }
    if !repo_executor.repo_root_execution_enabled {
        remaining_blockers.push(WriteReadinessBlocker::RepoRootExecutionDisabled);
    }
    if approval_issuer.approval_issuer_status == ApprovalIssuerStatus::DraftOnly {
        remaining_blockers.push(WriteReadinessBlocker::ApprovalIssuerDraftOnly);
    }
    if signing.signing_policy_status == SigningPolicyStatus::ModeledNotConfigured {
        remaining_blockers.push(WriteReadinessBlocker::SigningPolicyNotConfigured);
    }
    if validation_chain.validation_chain_status == ValidationChainStatus::BlockedByDesign {
        remaining_blockers.push(WriteReadinessBlocker::ValidationChainBlockedByDesign);
    }
    if recovery_snapshot.recovery_snapshot_status == RecoverySnapshotStatus::ModeledNotEnabled {
        remaining_blockers.push(WriteReadinessBlocker::RecoverySnapshotNotEnabled);
    }
    if production_audit.production_audit_ledger_status
        == ProductionAuditLedgerStatus::ModeledNotEnabled
    {
        remaining_blockers.push(WriteReadinessBlocker::ProductionAuditLedgerNotEnabled);
    }
    if patch_application.patch_application_status == PatchApplicationStatus::DesignOnly {
        remaining_blockers.push(WriteReadinessBlocker::PatchApplicationDesignOnly);
    }
    if explicit_enablement.explicit_enablement_status == ExplicitEnablementStatus::Missing {
        remaining_blockers.push(WriteReadinessBlocker::ExplicitEnablementMissing);
    }

    if proof_health_status != "pass" {
        remaining_blockers.push(WriteReadinessBlocker::ProofHealthUnavailable);
    }
    if proof_health_write_tools_enabled {
        remaining_blockers.push(WriteReadinessBlocker::ProofHealthWriteToolsEnabled);
    }
    if proof_health_mcp_executable_write_tools {
        remaining_blockers.push(WriteReadinessBlocker::ProofHealthMcpExecutableWriteToolsEnabled);
    }

    WriteReadinessDecision {
        write_readiness_status: WriteReadinessStatus::NotReady,
        enablement_allowed: explicit_enablement.enablement_allowed,
        execute_real_status: execute_real.execute_real_status,
        repo_executor_design_status: repo_executor.design.design_status,
        repo_executor_gate_status: repo_executor.design.status,
        repo_root_execution_enabled: repo_executor.repo_root_execution_enabled,
        repo_root_mutation_allowed: repo_executor.repo_root_mutation_allowed,
        approval_issuer_status: approval_issuer.approval_issuer_status,
        signing_policy_status: signing.signing_policy_status,
        validation_chain_status: validation_chain.validation_chain_status,
        explicit_enablement_status: explicit_enablement.explicit_enablement_status,
        execute_real_allowed: explicit_enablement.execute_real_allowed,
        repo_root_execution_allowed: explicit_enablement.repo_root_execution_allowed,
        recovery_snapshot_status: recovery_snapshot.recovery_snapshot_status,
        production_audit_ledger_status: production_audit.production_audit_ledger_status,
        patch_application_status: patch_application.patch_application_status,
        proof_health_status,
        proof_health_write_tools_enabled,
        proof_health_mcp_executable_write_tools,
        remaining_blockers,
        next_required_human_decision:
            WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/beta-batch-h-repo-executor-gate-closure.md".to_string(),
            "docs/beta-batch-j-approval-signing-closure.md".to_string(),
            "docs/beta-batch-o-signing-policy-closure.md".to_string(),
            "docs/beta-batch-p-validation-chain-closure.md".to_string(),
            "docs/beta-batch-q-explicit-enablement-closure.md".to_string(),
            "docs/beta-batch-k-recovery-model-closure.md".to_string(),
            "docs/beta-batch-l-production-audit-closure.md".to_string(),
            "docs/beta-batch-m-patch-application-closure.md".to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        WriteReadinessBlocker, WriteReadinessHumanDecision, WriteReadinessStatus,
        build_write_readiness_decision,
    };
    use crate::{
        write_approval_issuer::ApprovalIssuerStatus,
        write_execute_real::ExecuteRealStatus,
        write_explicit_enablement::ExplicitEnablementStatus,
        write_patch_application::PatchApplicationStatus,
        write_production_audit_ledger::ProductionAuditLedgerStatus,
        write_recovery_snapshot::RecoverySnapshotStatus,
        write_repo_executor::{RepoExecutorDesignStatus, RepoExecutorGateStatus},
        write_signing_policy::SigningPolicyStatus,
        write_validation_chain::ValidationChainStatus,
    };

    #[test]
    fn write_readiness_decision_stays_not_ready() {
        let proof_health = json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
            "approval_validation_status": "blocked_by_design"
        });

        let decision = build_write_readiness_decision(&proof_health);

        assert_eq!(
            decision.write_readiness_status,
            WriteReadinessStatus::NotReady
        );
        assert!(!decision.enablement_allowed);
        assert_eq!(decision.execute_real_status, ExecuteRealStatus::Disabled);
        assert_eq!(
            decision.repo_executor_design_status,
            RepoExecutorDesignStatus::Ready
        );
        assert_eq!(
            decision.repo_executor_gate_status,
            RepoExecutorGateStatus::DisabledByDefault
        );
        assert_eq!(
            decision.approval_issuer_status,
            ApprovalIssuerStatus::DraftOnly
        );
        assert_eq!(
            decision.signing_policy_status,
            SigningPolicyStatus::ModeledNotConfigured
        );
        assert_eq!(
            decision.validation_chain_status,
            ValidationChainStatus::BlockedByDesign
        );
        assert_eq!(
            decision.explicit_enablement_status,
            ExplicitEnablementStatus::Missing
        );
        assert!(!decision.execute_real_allowed);
        assert!(!decision.repo_root_execution_allowed);
        assert_eq!(
            decision.recovery_snapshot_status,
            RecoverySnapshotStatus::ModeledNotEnabled
        );
        assert_eq!(
            decision.production_audit_ledger_status,
            ProductionAuditLedgerStatus::ModeledNotEnabled
        );
        assert_eq!(
            decision.patch_application_status,
            PatchApplicationStatus::DesignOnly
        );
        assert_eq!(decision.proof_health_status, "pass");
        assert!(
            decision
                .remaining_blockers
                .contains(&WriteReadinessBlocker::PatchApplicationDesignOnly)
        );
        assert!(
            decision
                .remaining_blockers
                .contains(&WriteReadinessBlocker::ExplicitEnablementMissing)
        );
        assert!(
            !decision
                .remaining_blockers
                .contains(&WriteReadinessBlocker::ProofHealthUnavailable)
        );
        assert_eq!(
            decision.next_required_human_decision,
            WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop
        );
    }

    #[test]
    fn write_readiness_decision_marks_missing_proof_health() {
        let decision = build_write_readiness_decision(&json!({}));

        assert_eq!(decision.proof_health_status, "missing");
        assert!(
            decision
                .remaining_blockers
                .contains(&WriteReadinessBlocker::ProofHealthUnavailable)
        );
    }
}
