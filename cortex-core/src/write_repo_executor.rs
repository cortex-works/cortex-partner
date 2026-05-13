use std::{
    path::{Path, PathBuf},
    process::Command,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::write_plan::{
    WritePlan, WritePlanDirtyTreePolicyStatus, WritePlanPathPolicyStatus,
    WritePlanSymlinkBoundaryStatus,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorMode {
    RepoRootDesignGate,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorOperation {
    ReplaceFile,
    CreateFile,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorPreviewState {
    Blocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorDesignStatus {
    Ready,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorGateStatus {
    DisabledByDefault,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorPreflightStatus {
    BlockedByDesign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorTrackedStatus {
    Tracked,
    Untracked,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorApprovalScope {
    FixtureOnly,
    RepoRoot,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorApprovalStatus {
    Modeled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorRecoveryStatus {
    RequiredNotEnabled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorAttemptStatus {
    Blocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorBlockerCode {
    RepoRootExecutorDisabled,
    RepoRootExecutorNotEnabled,
    RepoRootMutationBlocked,
    RepoRootNotDetected,
    TargetOutsideRepoRoot,
    UnsafePath,
    SensitivePathBlocked,
    SymlinkEscapeBlocked,
    DirtyTreeNotClean,
    MissingApproval,
    FixtureApprovalInvalid,
    RecoveryPacketRequired,
    AuditLedgerRequired,
    ExplicitProductGateRequired,
    ProductionExecutorNotImplemented,
    McpExecutableToolForbidden,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorBlocker {
    pub code: RepoExecutorBlockerCode,
    pub message: String,
}

impl RepoExecutorBlocker {
    pub fn new(code: RepoExecutorBlockerCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorDesign {
    pub design_status: RepoExecutorDesignStatus,
    pub mode: RepoExecutorMode,
    pub status: RepoExecutorGateStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorPrecondition {
    pub requires_clean_tree: bool,
    pub requires_preflight: bool,
    pub requires_confirmation: bool,
    pub requires_approval_token: bool,
    pub requires_recovery_packet: bool,
    pub requires_audit_ledger: bool,
    pub requires_explicit_product_gate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorPolicy {
    pub execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub dirty_tree_policy: String,
    pub approval_policy: String,
    pub recovery_policy: String,
    pub audit_policy: String,
    pub mcp_executable_tool_allowed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorCapability {
    pub status_command_available: bool,
    pub preflight_preview_available: bool,
    pub approval_preview_available: bool,
    pub recovery_requirements_available: bool,
    pub attempt_preview_available: bool,
    pub mcp_metadata_only: bool,
    pub fixture_executor_available: bool,
    pub production_writes_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorStatus {
    pub design: RepoExecutorDesign,
    pub preconditions: RepoExecutorPrecondition,
    pub policy: RepoExecutorPolicy,
    pub capabilities: RepoExecutorCapability,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub blockers: Vec<RepoExecutorBlocker>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorPreflightDecision {
    pub design: RepoExecutorDesign,
    pub preconditions: RepoExecutorPrecondition,
    pub policy: RepoExecutorPolicy,
    pub capabilities: RepoExecutorCapability,
    pub status: RepoExecutorPreviewState,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub operation: RepoExecutorOperation,
    pub repo_root: String,
    pub repo_root_detected: bool,
    pub target_path: String,
    pub normalized_target_path: Option<String>,
    pub path_policy_status: WritePlanPathPolicyStatus,
    pub target_exists: bool,
    pub git_worktree_status: WritePlanDirtyTreePolicyStatus,
    pub repo_clean: bool,
    pub target_tracked_status: RepoExecutorTrackedStatus,
    pub target_under_repo_root: bool,
    pub target_excluded_or_secret: bool,
    pub symlink_escape_detected: bool,
    pub approval_required: bool,
    pub approval_present: bool,
    pub recovery_required: bool,
    pub recovery_packet_ready: bool,
    pub audit_required: bool,
    pub audit_ledger_ready: bool,
    pub explicit_product_gate_required: bool,
    pub production_executor_implemented: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub no_mutation_performed: bool,
    pub preflight_summary: String,
    pub blockers: Vec<RepoExecutorBlocker>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorApprovalArtifact {
    pub approval_id: Option<String>,
    pub scope: RepoExecutorApprovalScope,
    pub approved: bool,
    pub product_gate_present: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorApprovalDecision {
    pub design: RepoExecutorDesign,
    pub preconditions: RepoExecutorPrecondition,
    pub policy: RepoExecutorPolicy,
    pub capabilities: RepoExecutorCapability,
    pub status: RepoExecutorPreviewState,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub approval_status: RepoExecutorApprovalStatus,
    pub approval_model_ready: bool,
    pub repo_execution_allowed: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub approval_present: bool,
    pub approval_scope: Option<RepoExecutorApprovalScope>,
    pub fixture_approval_detected: bool,
    pub product_gate_present: bool,
    pub production_executor_implemented: bool,
    pub approval_summary: String,
    pub blockers: Vec<RepoExecutorBlocker>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorRecoveryPlan {
    pub design: RepoExecutorDesign,
    pub preconditions: RepoExecutorPrecondition,
    pub policy: RepoExecutorPolicy,
    pub capabilities: RepoExecutorCapability,
    pub status: RepoExecutorPreviewState,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub recovery_status: RepoExecutorRecoveryStatus,
    pub recovery_ready: bool,
    pub fixture_recovery_available: bool,
    pub unsupported_until_product_gate: bool,
    pub creates_file_snapshots: bool,
    pub reads_secret_files: bool,
    pub mutates_repo: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub required_recovery_steps: Vec<String>,
    pub recovery_summary: String,
    pub blockers: Vec<RepoExecutorBlocker>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RepoExecutorAttemptDecision {
    pub design: RepoExecutorDesign,
    pub preconditions: RepoExecutorPrecondition,
    pub policy: RepoExecutorPolicy,
    pub capabilities: RepoExecutorCapability,
    pub status: RepoExecutorAttemptStatus,
    pub preflight_status: RepoExecutorPreflightStatus,
    pub approval_status: Option<RepoExecutorApprovalStatus>,
    pub recovery_status: Option<RepoExecutorRecoveryStatus>,
    pub repo_execution_allowed: bool,
    pub repo_root_execution_enabled: bool,
    pub repo_root_mutation_allowed: bool,
    pub production_execution_enabled: bool,
    pub approval_present: bool,
    pub recovery_present: bool,
    pub recovery_ready: bool,
    pub audit_execution_marked: bool,
    pub no_mutation_performed: bool,
    pub attempt_summary: String,
    pub blockers: Vec<RepoExecutorBlocker>,
}

pub fn build_repo_executor_status() -> RepoExecutorStatus {
    RepoExecutorStatus {
        design: RepoExecutorDesign {
            design_status: RepoExecutorDesignStatus::Ready,
            mode: RepoExecutorMode::RepoRootDesignGate,
            status: RepoExecutorGateStatus::DisabledByDefault,
        },
        preconditions: RepoExecutorPrecondition {
            requires_clean_tree: true,
            requires_preflight: true,
            requires_confirmation: true,
            requires_approval_token: true,
            requires_recovery_packet: true,
            requires_audit_ledger: true,
            requires_explicit_product_gate: true,
        },
        policy: RepoExecutorPolicy {
            execution_enabled: false,
            repo_root_mutation_allowed: false,
            dirty_tree_policy: "clean_tree_required".to_string(),
            approval_policy: "explicit_product_gate_required".to_string(),
            recovery_policy: "required_not_enabled".to_string(),
            audit_policy: "required_local_only".to_string(),
            mcp_executable_tool_allowed: false,
        },
        capabilities: RepoExecutorCapability {
            status_command_available: true,
            preflight_preview_available: true,
            approval_preview_available: true,
            recovery_requirements_available: true,
            attempt_preview_available: true,
            mcp_metadata_only: true,
            fixture_executor_available: true,
            production_writes_available: false,
        },
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        blockers: vec![
            RepoExecutorBlocker::new(
                RepoExecutorBlockerCode::RepoRootExecutorDisabled,
                "repo-root executor remains disabled by default in this batch",
            ),
            RepoExecutorBlocker::new(
                RepoExecutorBlockerCode::RepoRootMutationBlocked,
                "repo-root mutation remains unavailable until a future approved batch",
            ),
            RepoExecutorBlocker::new(
                RepoExecutorBlockerCode::ExplicitProductGateRequired,
                "repo-root execution requires an explicit product gate before any mutation path can exist",
            ),
            RepoExecutorBlocker::new(
                RepoExecutorBlockerCode::ProductionExecutorNotImplemented,
                "production executor is not implemented for repo-root execution",
            ),
            RepoExecutorBlocker::new(
                RepoExecutorBlockerCode::McpExecutableToolForbidden,
                "MCP may expose metadata only and cannot expose executable repo-root write tools",
            ),
        ],
    }
}

pub fn detect_repo_executor_dirty_tree_status(repo_root: &Path) -> WritePlanDirtyTreePolicyStatus {
    let Some(git_root) = detect_git_repo_root(repo_root) else {
        return WritePlanDirtyTreePolicyStatus::Unknown;
    };

    let output = Command::new("git")
        .current_dir(&git_root)
        .args(["status", "--short", "--untracked-files=all"])
        .output();

    match output {
        Ok(result) if result.status.success() => {
            let stdout = String::from_utf8_lossy(&result.stdout);
            if stdout.trim().is_empty() {
                WritePlanDirtyTreePolicyStatus::Clean
            } else {
                WritePlanDirtyTreePolicyStatus::Dirty
            }
        }
        _ => WritePlanDirtyTreePolicyStatus::Unknown,
    }
}

pub fn build_repo_executor_preflight(
    repo_root: &Path,
    plan: &WritePlan,
    operation: RepoExecutorOperation,
) -> RepoExecutorPreflightDecision {
    let base_status = build_repo_executor_status();
    let git_root = detect_git_repo_root(repo_root);
    let git_worktree_status = detect_repo_executor_dirty_tree_status(repo_root);
    let repo_clean = matches!(git_worktree_status, WritePlanDirtyTreePolicyStatus::Clean);
    let normalized_target_path = plan.path_policy.normalized_relative_path.clone();
    let target_tracked_status = normalized_target_path
        .as_deref()
        .map(|target| detect_target_tracking(git_root.as_deref().unwrap_or(repo_root), target))
        .unwrap_or(RepoExecutorTrackedStatus::Unknown);
    let target_under_repo_root = target_under_repo_root(&plan.path_policy.status);
    let target_excluded_or_secret = matches!(
        plan.path_policy.status,
        WritePlanPathPolicyStatus::BlockedSensitivePath
            | WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath
    );
    let symlink_escape_detected = matches!(
        plan.path_policy.symlink_boundary_status,
        WritePlanSymlinkBoundaryStatus::EscapesProjectRoot
    );
    let repo_root_display = git_root.as_ref().map_or_else(
        || repo_root.display().to_string(),
        |path| path.display().to_string(),
    );
    let mut blockers = base_status.blockers.clone();

    if git_root.is_none() {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::RepoRootNotDetected,
            "repo-root executor preflight requires a detected git repository root",
        ));
    }

    if !target_under_repo_root {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::TargetOutsideRepoRoot,
            "repo-root executor preflight accepts only targets that remain under the repo root",
        ));
    } else if target_excluded_or_secret {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::SensitivePathBlocked,
            "repo-root executor preflight blocks excluded and secret-like target paths",
        ));
    } else if !matches!(plan.path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::UnsafePath,
            "repo-root executor preflight accepts only safe project-relative target paths",
        ));
    }

    if symlink_escape_detected {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::SymlinkEscapeBlocked,
            "repo-root executor preflight blocks symlink traversal outside the repository root",
        ));
    }

    if matches!(git_worktree_status, WritePlanDirtyTreePolicyStatus::Dirty) {
        blockers.push(RepoExecutorBlocker::new(
            RepoExecutorBlockerCode::DirtyTreeNotClean,
            "repo-root executor preflight requires a clean git worktree before any future enablement",
        ));
    }

    blockers.push(RepoExecutorBlocker::new(
        RepoExecutorBlockerCode::MissingApproval,
        "repo-root executor preflight remains blocked until an explicit repo-root approval model is satisfied",
    ));
    blockers.push(RepoExecutorBlocker::new(
        RepoExecutorBlockerCode::RecoveryPacketRequired,
        "repo-root executor preflight requires a recovery packet design before any mutation path can exist",
    ));
    blockers.push(RepoExecutorBlocker::new(
        RepoExecutorBlockerCode::AuditLedgerRequired,
        "repo-root executor preflight requires an audit ledger design before any mutation path can exist",
    ));

    RepoExecutorPreflightDecision {
        design: base_status.design,
        preconditions: base_status.preconditions,
        policy: base_status.policy,
        capabilities: base_status.capabilities,
        status: RepoExecutorPreviewState::Blocked,
        preflight_status: RepoExecutorPreflightStatus::BlockedByDesign,
        operation,
        repo_root: repo_root_display,
        repo_root_detected: git_root.is_some(),
        target_path: plan.operations[0].target_path_display.clone(),
        normalized_target_path,
        path_policy_status: plan.path_policy.status.clone(),
        target_exists: plan.path_policy.target_exists,
        git_worktree_status,
        repo_clean,
        target_tracked_status,
        target_under_repo_root,
        target_excluded_or_secret,
        symlink_escape_detected,
        approval_required: true,
        approval_present: false,
        recovery_required: true,
        recovery_packet_ready: false,
        audit_required: true,
        audit_ledger_ready: false,
        explicit_product_gate_required: true,
        production_executor_implemented: false,
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        no_mutation_performed: true,
        preflight_summary:
            "blocked_by_design: repo-root executor remains design-gated and cannot mutate files"
                .to_string(),
        blockers,
    }
}

pub fn build_repo_executor_approval_decision(
    preflight: &RepoExecutorPreflightDecision,
    approval: Option<&RepoExecutorApprovalArtifact>,
) -> RepoExecutorApprovalDecision {
    let base_status = build_repo_executor_status();
    let mut capabilities = base_status.capabilities;
    capabilities.approval_preview_available = true;

    let mut blockers = base_status.blockers.clone();
    carry_preflight_blockers(&mut blockers, preflight);

    let approval_present = approval.is_some_and(|candidate| candidate.approved);
    let approval_scope = approval.map(|candidate| candidate.scope);
    let fixture_approval_detected =
        matches!(approval_scope, Some(RepoExecutorApprovalScope::FixtureOnly));
    let product_gate_present = approval.is_some_and(|candidate| candidate.product_gate_present);

    if !approval_present {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::MissingApproval,
            "repo-root executor approval preview requires an approval artifact before execution could ever be considered",
        );
    }

    if fixture_approval_detected {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::FixtureApprovalInvalid,
            "fixture-only approval artifacts cannot authorize repo-root execution",
        );
    }

    if matches!(approval_scope, Some(RepoExecutorApprovalScope::RepoRoot)) && !product_gate_present
    {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::ExplicitProductGateRequired,
            "repo-root approval artifacts still require an explicit product gate before any execution path can exist",
        );
    }

    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::RepoRootExecutorNotEnabled,
        "repo-root executor remains design-gated and is not enabled for execution",
    );
    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::ProductionExecutorNotImplemented,
        "production executor is still not implemented for repo-root execution",
    );

    RepoExecutorApprovalDecision {
        design: base_status.design,
        preconditions: base_status.preconditions,
        policy: base_status.policy,
        capabilities,
        status: RepoExecutorPreviewState::Blocked,
        preflight_status: preflight.preflight_status,
        approval_status: RepoExecutorApprovalStatus::Modeled,
        approval_model_ready: true,
        repo_execution_allowed: false,
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        approval_present,
        approval_scope,
        fixture_approval_detected,
        product_gate_present,
        production_executor_implemented: false,
        approval_summary:
            "modeled_only: repo-root approval is previewable but cannot enable execution in this batch"
                .to_string(),
        blockers,
    }
}

pub fn build_repo_executor_recovery_plan(
    preflight: &RepoExecutorPreflightDecision,
) -> RepoExecutorRecoveryPlan {
    let base_status = build_repo_executor_status();
    let mut capabilities = base_status.capabilities;
    capabilities.recovery_requirements_available = true;

    let mut blockers = base_status.blockers.clone();
    carry_preflight_blockers(&mut blockers, preflight);
    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::RecoveryPacketRequired,
        "repo-root execution requires a recovery plan design before any mutation path can exist",
    );
    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::RepoRootExecutorNotEnabled,
        "repo-root executor remains design-gated and is not enabled for execution",
    );
    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::ProductionExecutorNotImplemented,
        "production executor is still not implemented for repo-root execution",
    );

    RepoExecutorRecoveryPlan {
        design: base_status.design,
        preconditions: base_status.preconditions,
        policy: base_status.policy,
        capabilities,
        status: RepoExecutorPreviewState::Blocked,
        preflight_status: preflight.preflight_status,
        recovery_status: RepoExecutorRecoveryStatus::RequiredNotEnabled,
        recovery_ready: false,
        fixture_recovery_available: true,
        unsupported_until_product_gate: true,
        creates_file_snapshots: false,
        reads_secret_files: false,
        mutates_repo: false,
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        required_recovery_steps: vec![
            "Capture a reviewed repo-root snapshot design before any future execution batch.".to_string(),
            "Define secret-safe snapshot filtering so excluded and sensitive files are never read into recovery material.".to_string(),
            "Require audit ledger correlation between proposed mutation, approval artifact, and rollback strategy.".to_string(),
            "Require product-approved repo-root executor UX and policy review before any recovery step can become executable.".to_string(),
        ],
        recovery_summary:
            "required_not_enabled: repo-root recovery is modeled as required metadata only and cannot run in this batch"
                .to_string(),
        blockers,
    }
}

pub fn build_repo_executor_attempt_decision(
    preflight: &RepoExecutorPreflightDecision,
    approval: Option<&RepoExecutorApprovalArtifact>,
    recovery: Option<&RepoExecutorRecoveryPlan>,
) -> RepoExecutorAttemptDecision {
    let base_status = build_repo_executor_status();
    let mut capabilities = base_status.capabilities;
    capabilities.attempt_preview_available = true;

    let mut blockers = base_status.blockers.clone();
    carry_preflight_blockers(&mut blockers, preflight);

    let approval_present = approval.is_some_and(|candidate| candidate.approved);
    let recovery_present = recovery.is_some();
    let recovery_ready = recovery.is_some_and(|plan| plan.recovery_ready);

    if !approval_present {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::MissingApproval,
            "repo-root executor attempt requires a repo-root approval artifact before execution could ever be considered",
        );
    }

    if matches!(
        approval.map(|candidate| candidate.scope),
        Some(RepoExecutorApprovalScope::FixtureOnly)
    ) {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::FixtureApprovalInvalid,
            "fixture-only approval artifacts cannot authorize repo-root execution",
        );
    }

    if matches!(
        approval.map(|candidate| candidate.scope),
        Some(RepoExecutorApprovalScope::RepoRoot)
    ) && !approval.is_some_and(|candidate| candidate.product_gate_present)
    {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::ExplicitProductGateRequired,
            "repo-root approval artifacts still require an explicit product gate before any execution path can exist",
        );
    }

    if !recovery_ready {
        ensure_blocker(
            &mut blockers,
            RepoExecutorBlockerCode::RecoveryPacketRequired,
            "repo-root executor attempt requires a recovery plan, and repo-root recovery is still not enabled",
        );
    }

    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::RepoRootExecutorNotEnabled,
        "repo-root executor remains design-gated and is not enabled for execution",
    );
    ensure_blocker(
        &mut blockers,
        RepoExecutorBlockerCode::ProductionExecutorNotImplemented,
        "production executor is still not implemented for repo-root execution",
    );

    RepoExecutorAttemptDecision {
        design: base_status.design,
        preconditions: base_status.preconditions,
        policy: base_status.policy,
        capabilities,
        status: RepoExecutorAttemptStatus::Blocked,
        preflight_status: preflight.preflight_status,
        approval_status: approval.map(|_| RepoExecutorApprovalStatus::Modeled),
        recovery_status: recovery.map(|_| RepoExecutorRecoveryStatus::RequiredNotEnabled),
        repo_execution_allowed: false,
        repo_root_execution_enabled: false,
        repo_root_mutation_allowed: false,
        production_execution_enabled: false,
        approval_present,
        recovery_present,
        recovery_ready,
        audit_execution_marked: false,
        no_mutation_performed: true,
        attempt_summary:
            "blocked: repo-root executor attempt is design-gated only and cannot mutate files"
                .to_string(),
        blockers,
    }
}

fn detect_git_repo_root(repo_root: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .current_dir(repo_root)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let root = stdout.trim();
    if root.is_empty() {
        None
    } else {
        Some(PathBuf::from(root))
    }
}

fn detect_target_tracking(repo_root: &Path, normalized_target: &str) -> RepoExecutorTrackedStatus {
    let output = Command::new("git")
        .current_dir(repo_root)
        .args(["ls-files", "--error-unmatch", "--", normalized_target])
        .output();

    match output {
        Ok(result) if result.status.success() => RepoExecutorTrackedStatus::Tracked,
        Ok(_) => RepoExecutorTrackedStatus::Untracked,
        Err(_) => RepoExecutorTrackedStatus::Unknown,
    }
}

fn ensure_blocker(
    blockers: &mut Vec<RepoExecutorBlocker>,
    code: RepoExecutorBlockerCode,
    message: impl Into<String>,
) {
    if blockers.iter().any(|blocker| blocker.code == code) {
        return;
    }

    blockers.push(RepoExecutorBlocker::new(code, message));
}

fn carry_preflight_blockers(
    blockers: &mut Vec<RepoExecutorBlocker>,
    preflight: &RepoExecutorPreflightDecision,
) {
    for blocker in &preflight.blockers {
        if matches!(
            blocker.code,
            RepoExecutorBlockerCode::RepoRootNotDetected
                | RepoExecutorBlockerCode::TargetOutsideRepoRoot
                | RepoExecutorBlockerCode::UnsafePath
                | RepoExecutorBlockerCode::SensitivePathBlocked
                | RepoExecutorBlockerCode::SymlinkEscapeBlocked
                | RepoExecutorBlockerCode::DirtyTreeNotClean
        ) {
            ensure_blocker(blockers, blocker.code, blocker.message.clone());
        }
    }
}

fn target_under_repo_root(path_status: &WritePlanPathPolicyStatus) -> bool {
    !matches!(
        path_status,
        WritePlanPathPolicyStatus::BlockedAbsolutePath
            | WritePlanPathPolicyStatus::BlockedParentTraversal
            | WritePlanPathPolicyStatus::BlockedOutsideProjectRoot
            | WritePlanPathPolicyStatus::BlockedEmptyPath
            | WritePlanPathPolicyStatus::BlockedInvalidPath
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use tempfile::tempdir;

    use super::{
        RepoExecutorApprovalArtifact, RepoExecutorApprovalScope, RepoExecutorApprovalStatus,
        RepoExecutorAttemptStatus, RepoExecutorBlockerCode, RepoExecutorDesignStatus,
        RepoExecutorGateStatus, RepoExecutorMode, RepoExecutorOperation,
        RepoExecutorPreflightStatus, RepoExecutorRecoveryPlan, RepoExecutorRecoveryStatus,
        RepoExecutorTrackedStatus, build_repo_executor_approval_decision,
        build_repo_executor_attempt_decision, build_repo_executor_preflight,
        build_repo_executor_recovery_plan, build_repo_executor_status,
        detect_repo_executor_dirty_tree_status,
    };
    use crate::write_plan::{
        WritePlan, WritePlanDirtyTreePolicyStatus, WritePlanOperationKind,
        WritePlanPathPolicyStatus, WritePlanRequest, build_dry_run_write_plan,
    };

    fn init_repo() -> tempfile::TempDir {
        let repo = tempdir().unwrap();
        std::fs::write(repo.path().join("README.md"), "hello\n").unwrap();

        let init = Command::new("git")
            .current_dir(repo.path())
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(init.success());

        let add = Command::new("git")
            .current_dir(repo.path())
            .args(["add", "README.md"])
            .status()
            .unwrap();
        assert!(add.success());

        let commit = Command::new("git")
            .current_dir(repo.path())
            .args([
                "-c",
                "user.name=cortex",
                "-c",
                "user.email=cortex@example.com",
                "commit",
                "-qm",
                "init",
            ])
            .status()
            .unwrap();
        assert!(commit.success());

        repo
    }

    fn sample_plan(
        repo_root: &Path,
        target_path: &str,
        operation_kind: WritePlanOperationKind,
        proposed_text: &str,
    ) -> WritePlan {
        build_dry_run_write_plan(
            repo_root,
            WritePlanRequest {
                requested_by: "test.repo_executor".to_string(),
                operation_kind,
                target_path_display: target_path.to_string(),
                summary: "repo executor preflight test".to_string(),
                proposed_text: Some(proposed_text.to_string()),
                max_preview_lines: 12,
                dirty_tree_policy_status: detect_repo_executor_dirty_tree_status(repo_root),
            },
        )
    }

    #[test]
    fn repo_executor_status_defaults_to_design_gate() {
        let status = build_repo_executor_status();

        assert_eq!(status.design.design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(status.design.mode, RepoExecutorMode::RepoRootDesignGate);
        assert_eq!(
            status.design.status,
            RepoExecutorGateStatus::DisabledByDefault
        );
        assert!(!status.repo_root_execution_enabled);
        assert!(!status.repo_root_mutation_allowed);
        assert!(status.preconditions.requires_clean_tree);
        assert!(status.preconditions.requires_preflight);
        assert!(status.preconditions.requires_confirmation);
        assert!(status.preconditions.requires_approval_token);
        assert!(status.preconditions.requires_recovery_packet);
        assert!(status.preconditions.requires_audit_ledger);
        assert!(status.preconditions.requires_explicit_product_gate);
        assert!(!status.policy.execution_enabled);
        assert!(!status.policy.repo_root_mutation_allowed);
        assert!(!status.policy.mcp_executable_tool_allowed);
        assert!(status.capabilities.status_command_available);
        assert!(status.capabilities.mcp_metadata_only);
        assert!(
            status
                .blockers
                .iter()
                .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled)
        );
    }

    #[test]
    fn repo_executor_preflight_blocks_clean_tracked_target_by_design() {
        let repo = init_repo();
        let plan = sample_plan(
            repo.path(),
            "README.md",
            WritePlanOperationKind::Replace,
            "repo executor candidate\n",
        );

        let decision =
            build_repo_executor_preflight(repo.path(), &plan, RepoExecutorOperation::ReplaceFile);

        assert_eq!(decision.status, super::RepoExecutorPreviewState::Blocked);
        assert_eq!(
            decision.preflight_status,
            RepoExecutorPreflightStatus::BlockedByDesign
        );
        assert_eq!(
            decision.path_policy_status,
            WritePlanPathPolicyStatus::Allowed
        );
        assert_eq!(
            decision.git_worktree_status,
            WritePlanDirtyTreePolicyStatus::Clean
        );
        assert!(decision.repo_clean);
        assert_eq!(
            decision.target_tracked_status,
            RepoExecutorTrackedStatus::Tracked
        );
        assert!(!decision.repo_root_execution_enabled);
        assert!(!decision.repo_root_mutation_allowed);
        assert!(decision.no_mutation_performed);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| blocker.code == RepoExecutorBlockerCode::MissingApproval)
        );
    }

    #[test]
    fn repo_executor_preflight_dirty_tree_adds_blocker() {
        let repo = init_repo();
        std::fs::write(repo.path().join("README.md"), "dirty\n").unwrap();
        let plan = sample_plan(
            repo.path(),
            "README.md",
            WritePlanOperationKind::Replace,
            "repo executor candidate\n",
        );

        let decision =
            build_repo_executor_preflight(repo.path(), &plan, RepoExecutorOperation::ReplaceFile);

        assert_eq!(
            decision.git_worktree_status,
            WritePlanDirtyTreePolicyStatus::Dirty
        );
        assert!(!decision.repo_clean);
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| blocker.code == RepoExecutorBlockerCode::DirtyTreeNotClean)
        );
    }

    #[test]
    fn repo_executor_approval_rejects_fixture_only_artifact() {
        let repo = init_repo();
        let plan = sample_plan(
            repo.path(),
            "README.md",
            WritePlanOperationKind::Replace,
            "repo executor candidate\n",
        );
        let preflight =
            build_repo_executor_preflight(repo.path(), &plan, RepoExecutorOperation::ReplaceFile);

        let approval = RepoExecutorApprovalArtifact {
            approval_id: Some("fixture-approval".to_string()),
            scope: RepoExecutorApprovalScope::FixtureOnly,
            approved: true,
            product_gate_present: false,
            note: Some("fixture approval".to_string()),
        };
        let decision = build_repo_executor_approval_decision(&preflight, Some(&approval));

        assert_eq!(
            decision.approval_status,
            RepoExecutorApprovalStatus::Modeled
        );
        assert!(decision.approval_model_ready);
        assert!(!decision.repo_execution_allowed);
        assert!(decision.fixture_approval_detected);
        assert_eq!(
            decision.approval_scope,
            Some(RepoExecutorApprovalScope::FixtureOnly)
        );
        assert!(
            decision
                .blockers
                .iter()
                .any(|blocker| { blocker.code == RepoExecutorBlockerCode::FixtureApprovalInvalid })
        );
    }

    #[test]
    fn repo_executor_recovery_plan_stays_required_not_enabled() {
        let repo = init_repo();
        let plan = sample_plan(
            repo.path(),
            "README.md",
            WritePlanOperationKind::Replace,
            "repo executor candidate\n",
        );
        let preflight =
            build_repo_executor_preflight(repo.path(), &plan, RepoExecutorOperation::ReplaceFile);
        let recovery = build_repo_executor_recovery_plan(&preflight);

        assert_eq!(
            recovery.recovery_status,
            RepoExecutorRecoveryStatus::RequiredNotEnabled
        );
        assert!(!recovery.recovery_ready);
        assert!(recovery.fixture_recovery_available);
        assert!(recovery.unsupported_until_product_gate);
        assert!(!recovery.creates_file_snapshots);
        assert!(!recovery.reads_secret_files);
        assert!(!recovery.mutates_repo);
        assert!(!recovery.repo_root_execution_enabled);
        assert!(!recovery.repo_root_mutation_allowed);
        assert!(!recovery.required_recovery_steps.is_empty());
    }

    #[test]
    fn repo_executor_attempt_stays_blocked_even_with_fake_inputs() {
        let repo = init_repo();
        let plan = sample_plan(
            repo.path(),
            "README.md",
            WritePlanOperationKind::Replace,
            "repo executor candidate\n",
        );
        let preflight =
            build_repo_executor_preflight(repo.path(), &plan, RepoExecutorOperation::ReplaceFile);
        let approval = RepoExecutorApprovalArtifact {
            approval_id: Some("repo-root-approval".to_string()),
            scope: RepoExecutorApprovalScope::RepoRoot,
            approved: true,
            product_gate_present: true,
            note: Some("fake repo-root approval".to_string()),
        };
        let recovery = RepoExecutorRecoveryPlan {
            design: build_repo_executor_status().design,
            preconditions: build_repo_executor_status().preconditions,
            policy: build_repo_executor_status().policy,
            capabilities: build_repo_executor_status().capabilities,
            status: super::RepoExecutorPreviewState::Blocked,
            preflight_status: preflight.preflight_status,
            recovery_status: RepoExecutorRecoveryStatus::RequiredNotEnabled,
            recovery_ready: true,
            fixture_recovery_available: true,
            unsupported_until_product_gate: false,
            creates_file_snapshots: false,
            reads_secret_files: false,
            mutates_repo: false,
            repo_root_execution_enabled: false,
            repo_root_mutation_allowed: false,
            required_recovery_steps: vec!["fake step".to_string()],
            recovery_summary: "fake".to_string(),
            blockers: Vec::new(),
        };

        let attempt =
            build_repo_executor_attempt_decision(&preflight, Some(&approval), Some(&recovery));

        assert_eq!(attempt.status, RepoExecutorAttemptStatus::Blocked);
        assert!(!attempt.repo_execution_allowed);
        assert!(!attempt.repo_root_execution_enabled);
        assert!(!attempt.repo_root_mutation_allowed);
        assert!(!attempt.production_execution_enabled);
        assert!(!attempt.audit_execution_marked);
        assert!(attempt.no_mutation_performed);
        assert!(attempt.blockers.iter().any(|blocker| {
            blocker.code == RepoExecutorBlockerCode::RepoRootExecutorNotEnabled
        }));
    }
}
