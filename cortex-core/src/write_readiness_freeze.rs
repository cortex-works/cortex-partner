use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    write_approval_issuer::ApprovalIssuerStatus,
    write_execute_real::ExecuteRealStatus,
    write_explicit_enablement::ExplicitEnablementStatus,
    write_patch_application::PatchApplicationStatus,
    write_production_audit_ledger::ProductionAuditLedgerStatus,
    write_readiness_decision::{
        WriteReadinessBlocker, WriteReadinessDecision, WriteReadinessStatus,
        build_write_readiness_decision,
    },
    write_recovery_snapshot::RecoverySnapshotStatus,
    write_signing_policy::SigningPolicyStatus,
    write_validation_chain::ValidationChainStatus,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteReadinessFreezeRecommendation {
    StopOrAuthorizeFutureEnablementDesign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteReadinessFreezeHumanDecision {
    Stop,
    ProceedToFutureEnablementDesign,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteReadinessFreezeHumanDecisionOption {
    pub decision: WriteReadinessFreezeHumanDecision,
    pub label: String,
    pub summary: String,
    pub requires_new_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteReadinessFreeze {
    pub write_readiness_status: WriteReadinessStatus,
    pub enablement_allowed: bool,
    pub execute_real_disabled: bool,
    pub repo_root_execution_disabled: bool,
    pub approval_issuer_draft_only: bool,
    pub signing_policy_not_configured: bool,
    pub validation_chain_blocked_by_design: bool,
    pub recovery_snapshot_not_enabled: bool,
    pub production_audit_ledger_not_enabled: bool,
    pub patch_application_design_only: bool,
    pub explicit_enablement_missing: bool,
    pub final_write_decision_required: bool,
    pub future_enablement_requires_new_approval: bool,
    pub proof_health_status: String,
    pub proof_health_write_tools_enabled: bool,
    pub proof_health_mcp_executable_write_tools: bool,
    pub blockers: Vec<WriteReadinessBlocker>,
    pub recommended_next_decision: WriteReadinessFreezeRecommendation,
    pub human_decision_options: Vec<WriteReadinessFreezeHumanDecisionOption>,
}

pub fn build_write_readiness_freeze(proof_health: &Value) -> WriteReadinessFreeze {
    let decision = build_write_readiness_decision(proof_health);
    build_write_readiness_freeze_from_decision(&decision)
}

pub fn build_write_readiness_freeze_from_decision(
    decision: &WriteReadinessDecision,
) -> WriteReadinessFreeze {
    WriteReadinessFreeze {
        write_readiness_status: decision.write_readiness_status,
        enablement_allowed: decision.enablement_allowed,
        execute_real_disabled: decision.execute_real_status == ExecuteRealStatus::Disabled,
        repo_root_execution_disabled: !decision.repo_root_execution_enabled,
        approval_issuer_draft_only: decision.approval_issuer_status
            == ApprovalIssuerStatus::DraftOnly,
        signing_policy_not_configured: decision.signing_policy_status
            == SigningPolicyStatus::ModeledNotConfigured,
        validation_chain_blocked_by_design: decision.validation_chain_status
            == ValidationChainStatus::BlockedByDesign,
        recovery_snapshot_not_enabled: decision.recovery_snapshot_status
            == RecoverySnapshotStatus::ModeledNotEnabled,
        production_audit_ledger_not_enabled: decision.production_audit_ledger_status
            == ProductionAuditLedgerStatus::ModeledNotEnabled,
        patch_application_design_only: decision.patch_application_status
            == PatchApplicationStatus::DesignOnly,
        explicit_enablement_missing: decision.explicit_enablement_status
            == ExplicitEnablementStatus::Missing,
        final_write_decision_required: true,
        future_enablement_requires_new_approval: true,
        proof_health_status: decision.proof_health_status.clone(),
        proof_health_write_tools_enabled: decision.proof_health_write_tools_enabled,
        proof_health_mcp_executable_write_tools: decision.proof_health_mcp_executable_write_tools,
        blockers: decision.remaining_blockers.clone(),
        recommended_next_decision:
            WriteReadinessFreezeRecommendation::StopOrAuthorizeFutureEnablementDesign,
        human_decision_options: vec![
            WriteReadinessFreezeHumanDecisionOption {
                decision: WriteReadinessFreezeHumanDecision::Stop,
                label: "STOP".to_string(),
                summary: "Keep the write system disabled and continue planning only."
                    .to_string(),
                requires_new_approval: false,
            },
            WriteReadinessFreezeHumanDecisionOption {
                decision: WriteReadinessFreezeHumanDecision::ProceedToFutureEnablementDesign,
                label: "PROCEED TO FUTURE ENABLEMENT DESIGN".to_string(),
                summary:
                    "Authorize a future enablement-design-only batch; do not enable writes in this batch."
                        .to_string(),
                requires_new_approval: true,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        WriteReadinessFreezeHumanDecision, WriteReadinessFreezeRecommendation,
        build_write_readiness_freeze,
    };
    use crate::write_readiness_decision::{WriteReadinessBlocker, WriteReadinessStatus};

    #[test]
    fn write_readiness_freeze_reports_frozen_not_ready_state() {
        let freeze = build_write_readiness_freeze(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert_eq!(
            freeze.write_readiness_status,
            WriteReadinessStatus::NotReady
        );
        assert!(!freeze.enablement_allowed);
        assert!(freeze.execute_real_disabled);
        assert!(freeze.repo_root_execution_disabled);
        assert!(freeze.approval_issuer_draft_only);
        assert!(freeze.signing_policy_not_configured);
        assert!(freeze.validation_chain_blocked_by_design);
        assert!(freeze.recovery_snapshot_not_enabled);
        assert!(freeze.production_audit_ledger_not_enabled);
        assert!(freeze.patch_application_design_only);
        assert!(freeze.explicit_enablement_missing);
        assert!(freeze.final_write_decision_required);
        assert!(freeze.future_enablement_requires_new_approval);
        assert_eq!(freeze.proof_health_status, "pass");
        assert!(!freeze.proof_health_write_tools_enabled);
        assert!(!freeze.proof_health_mcp_executable_write_tools);
        assert_eq!(
            freeze.recommended_next_decision,
            WriteReadinessFreezeRecommendation::StopOrAuthorizeFutureEnablementDesign
        );
        assert!(
            freeze
                .blockers
                .contains(&WriteReadinessBlocker::ExplicitEnablementMissing)
        );
    }

    #[test]
    fn write_readiness_freeze_includes_human_decision_options() {
        let freeze = build_write_readiness_freeze(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert_eq!(freeze.human_decision_options.len(), 2);
        assert_eq!(
            freeze.human_decision_options[0].decision,
            WriteReadinessFreezeHumanDecision::Stop
        );
        assert!(!freeze.human_decision_options[0].requires_new_approval);
        assert_eq!(
            freeze.human_decision_options[1].decision,
            WriteReadinessFreezeHumanDecision::ProceedToFutureEnablementDesign
        );
        assert!(freeze.human_decision_options[1].requires_new_approval);
    }
}
