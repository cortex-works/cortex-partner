use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    write_approval_issuer::{ApprovalIssuerStatus, build_approval_issuer_state},
    write_approval_validation::ApprovalValidationStatus,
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
    pub validation_chain_status: ApprovalValidationStatus,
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
    let validation_chain_status = match proof_health
        .get("approval_validation_status")
        .and_then(Value::as_str)
    {
        Some("blocked_by_design") | None => ApprovalValidationStatus::BlockedByDesign,
        _ => ApprovalValidationStatus::BlockedByDesign,
    };

    let mut remaining_blockers = vec![
        WriteReadinessBlocker::ExecuteRealDisabled,
        WriteReadinessBlocker::RepoRootExecutionDisabled,
        WriteReadinessBlocker::ApprovalIssuerDraftOnly,
        WriteReadinessBlocker::SigningPolicyNotConfigured,
        WriteReadinessBlocker::ValidationChainBlockedByDesign,
        WriteReadinessBlocker::RecoverySnapshotNotEnabled,
        WriteReadinessBlocker::ProductionAuditLedgerNotEnabled,
        WriteReadinessBlocker::PatchApplicationDesignOnly,
        WriteReadinessBlocker::ExplicitEnablementMissing,
    ];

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
        enablement_allowed: false,
        execute_real_status: execute_real.execute_real_status,
        repo_executor_design_status: repo_executor.design.design_status,
        repo_executor_gate_status: repo_executor.design.status,
        repo_root_execution_enabled: repo_executor.repo_root_execution_enabled,
        repo_root_mutation_allowed: repo_executor.repo_root_mutation_allowed,
        approval_issuer_status: approval_issuer.approval_issuer_status,
        signing_policy_status: signing.signing_policy_status,
        validation_chain_status,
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
        write_execute_real::ExecuteRealStatus,
        write_patch_application::PatchApplicationStatus,
        write_production_audit_ledger::ProductionAuditLedgerStatus,
        write_recovery_snapshot::RecoverySnapshotStatus,
        write_repo_executor::{RepoExecutorDesignStatus, RepoExecutorGateStatus},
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

        assert_eq!(decision.write_readiness_status, WriteReadinessStatus::NotReady);
        assert!(!decision.enablement_allowed);
        assert_eq!(decision.execute_real_status, ExecuteRealStatus::Disabled);
        assert_eq!(decision.repo_executor_design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(
            decision.repo_executor_gate_status,
            RepoExecutorGateStatus::DisabledByDefault
        );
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
        assert!(decision
            .remaining_blockers
            .contains(&WriteReadinessBlocker::PatchApplicationDesignOnly));
        assert!(!decision
            .remaining_blockers
            .contains(&WriteReadinessBlocker::ProofHealthUnavailable));
        assert_eq!(
            decision.next_required_human_decision,
            WriteReadinessHumanDecision::ApproveNextArchitectureBatchOrStop
        );
    }

    #[test]
    fn write_readiness_decision_marks_missing_proof_health() {
        let decision = build_write_readiness_decision(&json!({}));

        assert_eq!(decision.proof_health_status, "missing");
        assert!(decision
            .remaining_blockers
            .contains(&WriteReadinessBlocker::ProofHealthUnavailable));
    }
}