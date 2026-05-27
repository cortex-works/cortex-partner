use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchApplicationStatus {
    DesignOnly,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchFormat {
    UnifiedDiff,
    StructuredFileOps,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchApplicationCheck {
    PathPolicy,
    SecretScan,
    BinaryFileBlock,
    SymlinkBlock,
    SizeLimit,
    LineCountLimit,
    ApprovalValidation,
    RecoverySnapshotAvailable,
    AuditLedgerAvailable,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PatchApplicationBlocker {
    ApplyNotEnabled,
    ReviewNotApproved,
    RecoverySnapshotNotAvailable,
    AuditLedgerNotAvailable,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct PatchApplicationState {
    pub patch_application_status: PatchApplicationStatus,
    pub apply_available: bool,
    pub no_patch_applied: bool,
    pub supported_patch_formats: Vec<PatchFormat>,
    pub required_checks: Vec<PatchApplicationCheck>,
    pub primary_blocker: PatchApplicationBlocker,
    pub required_blockers: Vec<PatchApplicationBlocker>,
    pub repo_mutation_detected: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_patch_application_state() -> PatchApplicationState {
    PatchApplicationState {
        patch_application_status: PatchApplicationStatus::DesignOnly,
        apply_available: false,
        no_patch_applied: true,
        supported_patch_formats: vec![PatchFormat::UnifiedDiff, PatchFormat::StructuredFileOps],
        required_checks: vec![
            PatchApplicationCheck::PathPolicy,
            PatchApplicationCheck::SecretScan,
            PatchApplicationCheck::BinaryFileBlock,
            PatchApplicationCheck::SymlinkBlock,
            PatchApplicationCheck::SizeLimit,
            PatchApplicationCheck::LineCountLimit,
            PatchApplicationCheck::ApprovalValidation,
            PatchApplicationCheck::RecoverySnapshotAvailable,
            PatchApplicationCheck::AuditLedgerAvailable,
        ],
        primary_blocker: PatchApplicationBlocker::ApplyNotEnabled,
        required_blockers: vec![
            PatchApplicationBlocker::ApplyNotEnabled,
            PatchApplicationBlocker::ReviewNotApproved,
            PatchApplicationBlocker::RecoverySnapshotNotAvailable,
            PatchApplicationBlocker::AuditLedgerNotAvailable,
            PatchApplicationBlocker::ExplicitEnablementMissing,
        ],
        repo_mutation_detected: false,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/install.md".to_string(),
        ],
        next_human_action: "keep patch application design-only until format review, approval validation, recovery snapshot support, production audit ledger support, and explicit enablement approval are all complete".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PatchApplicationBlocker, PatchApplicationCheck, PatchApplicationStatus, PatchFormat,
        build_patch_application_state,
    };

    #[test]
    fn patch_application_state_is_design_only() {
        let state = build_patch_application_state();

        assert_eq!(
            state.patch_application_status,
            PatchApplicationStatus::DesignOnly
        );
        assert!(!state.apply_available);
        assert!(state.no_patch_applied);
        assert_eq!(
            state.primary_blocker,
            PatchApplicationBlocker::ApplyNotEnabled
        );
        assert!(
            state
                .supported_patch_formats
                .contains(&PatchFormat::UnifiedDiff)
        );
        assert!(
            state
                .supported_patch_formats
                .contains(&PatchFormat::StructuredFileOps)
        );
        assert!(
            state
                .required_checks
                .contains(&PatchApplicationCheck::PathPolicy)
        );
        assert!(
            state
                .required_checks
                .contains(&PatchApplicationCheck::AuditLedgerAvailable)
        );
        assert!(!state.repo_mutation_detected);
    }
}
