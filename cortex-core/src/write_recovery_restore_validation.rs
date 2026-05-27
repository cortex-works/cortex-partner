use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    write_recovery_snapshot::{RecoverySnapshotState, RecoverySnapshotStatus},
    write_repo_executor::{
        RepoExecutorPreflightDecision, RepoExecutorPreflightStatus, RepoExecutorRecoveryPlan,
        RepoExecutorRecoveryStatus,
    },
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryRestoreValidationStatus {
    BlockedByDesign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryRestoreValidationBlocker {
    SnapshotCaptureNotEnabled,
    RestoreNotEnabled,
    RepoRootSnapshotNotAllowed,
    RecoveryPlanNotReady,
    ExplicitEnablementMissing,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RecoveryRestoreValidation {
    pub recovery_restore_validation_status: RecoveryRestoreValidationStatus,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub recovery_status: RepoExecutorRecoveryStatus,
    pub recovery_snapshot_status: RecoverySnapshotStatus,
    pub snapshot_capture_available: bool,
    pub restore_available: bool,
    pub repo_root_snapshot_allowed: bool,
    pub recovery_plan_ready: bool,
    pub restore_allowed: bool,
    pub no_restore_performed: bool,
    pub no_write_performed: bool,
    pub required_blockers: Vec<RecoveryRestoreValidationBlocker>,
    pub docs_references: Vec<String>,
    pub next_human_action: String,
}

pub fn build_recovery_restore_validation(
    preflight: &RepoExecutorPreflightDecision,
    recovery_plan: &RepoExecutorRecoveryPlan,
    snapshot_status: &RecoverySnapshotState,
) -> RecoveryRestoreValidation {
    RecoveryRestoreValidation {
        recovery_restore_validation_status: RecoveryRestoreValidationStatus::BlockedByDesign,
        preflight_status: preflight.preflight_status,
        recovery_status: recovery_plan.recovery_status,
        recovery_snapshot_status: snapshot_status.recovery_snapshot_status,
        snapshot_capture_available: snapshot_status.snapshot_capture_available,
        restore_available: snapshot_status.restore_available,
        repo_root_snapshot_allowed: snapshot_status.repo_root_snapshot_allowed,
        recovery_plan_ready: recovery_plan.recovery_ready,
        restore_allowed: false,
        no_restore_performed: snapshot_status.no_restore_performed,
        no_write_performed: preflight.no_mutation_performed
            && !recovery_plan.mutates_repo
            && snapshot_status.no_restore_performed,
        required_blockers: vec![
            RecoveryRestoreValidationBlocker::SnapshotCaptureNotEnabled,
            RecoveryRestoreValidationBlocker::RestoreNotEnabled,
            RecoveryRestoreValidationBlocker::RepoRootSnapshotNotAllowed,
            RecoveryRestoreValidationBlocker::RecoveryPlanNotReady,
            RecoveryRestoreValidationBlocker::ExplicitEnablementMissing,
        ],
        docs_references: vec![
            "docs/write-tool-safety-model.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/troubleshooting.md".to_string(),
        ],
        next_human_action: "keep repo-root restore validation blocked until snapshot capture, restore execution, recovery evidence, and explicit write enablement approval are all implemented and approved".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        write_plan::{
            WritePlanDirtyTreePolicyStatus, WritePlanOperationKind, WritePlanRequest,
            build_dry_run_write_plan,
        },
        write_recovery_restore_validation::{
            RecoveryRestoreValidationBlocker, RecoveryRestoreValidationStatus,
            build_recovery_restore_validation,
        },
        write_recovery_snapshot::build_recovery_snapshot_state,
        write_repo_executor::{
            RepoExecutorOperation, build_repo_executor_preflight, build_repo_executor_recovery_plan,
        },
    };

    #[test]
    fn recovery_restore_validation_stays_blocked_by_design() {
        let repo_root = tempfile::tempdir().unwrap();
        std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
        let plan = build_dry_run_write_plan(
            repo_root.path(),
            WritePlanRequest {
                requested_by: "test.recovery_restore_validation".to_string(),
                operation_kind: WritePlanOperationKind::Replace,
                target_path_display: "README.md".to_string(),
                summary: "recovery restore validation".to_string(),
                proposed_text: Some("candidate\n".to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
            },
        );
        let preflight = build_repo_executor_preflight(
            repo_root.path(),
            &plan,
            RepoExecutorOperation::ReplaceFile,
        );
        let recovery_plan = build_repo_executor_recovery_plan(&preflight);
        let snapshot_status = build_recovery_snapshot_state();

        let validation =
            build_recovery_restore_validation(&preflight, &recovery_plan, &snapshot_status);

        assert_eq!(
            validation.recovery_restore_validation_status,
            RecoveryRestoreValidationStatus::BlockedByDesign
        );
        assert_eq!(validation.preflight_status, preflight.preflight_status);
        assert_eq!(validation.recovery_status, recovery_plan.recovery_status);
        assert_eq!(
            validation.recovery_snapshot_status,
            snapshot_status.recovery_snapshot_status
        );
        assert!(!validation.snapshot_capture_available);
        assert!(!validation.restore_available);
        assert!(!validation.repo_root_snapshot_allowed);
        assert!(!validation.recovery_plan_ready);
        assert!(!validation.restore_allowed);
        assert!(validation.no_restore_performed);
        assert!(validation.no_write_performed);
        assert!(
            validation
                .required_blockers
                .contains(&RecoveryRestoreValidationBlocker::RecoveryPlanNotReady)
        );
    }
}
