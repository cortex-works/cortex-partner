use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProductionAuditLedgerStatus {
    ModeledNotEnabled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProductionAuditLedgerEventKind {
    Preflight,
    ApprovalIssued,
    SignatureCreated,
    ValidationPassed,
    SnapshotCaptured,
    PatchApplied,
    RestorePerformed,
    ExecutionDenied,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProductionAuditLedgerBlocker {
    WritePathNotEnabled,
    TamperEvidencePipelineUnavailable,
    AppendOnlyLedgerUnavailable,
    ExternalExportNotEnabled,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ProductionAuditLedgerState {
    pub production_audit_ledger_status: ProductionAuditLedgerStatus,
    pub production_audit_write_available: bool,
    pub required_event_kinds: Vec<ProductionAuditLedgerEventKind>,
    pub tamper_evidence_required: bool,
    pub append_only_required: bool,
    pub external_export_required: bool,
    pub primary_blocker: ProductionAuditLedgerBlocker,
    pub required_blockers: Vec<ProductionAuditLedgerBlocker>,
    pub no_production_audit_written: bool,
    pub existing_audit_paths_are_non_production: bool,
    pub repo_mutation_detected: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_production_audit_ledger_state() -> ProductionAuditLedgerState {
    ProductionAuditLedgerState {
        production_audit_ledger_status: ProductionAuditLedgerStatus::ModeledNotEnabled,
        production_audit_write_available: false,
        required_event_kinds: vec![
            ProductionAuditLedgerEventKind::Preflight,
            ProductionAuditLedgerEventKind::ApprovalIssued,
            ProductionAuditLedgerEventKind::SignatureCreated,
            ProductionAuditLedgerEventKind::ValidationPassed,
            ProductionAuditLedgerEventKind::SnapshotCaptured,
            ProductionAuditLedgerEventKind::PatchApplied,
            ProductionAuditLedgerEventKind::RestorePerformed,
            ProductionAuditLedgerEventKind::ExecutionDenied,
        ],
        tamper_evidence_required: true,
        append_only_required: true,
        external_export_required: true,
        primary_blocker: ProductionAuditLedgerBlocker::WritePathNotEnabled,
        required_blockers: vec![
            ProductionAuditLedgerBlocker::WritePathNotEnabled,
            ProductionAuditLedgerBlocker::TamperEvidencePipelineUnavailable,
            ProductionAuditLedgerBlocker::AppendOnlyLedgerUnavailable,
            ProductionAuditLedgerBlocker::ExternalExportNotEnabled,
            ProductionAuditLedgerBlocker::ExplicitEnablementMissing,
        ],
        no_production_audit_written: true,
        existing_audit_paths_are_non_production: true,
        repo_mutation_detected: false,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/configuration.md".to_string(),
        ],
        next_human_action: "keep the production audit ledger modeled-only until append-only storage, tamper-evident chaining, external export policy, and explicit enablement approval are all complete".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ProductionAuditLedgerBlocker, ProductionAuditLedgerEventKind, ProductionAuditLedgerStatus,
        build_production_audit_ledger_state,
    };

    #[test]
    fn production_audit_ledger_state_is_modeled_but_not_enabled() {
        let state = build_production_audit_ledger_state();

        assert_eq!(
            state.production_audit_ledger_status,
            ProductionAuditLedgerStatus::ModeledNotEnabled
        );
        assert!(!state.production_audit_write_available);
        assert!(state.tamper_evidence_required);
        assert!(state.append_only_required);
        assert!(state.external_export_required);
        assert_eq!(
            state.primary_blocker,
            ProductionAuditLedgerBlocker::WritePathNotEnabled
        );
        assert!(
            state
                .required_event_kinds
                .contains(&ProductionAuditLedgerEventKind::Preflight)
        );
        assert!(
            state
                .required_event_kinds
                .contains(&ProductionAuditLedgerEventKind::ExecutionDenied)
        );
        assert!(state.no_production_audit_written);
        assert!(state.existing_audit_paths_are_non_production);
        assert!(!state.repo_mutation_detected);
    }
}
