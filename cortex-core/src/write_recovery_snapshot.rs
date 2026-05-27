use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoverySnapshotStatus {
    ModeledNotEnabled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoverySnapshotType {
    CleanTreeReference,
    PrePatchFileHashes,
    FileContentSnapshot,
    GitStatusSnapshot,
    AuditCheckpoint,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoverySnapshotBlocker {
    SnapshotCaptureNotEnabled,
    RestoreNotEnabled,
    RepoRootSnapshotNotAllowed,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RecoverySnapshotState {
    pub recovery_snapshot_status: RecoverySnapshotStatus,
    pub snapshot_capture_available: bool,
    pub restore_available: bool,
    pub repo_root_snapshot_allowed: bool,
    pub required_snapshot_types: Vec<RecoverySnapshotType>,
    pub primary_blocker: RecoverySnapshotBlocker,
    pub required_blockers: Vec<RecoverySnapshotBlocker>,
    pub no_snapshot_captured: bool,
    pub target_files_copied: bool,
    pub repo_mutation_detected: bool,
    pub no_restore_performed: bool,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_recovery_snapshot_state() -> RecoverySnapshotState {
    RecoverySnapshotState {
        recovery_snapshot_status: RecoverySnapshotStatus::ModeledNotEnabled,
        snapshot_capture_available: false,
        restore_available: false,
        repo_root_snapshot_allowed: false,
        required_snapshot_types: vec![
            RecoverySnapshotType::CleanTreeReference,
            RecoverySnapshotType::PrePatchFileHashes,
            RecoverySnapshotType::FileContentSnapshot,
            RecoverySnapshotType::GitStatusSnapshot,
            RecoverySnapshotType::AuditCheckpoint,
        ],
        primary_blocker: RecoverySnapshotBlocker::SnapshotCaptureNotEnabled,
        required_blockers: vec![
            RecoverySnapshotBlocker::SnapshotCaptureNotEnabled,
            RecoverySnapshotBlocker::RestoreNotEnabled,
            RecoverySnapshotBlocker::RepoRootSnapshotNotAllowed,
            RecoverySnapshotBlocker::ExplicitEnablementMissing,
        ],
        no_snapshot_captured: true,
        target_files_copied: false,
        repo_mutation_detected: false,
        no_restore_performed: true,
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/install.md".to_string(),
        ],
        next_human_action: "keep repo-root snapshot capture and restore unavailable until snapshot design, restore validation, audit checkpoint policy, and explicit enablement approval are all complete".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RecoverySnapshotBlocker, RecoverySnapshotStatus, RecoverySnapshotType,
        build_recovery_snapshot_state,
    };

    #[test]
    fn recovery_snapshot_state_is_modeled_but_not_enabled() {
        let state = build_recovery_snapshot_state();

        assert_eq!(
            state.recovery_snapshot_status,
            RecoverySnapshotStatus::ModeledNotEnabled
        );
        assert!(!state.snapshot_capture_available);
        assert!(!state.restore_available);
        assert!(!state.repo_root_snapshot_allowed);
        assert_eq!(
            state.primary_blocker,
            RecoverySnapshotBlocker::SnapshotCaptureNotEnabled
        );
        assert!(
            state
                .required_snapshot_types
                .contains(&RecoverySnapshotType::CleanTreeReference)
        );
        assert!(
            state
                .required_snapshot_types
                .contains(&RecoverySnapshotType::AuditCheckpoint)
        );
        assert!(state.no_snapshot_captured);
        assert!(!state.target_files_copied);
        assert!(!state.repo_mutation_detected);
        assert!(state.no_restore_performed);
    }
}
