use std::path::{Component, Path, PathBuf};

use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::secret_scan::{SecretScanMode, SecretScanReport, SecretScanStatus, scan_text};
use crate::valve::hash_input;

pub const DEFAULT_DIFF_PREVIEW_MAX_LINES: usize = 48;

const GENERATED_DIRS: &[&str] = &[
    ".git",
    "__MACOSX",
    "artifacts",
    "build",
    "dist",
    "node_modules",
    "playwright-report",
    "target",
    "test-results",
];
const SENSITIVE_EXACT_FILES: &[&str] = &[".env", "id_rsa", "id_ed25519"];
const SENSITIVE_SUFFIXES: &[&str] = &[".key", ".pem"];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanOperationKind {
    Replace,
    Patch,
    Create,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanRisk {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanApproval {
    ReadOnly,
    DryRunPlan,
    UserConfirmedSingleFile,
    UserConfirmedMultiFile,
    RepoOwnerConfirmed,
    ReleaseModeBlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanPathPolicyStatus {
    Allowed,
    BlockedAbsolutePath,
    BlockedParentTraversal,
    BlockedSensitivePath,
    BlockedGeneratedArtifactPath,
    BlockedOutsideProjectRoot,
    BlockedMissingParent,
    BlockedEmptyPath,
    BlockedInvalidPath,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanParentPolicyStatus {
    NotChecked,
    SafeExistingParent,
    MissingParent,
    EscapesProjectRoot,
    CanonicalizationFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanSymlinkBoundaryStatus {
    NotChecked,
    InsideProjectRoot,
    EscapesProjectRoot,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanSecretScanStatus {
    NotScanned,
    Clean,
    BlockedSensitivePath,
    BlockedSecretContent,
    RedactedSecretContent,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanDirtyTreePolicyStatus {
    Unknown,
    Clean,
    Dirty,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanContentKind {
    Text,
    Missing,
    Binary,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanPreviewMode {
    Unavailable,
    ReplacePreview,
    CreatePreview,
    BlockedUnsafePath,
    NonTextTarget,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RollbackStrategy {
    RestoreSnapshotFutureOnly,
    DeleteCreatedFileFutureOnly,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RollbackSafetyStatus {
    DryRunOnly,
    RequiresSnapshot,
    FutureDeleteOnly,
    BlockedUnsafePath,
    MissingOriginalHash,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalScope {
    DryRunPlan,
    SingleFile,
    MultiFile,
    RepoOwner,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalStatus {
    BlockedMissingApproval,
    BlockedExpiredApproval,
    BlockedPlanMismatch,
    BlockedInsufficientScope,
    PreviewOnlySatisfied,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteApprovalLedgerMode {
    PreviewOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalRequest {
    pub plan_id: String,
    pub approval_scope: WriteApprovalScope,
    pub expires_at: Option<String>,
    pub approved_by: Option<String>,
    pub issuer: Option<String>,
    pub approval_reason: Option<String>,
    pub approval_ledger_mode: WriteApprovalLedgerMode,
    pub production_persistence_enabled: bool,
    pub status: WriteApprovalStatus,
    pub execution_enabled: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalToken {
    pub approval_id: Option<String>,
    pub plan_id: String,
    pub approval_scope: WriteApprovalScope,
    pub issued_at: Option<String>,
    pub expires_at: Option<String>,
    pub approved_by: Option<String>,
    pub issuer: Option<String>,
    pub approval_reason: Option<String>,
    pub approval_signature_placeholder: Option<String>,
    pub approval_ledger_mode: WriteApprovalLedgerMode,
    pub production_persistence_enabled: bool,
    pub status: WriteApprovalStatus,
    pub execution_enabled: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteApprovalPreview {
    pub approval_request: WriteApprovalRequest,
    pub approval_token: WriteApprovalToken,
    pub audit_summary: WritePlanAuditSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanAuditKind {
    PlanCreated,
    UnsafePathBlocked,
    DiffPreviewGenerated,
    ApprovalRequired,
    ApprovalPreviewed,
    ApprovalIssuePreviewed,
    ExecutionBlocked,
    RollbackManifestCreated,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanAuditRedactionStatus {
    MetadataOnly,
    RedactedSensitiveContent,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanAuditEvent {
    pub event_id: String,
    pub plan_id: String,
    pub kind: WritePlanAuditKind,
    pub created_at: String,
    pub redaction_status: WritePlanAuditRedactionStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanAuditSummary {
    pub plan_id: String,
    pub event_count: usize,
    pub redaction_status: WritePlanAuditRedactionStatus,
    pub persistence_enabled: bool,
    pub production_history_mutated: bool,
    pub raw_secret_present: bool,
    pub events: Vec<WritePlanAuditEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RollbackEntry {
    pub target_path: String,
    pub original_hash: Option<String>,
    pub proposed_hash: Option<String>,
    pub rollback_available: bool,
    pub rollback_requires_snapshot: bool,
    pub rollback_instruction: String,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct RollbackManifest {
    pub rollback_id: String,
    pub plan_id: String,
    pub strategy: RollbackStrategy,
    pub safety_status: RollbackSafetyStatus,
    pub rollback_available: bool,
    pub rollback_requires_snapshot: bool,
    pub rollback_execution_enabled: bool,
    pub blocked_reason: Option<String>,
    pub entries: Vec<RollbackEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanFinding {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanPathPolicy {
    pub status: WritePlanPathPolicyStatus,
    pub normalized_relative_path: Option<String>,
    pub project_root_display: String,
    pub blocked_reason: Option<String>,
    pub target_exists: bool,
    pub safe_parent_exists: bool,
    pub parent_policy_status: WritePlanParentPolicyStatus,
    pub symlink_boundary_status: WritePlanSymlinkBoundaryStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanSafetyReport {
    pub safety_findings: Vec<WritePlanFinding>,
    pub secret_scan_status: WritePlanSecretScanStatus,
    pub path_policy_status: WritePlanPathPolicyStatus,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
    pub rollback_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanOperation {
    pub operation_kind: WritePlanOperationKind,
    pub target_path: String,
    pub target_path_display: String,
    pub proposed_text: Option<String>,
    pub current_content_hash: Option<String>,
    pub proposed_content_hash: Option<String>,
    pub diff_preview: Option<String>,
    pub diff_preview_truncated: bool,
    pub diff_preview_line_count: usize,
    pub diff_preview_max_lines: usize,
    pub content_kind: WritePlanContentKind,
    pub preview_mode: WritePlanPreviewMode,
    pub risk_level: WritePlanRisk,
    pub approval_required: WritePlanApproval,
    pub is_executable: bool,
    pub execution_enabled: bool,
    pub blocked_reason: Option<String>,
    pub summary: String,
    pub safety_report: WritePlanSafetyReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanSandboxRootPolicy {
    TempDirProjectMirrorOnly,
    BlockedUnsafePath,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SandboxApplyResult {
    AppliedInTempDir,
    BlockedUnsafePlan,
    BlockedMissingProposedText,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SandboxFileResult {
    pub operation_kind: WritePlanOperationKind,
    pub target_path: String,
    pub sandbox_path: Option<String>,
    pub snapshot_path: Option<String>,
    pub target_existed: bool,
    pub applied: bool,
    pub bytes_written: usize,
    pub applied_content_hash: Option<String>,
    pub original_content_hash: Option<String>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SandboxWriteSimulation {
    pub plan_id: String,
    pub sandbox_root: Option<String>,
    pub temp_dir_only: bool,
    pub sandbox_execution_enabled: bool,
    pub production_execution_enabled: bool,
    pub production_mutated: bool,
    pub apply_result: SandboxApplyResult,
    pub blocked_reason: Option<String>,
    pub files: Vec<SandboxFileResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SandboxRollbackResult {
    RestoredSnapshotInTempDir,
    DeletedCreatedFileInTempDir,
    BlockedUnsafeSandboxResult,
    BlockedMissingSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SandboxRollbackFileResult {
    pub operation_kind: WritePlanOperationKind,
    pub target_path: String,
    pub sandbox_path: Option<String>,
    pub snapshot_path: Option<String>,
    pub restored: bool,
    pub deleted: bool,
    pub content_hash_after: Option<String>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SandboxRollbackPreview {
    pub plan_id: String,
    pub sandbox_root: Option<String>,
    pub temp_dir_only: bool,
    pub rollback_execution_enabled: bool,
    pub production_execution_enabled: bool,
    pub production_mutated: bool,
    pub rollback_result: SandboxRollbackResult,
    pub blocked_reason: Option<String>,
    pub files: Vec<SandboxRollbackFileResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteAuditLedgerMode {
    PreviewOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteAuditLedgerEventHash {
    pub event_id: String,
    pub kind: WritePlanAuditKind,
    pub event_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteAuditLedgerPreview {
    pub plan_id: String,
    pub event_count: usize,
    pub event_hashes: Vec<WriteAuditLedgerEventHash>,
    pub ledger_hash: String,
    pub deterministic_mode: bool,
    pub ledger_mode: WriteAuditLedgerMode,
    pub persistence_enabled: bool,
    pub production_history_mutated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlan {
    pub plan_id: String,
    pub created_at: String,
    pub requested_by: String,
    pub operations: Vec<WritePlanOperation>,
    pub risk_level: WritePlanRisk,
    pub approval_required: WritePlanApproval,
    pub is_executable: bool,
    pub execution_enabled: bool,
    pub blocked_reason: Option<String>,
    pub write_tools_enabled: bool,
    pub sandbox_eligible: bool,
    pub sandbox_reason: String,
    pub sandbox_required: bool,
    pub sandbox_root_policy: WritePlanSandboxRootPolicy,
    pub sandbox_execution_enabled: bool,
    pub production_execution_enabled: bool,
    pub path_policy: WritePlanPathPolicy,
    pub safety_report: WritePlanSafetyReport,
    pub approval_request: WriteApprovalRequest,
    pub rollback_manifest: RollbackManifest,
    pub audit_summary: WritePlanAuditSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanRequest {
    pub requested_by: String,
    pub operation_kind: WritePlanOperationKind,
    pub target_path_display: String,
    pub summary: String,
    pub proposed_text: Option<String>,
    pub max_preview_lines: usize,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
}

impl Default for WritePlanRequest {
    fn default() -> Self {
        Self {
            requested_by: "unknown".to_string(),
            operation_kind: WritePlanOperationKind::Replace,
            target_path_display: "README.md".to_string(),
            summary: "dry-run write plan".to_string(),
            proposed_text: None,
            max_preview_lines: DEFAULT_DIFF_PREVIEW_MAX_LINES,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WritePlanPreviewData {
    diff_preview: Option<String>,
    diff_preview_truncated: bool,
    diff_preview_line_count: usize,
    diff_preview_max_lines: usize,
    proposed_content_hash: Option<String>,
    current_content_hash: Option<String>,
    content_kind: WritePlanContentKind,
    preview_mode: WritePlanPreviewMode,
    secret_scan_report: SecretScanReport,
}

impl Default for WritePlan {
    fn default() -> Self {
        let plan_id = Uuid::new_v4().to_string();
        let safety_report = WritePlanSafetyReport {
            safety_findings: Vec::new(),
            secret_scan_status: WritePlanSecretScanStatus::NotScanned,
            path_policy_status: WritePlanPathPolicyStatus::BlockedInvalidPath,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
            rollback_hint: "Execution disabled; rollback not applicable.".to_string(),
        };
        Self {
            plan_id: plan_id.clone(),
            created_at: Utc::now().to_rfc3339(),
            requested_by: "unknown".to_string(),
            operations: Vec::new(),
            risk_level: WritePlanRisk::High,
            approval_required: WritePlanApproval::DryRunPlan,
            is_executable: false,
            execution_enabled: false,
            blocked_reason: Some("dry-run only".to_string()),
            write_tools_enabled: false,
            sandbox_eligible: false,
            sandbox_reason: "sandbox execution is disabled in this batch".to_string(),
            sandbox_required: false,
            sandbox_root_policy: WritePlanSandboxRootPolicy::BlockedUnsafePath,
            sandbox_execution_enabled: false,
            production_execution_enabled: false,
            path_policy: WritePlanPathPolicy {
                status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                normalized_relative_path: None,
                project_root_display: ".".to_string(),
                blocked_reason: Some("dry-run only".to_string()),
                target_exists: false,
                safe_parent_exists: false,
                parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
                symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
            },
            safety_report,
            approval_request: default_approval_request(&plan_id),
            rollback_manifest: default_rollback_manifest(&plan_id),
            audit_summary: default_audit_summary(&plan_id),
        }
    }
}

pub fn build_dry_run_write_plan(project_root: &Path, request: WritePlanRequest) -> WritePlan {
    let WritePlanRequest {
        requested_by,
        operation_kind,
        target_path_display,
        summary,
        proposed_text,
        max_preview_lines,
        dirty_tree_policy_status,
    } = request;

    let path_policy = evaluate_path_policy(project_root, &target_path_display);
    let mut blocked_reason = path_policy.blocked_reason.clone();
    let allowed = matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed);
    let preview_data = build_preview_data(
        project_root,
        &path_policy,
        proposed_text.as_deref(),
        max_preview_lines,
    );
    let secret_scan_status = match path_policy.status {
        WritePlanPathPolicyStatus::BlockedSensitivePath => {
            WritePlanSecretScanStatus::BlockedSensitivePath
        }
        WritePlanPathPolicyStatus::Allowed => {
            write_plan_secret_scan_status(&preview_data.secret_scan_report)
        }
        _ => WritePlanSecretScanStatus::NotScanned,
    };

    let mut safety_findings = build_safety_findings(&path_policy, dirty_tree_policy_status.clone());
    match secret_scan_status {
        WritePlanSecretScanStatus::BlockedSecretContent => {
            blocked_reason.get_or_insert_with(|| {
                "proposed content matched the centralized secret scan policy; preview generation was blocked"
                    .to_string()
            });
            safety_findings.push(WritePlanFinding {
                code: "SECRET_CONTENT_BLOCKED".to_string(),
                message: "proposed content matched the centralized secret scan policy; preview generation was blocked".to_string(),
            });
        }
        WritePlanSecretScanStatus::RedactedSecretContent => {
            safety_findings.push(WritePlanFinding {
                code: "SECRET_CONTENT_REDACTED".to_string(),
                message:
                    "secret-like content was redacted from the diff preview before it was emitted"
                        .to_string(),
            });
        }
        _ => {}
    }
    let approval_required = if allowed {
        WritePlanApproval::DryRunPlan
    } else {
        WritePlanApproval::ReleaseModeBlocked
    };
    let risk_level = if allowed {
        WritePlanRisk::Medium
    } else {
        WritePlanRisk::High
    };
    let rollback_hint = if allowed {
        "Execution disabled; capture a bounded pre-write snapshot before any future enablement."
            .to_string()
    } else {
        "Blocked before execution; no rollback required because no mutation is permitted."
            .to_string()
    };
    let safety_report = WritePlanSafetyReport {
        safety_findings: safety_findings.clone(),
        secret_scan_status: secret_scan_status.clone(),
        path_policy_status: path_policy.status.clone(),
        dirty_tree_policy_status: dirty_tree_policy_status.clone(),
        rollback_hint: rollback_hint.clone(),
    };
    let stored_proposed_text = match preview_data.secret_scan_report.status {
        SecretScanStatus::Blocked => None,
        _ => proposed_text.clone(),
    };

    let operation = WritePlanOperation {
        operation_kind,
        target_path: path_policy
            .normalized_relative_path
            .clone()
            .unwrap_or_else(|| target_path_display.clone()),
        target_path_display,
        proposed_text: stored_proposed_text,
        current_content_hash: preview_data.current_content_hash,
        proposed_content_hash: preview_data.proposed_content_hash,
        diff_preview: preview_data.diff_preview,
        diff_preview_truncated: preview_data.diff_preview_truncated,
        diff_preview_line_count: preview_data.diff_preview_line_count,
        diff_preview_max_lines: preview_data.diff_preview_max_lines,
        content_kind: preview_data.content_kind,
        preview_mode: preview_data.preview_mode,
        risk_level: risk_level.clone(),
        approval_required: approval_required.clone(),
        is_executable: false,
        execution_enabled: false,
        blocked_reason: blocked_reason.clone(),
        summary,
        safety_report: safety_report.clone(),
    };
    let sandbox_eligibility = build_sandbox_eligibility(&path_policy, &operation);

    let plan_id = Uuid::new_v4().to_string();
    let approval_request = build_write_approval_request(&plan_id, &approval_required, 1);
    let rollback_manifest = build_rollback_manifest(&plan_id, &operation, &path_policy);
    let audit_summary = build_plan_audit_summary(
        &plan_id,
        &operation,
        &path_policy,
        &approval_request,
        &rollback_manifest,
    );

    WritePlan {
        plan_id,
        created_at: Utc::now().to_rfc3339(),
        requested_by,
        operations: vec![operation],
        risk_level,
        approval_required,
        is_executable: false,
        execution_enabled: false,
        blocked_reason,
        write_tools_enabled: false,
        sandbox_eligible: sandbox_eligibility.eligible,
        sandbox_reason: sandbox_eligibility.reason,
        sandbox_required: sandbox_eligibility.required,
        sandbox_root_policy: sandbox_eligibility.root_policy,
        sandbox_execution_enabled: false,
        production_execution_enabled: false,
        path_policy,
        safety_report,
        approval_request,
        rollback_manifest,
        audit_summary,
    }
}

struct WritePlanSandboxEligibility {
    eligible: bool,
    reason: String,
    required: bool,
    root_policy: WritePlanSandboxRootPolicy,
}

fn build_sandbox_eligibility(
    path_policy: &WritePlanPathPolicy,
    operation: &WritePlanOperation,
) -> WritePlanSandboxEligibility {
    let required = matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed);
    let root_policy = if required {
        WritePlanSandboxRootPolicy::TempDirProjectMirrorOnly
    } else {
        WritePlanSandboxRootPolicy::BlockedUnsafePath
    };

    if !required {
        return WritePlanSandboxEligibility {
            eligible: false,
            reason: path_policy.blocked_reason.clone().unwrap_or_else(|| {
                "sandbox preview is ineligible because the path policy blocked this target"
                    .to_string()
            }),
            required: false,
            root_policy,
        };
    }

    if matches!(
        operation.safety_report.secret_scan_status,
        WritePlanSecretScanStatus::BlockedSecretContent
    ) {
        return WritePlanSandboxEligibility {
            eligible: false,
            reason:
                "sandbox preview is ineligible because proposed content matched the centralized secret scan policy"
                    .to_string(),
            required,
            root_policy,
        };
    }

    match operation.preview_mode {
        WritePlanPreviewMode::ReplacePreview | WritePlanPreviewMode::CreatePreview => {
            WritePlanSandboxEligibility {
                eligible: true,
                reason:
                    "eligible for temp-dir sandbox preview only; production execution remains disabled"
                        .to_string(),
                required,
                root_policy,
            }
        }
        WritePlanPreviewMode::NonTextTarget => WritePlanSandboxEligibility {
            eligible: false,
            reason:
                "sandbox preview is ineligible because the current target is not UTF-8 text"
                    .to_string(),
            required,
            root_policy,
        },
        _ => WritePlanSandboxEligibility {
            eligible: false,
            reason: "sandbox preview is ineligible until a safe text preview can be generated"
                .to_string(),
            required,
            root_policy,
        },
    }
}

fn default_approval_request(plan_id: &str) -> WriteApprovalRequest {
    WriteApprovalRequest {
        plan_id: plan_id.to_string(),
        approval_scope: WriteApprovalScope::DryRunPlan,
        expires_at: None,
        approved_by: None,
        issuer: None,
        approval_reason: None,
        approval_ledger_mode: WriteApprovalLedgerMode::PreviewOnly,
        production_persistence_enabled: false,
        status: WriteApprovalStatus::BlockedMissingApproval,
        execution_enabled: false,
        blocked_reason: Some(
            "Approval tokens are preview-only and cannot enable writes in Beta Batch B."
                .to_string(),
        ),
    }
}

fn build_write_approval_request(
    plan_id: &str,
    approval_required: &WritePlanApproval,
    operation_count: usize,
) -> WriteApprovalRequest {
    WriteApprovalRequest {
        plan_id: plan_id.to_string(),
        approval_scope: approval_scope_for_requirement(approval_required, operation_count),
        expires_at: None,
        approved_by: None,
        issuer: None,
        approval_reason: None,
        approval_ledger_mode: WriteApprovalLedgerMode::PreviewOnly,
        production_persistence_enabled: false,
        status: WriteApprovalStatus::BlockedMissingApproval,
        execution_enabled: false,
        blocked_reason: Some(
            "Approval tokens are preview-only and cannot enable writes in Beta Batch B."
                .to_string(),
        ),
    }
}

pub fn build_write_approval_preview(
    plan: &WritePlan,
    token_plan_id: Option<&str>,
    token_scope: Option<WriteApprovalScope>,
    token_expires_at: Option<&str>,
    approved_by: Option<&str>,
) -> Result<WriteApprovalPreview, String> {
    let approval_request = build_write_approval_request(
        &plan.plan_id,
        &plan.approval_required,
        plan.operations.len(),
    );
    let parsed_expiry = match token_expires_at {
        Some(value) => Some(
            chrono::DateTime::parse_from_rfc3339(value)
                .map_err(|_| format!("invalid token expiry timestamp: {value}"))?
                .with_timezone(&Utc),
        ),
        None => None,
    };

    let status = match (token_plan_id, token_scope.as_ref()) {
        (None, _) | (_, None) => WriteApprovalStatus::BlockedMissingApproval,
        (Some(token_plan_id), Some(_)) if token_plan_id != plan.plan_id.as_str() => {
            WriteApprovalStatus::BlockedPlanMismatch
        }
        (_, Some(_))
            if parsed_expiry
                .as_ref()
                .is_some_and(|value| *value <= Utc::now()) =>
        {
            WriteApprovalStatus::BlockedExpiredApproval
        }
        (_, Some(token_scope))
            if approval_scope_rank(token_scope)
                < approval_scope_rank(&approval_request.approval_scope) =>
        {
            WriteApprovalStatus::BlockedInsufficientScope
        }
        _ => WriteApprovalStatus::PreviewOnlySatisfied,
    };

    let blocked_reason = Some(match status {
        WriteApprovalStatus::BlockedMissingApproval => {
            "Approval is required and no preview token was supplied.".to_string()
        }
        WriteApprovalStatus::BlockedExpiredApproval => {
            "Approval token is expired and remains non-executable.".to_string()
        }
        WriteApprovalStatus::BlockedPlanMismatch => {
            "Approval token plan_id does not match this dry-run plan.".to_string()
        }
        WriteApprovalStatus::BlockedInsufficientScope => {
            "Approval token scope is too weak for this plan.".to_string()
        }
        WriteApprovalStatus::PreviewOnlySatisfied => {
            "Approval preview matches the plan, but write execution remains disabled in Beta Batch B."
                .to_string()
        }
    });

    let approval_token = WriteApprovalToken {
        approval_id: None,
        plan_id: token_plan_id.unwrap_or(plan.plan_id.as_str()).to_string(),
        approval_scope: token_scope.unwrap_or_else(|| approval_request.approval_scope.clone()),
        issued_at: None,
        expires_at: token_expires_at.map(ToString::to_string),
        approved_by: approved_by.map(ToString::to_string),
        issuer: approved_by.map(ToString::to_string),
        approval_reason: None,
        approval_signature_placeholder: None,
        approval_ledger_mode: WriteApprovalLedgerMode::PreviewOnly,
        production_persistence_enabled: false,
        status,
        execution_enabled: false,
        blocked_reason,
    };

    let audit_summary = build_approval_preview_audit_summary(&plan.plan_id, &approval_token);

    Ok(WriteApprovalPreview {
        approval_request,
        approval_token,
        audit_summary,
    })
}

pub fn build_write_approval_issue_preview(
    plan: &WritePlan,
    approval_scope: WriteApprovalScope,
    issuer: &str,
) -> Result<WriteApprovalPreview, String> {
    let mut approval_request = build_write_approval_request(
        &plan.plan_id,
        &plan.approval_required,
        plan.operations.len(),
    );
    let issued_at = Utc::now().to_rfc3339();
    let status = if approval_scope_rank(&approval_scope)
        < approval_scope_rank(&approval_request.approval_scope)
    {
        WriteApprovalStatus::BlockedInsufficientScope
    } else {
        WriteApprovalStatus::PreviewOnlySatisfied
    };
    let approval_reason = format!(
        "Preview-only approval issued by {issuer} for {:?} scope.",
        approval_scope
    );
    approval_request.issuer = Some(issuer.to_string());
    approval_request.approval_reason = Some(approval_reason.clone());
    approval_request.approval_ledger_mode = WriteApprovalLedgerMode::PreviewOnly;
    approval_request.production_persistence_enabled = false;
    approval_request.status = status.clone();
    approval_request.blocked_reason = Some(match status {
        WriteApprovalStatus::BlockedInsufficientScope => {
            "Issued approval scope is too weak for this plan and remains preview-only."
                .to_string()
        }
        _ => {
            "Approval issue preview generated a preview-only token; execution and persistence remain disabled."
                .to_string()
        }
    });

    let approval_token = WriteApprovalToken {
        approval_id: Some(Uuid::new_v4().to_string()),
        plan_id: plan.plan_id.clone(),
        approval_scope,
        issued_at: Some(issued_at),
        expires_at: None,
        approved_by: Some(issuer.to_string()),
        issuer: Some(issuer.to_string()),
        approval_reason: Some(approval_reason),
        approval_signature_placeholder: Some("preview-only-signature".to_string()),
        approval_ledger_mode: WriteApprovalLedgerMode::PreviewOnly,
        production_persistence_enabled: false,
        status,
        execution_enabled: false,
        blocked_reason: approval_request.blocked_reason.clone(),
    };

    let audit_summary = build_approval_issue_audit_summary(&plan.plan_id, &approval_token);

    Ok(WriteApprovalPreview {
        approval_request,
        approval_token,
        audit_summary,
    })
}

fn approval_scope_for_requirement(
    approval_required: &WritePlanApproval,
    operation_count: usize,
) -> WriteApprovalScope {
    if operation_count > 1 {
        return WriteApprovalScope::MultiFile;
    }

    match approval_required {
        WritePlanApproval::ReadOnly | WritePlanApproval::DryRunPlan => {
            WriteApprovalScope::DryRunPlan
        }
        WritePlanApproval::UserConfirmedSingleFile => WriteApprovalScope::SingleFile,
        WritePlanApproval::UserConfirmedMultiFile => WriteApprovalScope::MultiFile,
        WritePlanApproval::RepoOwnerConfirmed | WritePlanApproval::ReleaseModeBlocked => {
            WriteApprovalScope::RepoOwner
        }
    }
}

fn approval_scope_rank(scope: &WriteApprovalScope) -> usize {
    match scope {
        WriteApprovalScope::DryRunPlan => 0,
        WriteApprovalScope::SingleFile => 1,
        WriteApprovalScope::MultiFile => 2,
        WriteApprovalScope::RepoOwner => 3,
    }
}

fn default_audit_summary(plan_id: &str) -> WritePlanAuditSummary {
    WritePlanAuditSummary {
        plan_id: plan_id.to_string(),
        event_count: 0,
        redaction_status: WritePlanAuditRedactionStatus::MetadataOnly,
        persistence_enabled: false,
        production_history_mutated: false,
        raw_secret_present: false,
        events: Vec::new(),
    }
}

fn build_plan_audit_summary(
    plan_id: &str,
    operation: &WritePlanOperation,
    path_policy: &WritePlanPathPolicy,
    approval_request: &WriteApprovalRequest,
    rollback_manifest: &RollbackManifest,
) -> WritePlanAuditSummary {
    let mut events = vec![audit_event(
        plan_id,
        WritePlanAuditKind::PlanCreated,
        "Dry-run write plan created without mutating the filesystem or provider state.",
    )];

    if !matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        events.push(audit_event(
            plan_id,
            WritePlanAuditKind::UnsafePathBlocked,
            "Unsafe target path was blocked before any write could be attempted.",
        ));
    }
    if operation.diff_preview.is_some() {
        events.push(audit_event(
            plan_id,
            WritePlanAuditKind::DiffPreviewGenerated,
            "Diff preview metadata was generated in memory only; no raw content was copied into audit events.",
        ));
    }
    events.push(audit_event(
        plan_id,
        WritePlanAuditKind::ApprovalRequired,
        &format!(
            "Approval scope {:?} is required and remains preview-only.",
            approval_request.approval_scope
        ),
    ));
    events.push(audit_event(
        plan_id,
        WritePlanAuditKind::RollbackManifestCreated,
        &format!(
            "Rollback strategy {:?} captured as metadata only.",
            rollback_manifest.strategy
        ),
    ));
    events.push(audit_event(
        plan_id,
        WritePlanAuditKind::ExecutionBlocked,
        "Execution remains disabled; no write, rollback, or approval action can run.",
    ));

    let secret_content_present = matches!(
        operation.safety_report.secret_scan_status,
        WritePlanSecretScanStatus::BlockedSecretContent
            | WritePlanSecretScanStatus::RedactedSecretContent
    );
    let mut summary =
        build_audit_summary(plan_id, events, WritePlanAuditRedactionStatus::MetadataOnly);
    summary.raw_secret_present |= secret_content_present;
    if summary.raw_secret_present {
        summary.redaction_status = WritePlanAuditRedactionStatus::RedactedSensitiveContent;
    }
    summary
}

fn build_approval_preview_audit_summary(
    plan_id: &str,
    approval_token: &WriteApprovalToken,
) -> WritePlanAuditSummary {
    let events = vec![
        audit_event(
            plan_id,
            WritePlanAuditKind::ApprovalPreviewed,
            &format!(
                "Approval preview evaluated scope {:?} with status {:?}.",
                approval_token.approval_scope, approval_token.status
            ),
        ),
        audit_event(
            plan_id,
            WritePlanAuditKind::ExecutionBlocked,
            "Execution remains disabled; approval previews cannot authorize any write.",
        ),
    ];

    build_audit_summary(plan_id, events, WritePlanAuditRedactionStatus::MetadataOnly)
}

fn build_approval_issue_audit_summary(
    plan_id: &str,
    approval_token: &WriteApprovalToken,
) -> WritePlanAuditSummary {
    let events = vec![
        audit_event(
            plan_id,
            WritePlanAuditKind::ApprovalIssuePreviewed,
            &format!(
                "Approval issue preview minted preview-only metadata for issuer {} with scope {:?} and status {:?}.",
                approval_token.issuer.as_deref().unwrap_or("unknown"),
                approval_token.approval_scope,
                approval_token.status
            ),
        ),
        audit_event(
            plan_id,
            WritePlanAuditKind::ExecutionBlocked,
            "Execution remains disabled; approval issue previews cannot authorize or persist any write.",
        ),
    ];

    build_audit_summary(plan_id, events, WritePlanAuditRedactionStatus::MetadataOnly)
}

fn build_audit_summary(
    plan_id: &str,
    events: Vec<WritePlanAuditEvent>,
    redaction_status: WritePlanAuditRedactionStatus,
) -> WritePlanAuditSummary {
    let raw_secret_present = events.iter().any(|event| {
        matches!(
            event.redaction_status,
            WritePlanAuditRedactionStatus::RedactedSensitiveContent
        )
    });
    WritePlanAuditSummary {
        plan_id: plan_id.to_string(),
        event_count: events.len(),
        redaction_status: if raw_secret_present {
            WritePlanAuditRedactionStatus::RedactedSensitiveContent
        } else {
            redaction_status
        },
        persistence_enabled: false,
        production_history_mutated: false,
        raw_secret_present,
        events,
    }
}

fn audit_event(plan_id: &str, kind: WritePlanAuditKind, detail: &str) -> WritePlanAuditEvent {
    let detail_scan = scan_text(detail, SecretScanMode::Redact);
    WritePlanAuditEvent {
        event_id: Uuid::new_v4().to_string(),
        plan_id: plan_id.to_string(),
        kind,
        created_at: Utc::now().to_rfc3339(),
        redaction_status: if detail_scan.raw_secret_present {
            WritePlanAuditRedactionStatus::RedactedSensitiveContent
        } else {
            WritePlanAuditRedactionStatus::MetadataOnly
        },
        detail: detail_scan.redacted_preview,
    }
}

fn default_rollback_manifest(plan_id: &str) -> RollbackManifest {
    RollbackManifest {
        rollback_id: Uuid::new_v4().to_string(),
        plan_id: plan_id.to_string(),
        strategy: RollbackStrategy::Unavailable,
        safety_status: RollbackSafetyStatus::DryRunOnly,
        rollback_available: false,
        rollback_requires_snapshot: false,
        rollback_execution_enabled: false,
        blocked_reason: Some("dry-run only".to_string()),
        entries: Vec::new(),
    }
}

fn build_rollback_manifest(
    plan_id: &str,
    operation: &WritePlanOperation,
    path_policy: &WritePlanPathPolicy,
) -> RollbackManifest {
    let (
        strategy,
        safety_status,
        rollback_available,
        rollback_requires_snapshot,
        rollback_instruction,
        blocked_reason,
    ) = if !matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        (
            RollbackStrategy::Unavailable,
            RollbackSafetyStatus::BlockedUnsafePath,
            false,
            false,
            "Rollback is blocked because the target path is not approved for writes.".to_string(),
            operation
                .blocked_reason
                .clone()
                .or_else(|| path_policy.blocked_reason.clone()),
        )
    } else if matches!(operation.preview_mode, WritePlanPreviewMode::CreatePreview) {
        (
                RollbackStrategy::DeleteCreatedFileFutureOnly,
                RollbackSafetyStatus::FutureDeleteOnly,
                false,
                false,
                "If this dry-run create is ever executed later, rollback would delete the created file. No rollback can execute in this batch.".to_string(),
                Some("created file does not exist during dry-run planning".to_string()),
            )
    } else if operation.current_content_hash.is_none() {
        (
                RollbackStrategy::Unavailable,
                RollbackSafetyStatus::MissingOriginalHash,
                false,
                false,
                "Rollback is unavailable because no original content hash was captured for this target.".to_string(),
                Some("missing original content hash".to_string()),
            )
    } else {
        (
                RollbackStrategy::RestoreSnapshotFutureOnly,
                RollbackSafetyStatus::RequiresSnapshot,
                false,
                true,
                "Rollback remains schema-only: capture a pre-write snapshot matching the original hash before any future execution, then restore that snapshot if a rollback is needed.".to_string(),
                Some("pre-write snapshot required before rollback can become available".to_string()),
            )
    };

    let entry = RollbackEntry {
        target_path: operation.target_path.clone(),
        original_hash: operation.current_content_hash.clone(),
        proposed_hash: operation.proposed_content_hash.clone(),
        rollback_available,
        rollback_requires_snapshot,
        rollback_instruction: rollback_instruction.clone(),
        blocked_reason: blocked_reason.clone(),
    };

    RollbackManifest {
        rollback_id: Uuid::new_v4().to_string(),
        plan_id: plan_id.to_string(),
        strategy,
        safety_status,
        rollback_available,
        rollback_requires_snapshot,
        rollback_execution_enabled: false,
        blocked_reason,
        entries: vec![entry],
    }
}

fn build_safety_findings(
    path_policy: &WritePlanPathPolicy,
    dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
) -> Vec<WritePlanFinding> {
    let mut findings = Vec::new();
    if let Some(reason) = &path_policy.blocked_reason {
        findings.push(WritePlanFinding {
            code: format!("PATH_{}", path_policy_status_code(&path_policy.status)),
            message: reason.clone(),
        });
    }
    if matches!(
        dirty_tree_policy_status,
        WritePlanDirtyTreePolicyStatus::Dirty
    ) {
        findings.push(WritePlanFinding {
            code: "DIRTY_TREE_PRESENT".to_string(),
            message: "working tree is dirty; future execution must remain blocked until explicitly approved".to_string(),
        });
    }
    if findings.is_empty() {
        findings.push(WritePlanFinding {
            code: "DRY_RUN_ONLY".to_string(),
            message: "write planning is dry-run only; execution remains disabled".to_string(),
        });
    }
    findings
}

fn path_policy_status_code(status: &WritePlanPathPolicyStatus) -> &'static str {
    match status {
        WritePlanPathPolicyStatus::Allowed => "ALLOWED",
        WritePlanPathPolicyStatus::BlockedAbsolutePath => "BLOCKED_ABSOLUTE_PATH",
        WritePlanPathPolicyStatus::BlockedParentTraversal => "BLOCKED_PARENT_TRAVERSAL",
        WritePlanPathPolicyStatus::BlockedSensitivePath => "BLOCKED_SENSITIVE_PATH",
        WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath => {
            "BLOCKED_GENERATED_ARTIFACT_PATH"
        }
        WritePlanPathPolicyStatus::BlockedOutsideProjectRoot => "BLOCKED_OUTSIDE_PROJECT_ROOT",
        WritePlanPathPolicyStatus::BlockedMissingParent => "BLOCKED_MISSING_PARENT",
        WritePlanPathPolicyStatus::BlockedEmptyPath => "BLOCKED_EMPTY_PATH",
        WritePlanPathPolicyStatus::BlockedInvalidPath => "BLOCKED_INVALID_PATH",
    }
}

fn build_preview_data(
    project_root: &Path,
    path_policy: &WritePlanPathPolicy,
    proposed_text: Option<&str>,
    requested_max_preview_lines: usize,
) -> WritePlanPreviewData {
    let diff_preview_max_lines = sanitize_preview_line_limit(requested_max_preview_lines);
    let proposed_content_hash = proposed_text.map(hash_input);

    if !matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        return WritePlanPreviewData {
            diff_preview: None,
            diff_preview_truncated: false,
            diff_preview_line_count: 0,
            diff_preview_max_lines,
            proposed_content_hash,
            current_content_hash: None,
            content_kind: WritePlanContentKind::Unknown,
            preview_mode: WritePlanPreviewMode::BlockedUnsafePath,
            secret_scan_report: scan_text("", SecretScanMode::Redact),
        };
    }

    let Some(relative_path) = path_policy.normalized_relative_path.as_deref() else {
        return WritePlanPreviewData {
            diff_preview: None,
            diff_preview_truncated: false,
            diff_preview_line_count: 0,
            diff_preview_max_lines,
            proposed_content_hash,
            current_content_hash: None,
            content_kind: WritePlanContentKind::Unknown,
            preview_mode: WritePlanPreviewMode::Unavailable,
            secret_scan_report: scan_text("", SecretScanMode::Redact),
        };
    };

    let full_path = project_root.join(relative_path);
    let current_exists = full_path.exists();
    let current_text = read_text_file(&full_path);
    let current_content_hash = current_text.as_deref().map(hash_input);

    let content_kind = match (
        current_exists,
        current_text.is_some(),
        proposed_text.is_some(),
    ) {
        (true, true, _) => WritePlanContentKind::Text,
        (true, false, _) => WritePlanContentKind::Binary,
        (false, _, true) => WritePlanContentKind::Text,
        (false, _, false) => WritePlanContentKind::Missing,
    };

    if let Some(proposed_text) = proposed_text {
        let proposed_scan_report = scan_text(proposed_text, SecretScanMode::Block);
        if proposed_scan_report.raw_secret_present {
            return WritePlanPreviewData {
                diff_preview: None,
                diff_preview_truncated: false,
                diff_preview_line_count: 0,
                diff_preview_max_lines,
                proposed_content_hash,
                current_content_hash,
                content_kind,
                preview_mode: WritePlanPreviewMode::Unavailable,
                secret_scan_report: proposed_scan_report,
            };
        }
    }

    let Some(proposed_text) = proposed_text else {
        return WritePlanPreviewData {
            diff_preview: None,
            diff_preview_truncated: false,
            diff_preview_line_count: 0,
            diff_preview_max_lines,
            proposed_content_hash,
            current_content_hash,
            content_kind,
            preview_mode: WritePlanPreviewMode::Unavailable,
            secret_scan_report: scan_text("", SecretScanMode::Redact),
        };
    };

    if current_exists {
        let Some(current_text) = current_text else {
            return WritePlanPreviewData {
                diff_preview: None,
                diff_preview_truncated: false,
                diff_preview_line_count: 0,
                diff_preview_max_lines,
                proposed_content_hash,
                current_content_hash,
                content_kind: WritePlanContentKind::Binary,
                preview_mode: WritePlanPreviewMode::NonTextTarget,
                secret_scan_report: scan_text("", SecretScanMode::Redact),
            };
        };

        let preview_lines =
            build_replace_preview_lines(relative_path, &current_text, proposed_text);
        let (diff_preview, diff_preview_truncated, diff_preview_line_count, secret_scan_report) =
            finalize_preview(preview_lines, diff_preview_max_lines);
        return WritePlanPreviewData {
            diff_preview,
            diff_preview_truncated,
            diff_preview_line_count,
            diff_preview_max_lines,
            proposed_content_hash,
            current_content_hash,
            content_kind: WritePlanContentKind::Text,
            preview_mode: WritePlanPreviewMode::ReplacePreview,
            secret_scan_report,
        };
    }

    let preview_lines = build_create_preview_lines(relative_path, proposed_text);
    let (diff_preview, diff_preview_truncated, diff_preview_line_count, secret_scan_report) =
        finalize_preview(preview_lines, diff_preview_max_lines);
    WritePlanPreviewData {
        diff_preview,
        diff_preview_truncated,
        diff_preview_line_count,
        diff_preview_max_lines,
        proposed_content_hash,
        current_content_hash,
        content_kind: WritePlanContentKind::Text,
        preview_mode: WritePlanPreviewMode::CreatePreview,
        secret_scan_report,
    }
}

fn write_plan_secret_scan_status(report: &SecretScanReport) -> WritePlanSecretScanStatus {
    match report.status {
        SecretScanStatus::Clean => WritePlanSecretScanStatus::Clean,
        SecretScanStatus::Blocked => WritePlanSecretScanStatus::BlockedSecretContent,
        SecretScanStatus::Redacted => WritePlanSecretScanStatus::RedactedSecretContent,
    }
}

fn sanitize_preview_line_limit(limit: usize) -> usize {
    if limit == 0 {
        DEFAULT_DIFF_PREVIEW_MAX_LINES
    } else {
        limit
    }
}

fn read_text_file(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn build_replace_preview_lines(
    relative_path: &str,
    current_text: &str,
    proposed_text: &str,
) -> Vec<String> {
    let current_lines = split_text_lines(current_text);
    let proposed_lines = split_text_lines(proposed_text);
    let mut preview_lines = vec![
        format!("--- a/{relative_path}"),
        format!("+++ b/{relative_path}"),
        format!(
            "@@ -1,{} +1,{} @@",
            current_lines.len(),
            proposed_lines.len()
        ),
    ];
    preview_lines.extend(current_lines.into_iter().map(|line| format!("-{line}")));
    preview_lines.extend(proposed_lines.into_iter().map(|line| format!("+{line}")));
    preview_lines
}

fn build_create_preview_lines(relative_path: &str, proposed_text: &str) -> Vec<String> {
    let proposed_lines = split_text_lines(proposed_text);
    let mut preview_lines = vec![
        "--- /dev/null".to_string(),
        format!("+++ b/{relative_path}"),
        format!("@@ -0,0 +1,{} @@", proposed_lines.len()),
    ];
    preview_lines.extend(proposed_lines.into_iter().map(|line| format!("+{line}")));
    preview_lines
}

fn split_text_lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        Vec::new()
    } else {
        text.lines().map(|line| line.to_string()).collect()
    }
}

fn finalize_preview(
    preview_lines: Vec<String>,
    max_lines: usize,
) -> (Option<String>, bool, usize, SecretScanReport) {
    if preview_lines.is_empty() {
        return (None, false, 0, scan_text("", SecretScanMode::Redact));
    }

    let truncated = preview_lines.len() > max_lines;
    let mut bounded_lines = if truncated {
        preview_lines[..max_lines].to_vec()
    } else {
        preview_lines
    };

    if truncated && max_lines > 0 {
        bounded_lines[max_lines - 1] =
            format!("... diff preview truncated to {max_lines} lines ...");
    }

    let line_count = bounded_lines.len();
    let preview_text = bounded_lines.join("\n");
    let secret_scan_report = scan_text(&preview_text, SecretScanMode::Redact);
    (
        Some(secret_scan_report.redacted_preview.clone()),
        truncated,
        line_count,
        secret_scan_report,
    )
}

pub fn evaluate_path_policy(project_root: &Path, requested_path: &str) -> WritePlanPathPolicy {
    let project_root_display = project_root.display().to_string();
    let trimmed = requested_path.trim();
    if trimmed.is_empty() {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedEmptyPath,
            normalized_relative_path: None,
            project_root_display,
            blocked_reason: Some("target path is empty".to_string()),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    let requested = Path::new(trimmed);
    if requested.is_absolute() {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedAbsolutePath,
            normalized_relative_path: None,
            project_root_display,
            blocked_reason: Some(
                "absolute target paths are blocked for dry-run write planning".to_string(),
            ),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    let mut normalized = PathBuf::new();
    for component in requested.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return WritePlanPathPolicy {
                    status: WritePlanPathPolicyStatus::BlockedParentTraversal,
                    normalized_relative_path: None,
                    project_root_display,
                    blocked_reason: Some(
                        "parent traversal is blocked for dry-run write planning".to_string(),
                    ),
                    target_exists: false,
                    safe_parent_exists: false,
                    parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
                    symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
                };
            }
            _ => {
                return WritePlanPathPolicy {
                    status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                    normalized_relative_path: None,
                    project_root_display,
                    blocked_reason: Some(
                        "target path contains invalid path components".to_string(),
                    ),
                    target_exists: false,
                    safe_parent_exists: false,
                    parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
                    symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
                };
            }
        }
    }

    if normalized.as_os_str().is_empty() {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedEmptyPath,
            normalized_relative_path: None,
            project_root_display,
            blocked_reason: Some("target path resolves to an empty relative path".to_string()),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    let normalized_display = normalized.to_string_lossy().to_string();

    if path_has_generated_dir(&normalized) {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath,
            normalized_relative_path: Some(normalized_display),
            project_root_display,
            blocked_reason: Some(
                "generated artifact paths are blocked for dry-run write planning".to_string(),
            ),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    if is_sensitive_filename(&normalized) {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedSensitivePath,
            normalized_relative_path: Some(normalized_display),
            project_root_display,
            blocked_reason: Some(
                "sensitive or secret-bearing paths are blocked for dry-run write planning"
                    .to_string(),
            ),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::NotChecked,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    let normalized_relative_path = Some(normalized_display);
    let candidate = project_root.join(&normalized);
    let canonical_root = match std::fs::canonicalize(project_root) {
        Ok(canonical_root) => canonical_root,
        Err(_) => {
            return WritePlanPathPolicy {
                status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                normalized_relative_path,
                project_root_display,
                blocked_reason: Some("project root could not be resolved safely".to_string()),
                target_exists: false,
                safe_parent_exists: false,
                parent_policy_status: WritePlanParentPolicyStatus::CanonicalizationFailed,
                symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
            };
        }
    };

    let target_exists = path_exists_or_symlink(&candidate);
    if target_exists {
        return match std::fs::canonicalize(&candidate) {
            Ok(canonical_candidate) if canonical_candidate.starts_with(&canonical_root) => {
                WritePlanPathPolicy {
                    status: WritePlanPathPolicyStatus::Allowed,
                    normalized_relative_path,
                    project_root_display,
                    blocked_reason: None,
                    target_exists: true,
                    safe_parent_exists: true,
                    parent_policy_status: WritePlanParentPolicyStatus::SafeExistingParent,
                    symlink_boundary_status: WritePlanSymlinkBoundaryStatus::InsideProjectRoot,
                }
            }
            Ok(_) => WritePlanPathPolicy {
                status: WritePlanPathPolicyStatus::BlockedOutsideProjectRoot,
                normalized_relative_path,
                project_root_display,
                blocked_reason: Some("target path resolves outside the project root".to_string()),
                target_exists: true,
                safe_parent_exists: false,
                parent_policy_status: WritePlanParentPolicyStatus::EscapesProjectRoot,
                symlink_boundary_status: WritePlanSymlinkBoundaryStatus::EscapesProjectRoot,
            },
            Err(_) => WritePlanPathPolicy {
                status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                normalized_relative_path,
                project_root_display,
                blocked_reason: Some("target path could not be resolved safely".to_string()),
                target_exists: true,
                safe_parent_exists: false,
                parent_policy_status: WritePlanParentPolicyStatus::CanonicalizationFailed,
                symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
            },
        };
    }

    let parent = candidate.parent().unwrap_or(project_root);
    if !path_exists_or_symlink(parent) {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedMissingParent,
            normalized_relative_path,
            project_root_display,
            blocked_reason: Some(
                "target parent does not exist; dry-run write planning requires an existing safe parent"
                    .to_string(),
            ),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::MissingParent,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        };
    }

    match std::fs::canonicalize(parent) {
        Ok(canonical_parent) if canonical_parent.starts_with(&canonical_root) => WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::Allowed,
            normalized_relative_path,
            project_root_display,
            blocked_reason: None,
            target_exists: false,
            safe_parent_exists: true,
            parent_policy_status: WritePlanParentPolicyStatus::SafeExistingParent,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::InsideProjectRoot,
        },
        Ok(_) => WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedOutsideProjectRoot,
            normalized_relative_path,
            project_root_display,
            blocked_reason: Some(
                "target parent resolves outside the project root; write planning cannot cross a symlink boundary"
                    .to_string(),
            ),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::EscapesProjectRoot,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::EscapesProjectRoot,
        },
        Err(_) => WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedInvalidPath,
            normalized_relative_path,
            project_root_display,
            blocked_reason: Some("target parent could not be resolved safely".to_string()),
            target_exists: false,
            safe_parent_exists: false,
            parent_policy_status: WritePlanParentPolicyStatus::CanonicalizationFailed,
            symlink_boundary_status: WritePlanSymlinkBoundaryStatus::NotChecked,
        },
    }
}

fn path_exists_or_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn path_has_generated_dir(path: &Path) -> bool {
    path.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .map(|part| GENERATED_DIRS.contains(&part))
            .unwrap_or(false)
    })
}

fn is_sensitive_filename(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|part| part.to_str()) else {
        return false;
    };
    if SENSITIVE_EXACT_FILES.contains(&name) {
        return true;
    }
    if name.starts_with(".env.") {
        return true;
    }
    SENSITIVE_SUFFIXES
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn sample_request(path: &str) -> WritePlanRequest {
        WritePlanRequest {
            requested_by: "cli.tools.write_plan".to_string(),
            operation_kind: WritePlanOperationKind::Replace,
            target_path_display: path.to_string(),
            summary: "replace content in dry-run only mode".to_string(),
            proposed_text: None,
            max_preview_lines: DEFAULT_DIFF_PREVIEW_MAX_LINES,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Clean,
        }
    }

    #[test]
    fn execution_disabled_by_default() {
        let plan = WritePlan::default();
        assert!(!plan.execution_enabled);
        assert!(!plan.is_executable);
        assert!(!plan.write_tools_enabled);
    }

    #[test]
    fn safe_relative_path_is_allowed() {
        let root = temp_root();
        let readme = root.path().join("README.md");
        std::fs::write(&readme, "hello").unwrap();

        let plan = build_dry_run_write_plan(root.path(), sample_request("README.md"));
        assert_eq!(plan.path_policy.status, WritePlanPathPolicyStatus::Allowed);
        assert_eq!(plan.approval_required, WritePlanApproval::DryRunPlan);
        assert!(!plan.execution_enabled);
        assert_eq!(
            plan.operations[0].current_content_hash,
            Some(hash_input("hello"))
        );
    }

    #[test]
    fn dangerous_env_path_is_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request(".env"));
        assert_eq!(
            plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedSensitivePath
        );
        assert_eq!(
            plan.approval_required,
            WritePlanApproval::ReleaseModeBlocked
        );
    }

    #[test]
    fn private_key_paths_are_blocked() {
        let root = temp_root();
        let key_plan = build_dry_run_write_plan(root.path(), sample_request("keys/id_rsa"));
        assert_eq!(
            key_plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedSensitivePath
        );

        let pem_plan = build_dry_run_write_plan(root.path(), sample_request("keys/server.pem"));
        assert_eq!(
            pem_plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedSensitivePath
        );
    }

    #[test]
    fn absolute_paths_are_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request("/tmp/unsafe.txt"));
        assert_eq!(
            plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedAbsolutePath
        );
    }

    #[test]
    fn parent_traversal_is_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request("../outside.txt"));
        assert_eq!(
            plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedParentTraversal
        );
    }

    #[test]
    fn generated_artifact_paths_are_blocked() {
        let root = temp_root();
        let artifacts_plan =
            build_dry_run_write_plan(root.path(), sample_request("artifacts/logs/output.log"));
        assert_eq!(
            artifacts_plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath
        );

        let build_plan = build_dry_run_write_plan(root.path(), sample_request("build/output.txt"));
        assert_eq!(
            build_plan.path_policy.status,
            WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath
        );
    }

    #[cfg(unix)]
    #[test]
    fn path_policy_blocks_existing_symlink_target_outside_root() {
        use std::os::unix::fs::symlink;

        let root = temp_root();
        let outside = temp_root();
        let outside_file = outside.path().join("secret.txt");
        std::fs::write(&outside_file, "secret").unwrap();
        symlink(&outside_file, root.path().join("escape-link")).unwrap();

        let policy = evaluate_path_policy(root.path(), "escape-link");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedOutsideProjectRoot
        );
        assert!(policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::EscapesProjectRoot
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::EscapesProjectRoot
        );
    }

    #[cfg(unix)]
    #[test]
    fn path_policy_blocks_missing_target_under_symlinked_parent_outside_root() {
        use std::os::unix::fs::symlink;

        let root = temp_root();
        let outside = temp_root();
        let outside_dir = outside.path().join("outside-dir");
        std::fs::create_dir_all(&outside_dir).unwrap();
        symlink(&outside_dir, root.path().join("escape-dir")).unwrap();

        let policy = evaluate_path_policy(root.path(), "escape-dir/new.txt");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedOutsideProjectRoot
        );
        assert!(!policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::EscapesProjectRoot
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::EscapesProjectRoot
        );
    }

    #[test]
    fn path_policy_allows_missing_target_with_existing_safe_parent() {
        let root = temp_root();
        std::fs::create_dir_all(root.path().join("notes")).unwrap();

        let policy = evaluate_path_policy(root.path(), "notes/todo.txt");

        assert_eq!(policy.status, WritePlanPathPolicyStatus::Allowed);
        assert!(!policy.target_exists);
        assert!(policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::SafeExistingParent
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::InsideProjectRoot
        );
    }

    #[test]
    fn path_policy_blocks_missing_parent_separately() {
        let root = temp_root();
        let policy = evaluate_path_policy(root.path(), "missing/todo.txt");

        assert_eq!(
            policy.status,
            WritePlanPathPolicyStatus::BlockedMissingParent
        );
        assert!(!policy.target_exists);
        assert!(!policy.safe_parent_exists);
        assert_eq!(
            policy.parent_policy_status,
            WritePlanParentPolicyStatus::MissingParent
        );
        assert_eq!(
            policy.symlink_boundary_status,
            WritePlanSymlinkBoundaryStatus::NotChecked
        );
    }
}
