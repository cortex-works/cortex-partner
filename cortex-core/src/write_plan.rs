use std::path::{Component, Path, PathBuf};

use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::valve::hash_input;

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
    BlockedEmptyPath,
    BlockedInvalidPath,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanSecretScanStatus {
    NotScanned,
    Clean,
    BlockedSensitivePath,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePlanDirtyTreePolicyStatus {
    Unknown,
    Clean,
    Dirty,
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
    pub current_hash_optional: Option<String>,
    pub proposed_hash_optional: Option<String>,
    pub diff_preview_optional: Option<String>,
    pub risk_level: WritePlanRisk,
    pub approval_required: WritePlanApproval,
    pub is_executable: bool,
    pub execution_enabled: bool,
    pub blocked_reason: Option<String>,
    pub summary: String,
    pub safety_report: WritePlanSafetyReport,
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
    pub path_policy: WritePlanPathPolicy,
    pub safety_report: WritePlanSafetyReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePlanRequest {
    pub requested_by: String,
    pub operation_kind: WritePlanOperationKind,
    pub target_path_display: String,
    pub summary: String,
    pub diff_preview_optional: Option<String>,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
}

impl Default for WritePlanRequest {
    fn default() -> Self {
        Self {
            requested_by: "unknown".to_string(),
            operation_kind: WritePlanOperationKind::Replace,
            target_path_display: "README.md".to_string(),
            summary: "dry-run write plan".to_string(),
            diff_preview_optional: None,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
        }
    }
}

impl Default for WritePlan {
    fn default() -> Self {
        let safety_report = WritePlanSafetyReport {
            safety_findings: Vec::new(),
            secret_scan_status: WritePlanSecretScanStatus::NotScanned,
            path_policy_status: WritePlanPathPolicyStatus::BlockedInvalidPath,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
            rollback_hint: "Execution disabled; rollback not applicable.".to_string(),
        };
        Self {
            plan_id: Uuid::new_v4().to_string(),
            created_at: Utc::now().to_rfc3339(),
            requested_by: "unknown".to_string(),
            operations: Vec::new(),
            risk_level: WritePlanRisk::High,
            approval_required: WritePlanApproval::DryRunPlan,
            is_executable: false,
            execution_enabled: false,
            blocked_reason: Some("dry-run only".to_string()),
            write_tools_enabled: false,
            path_policy: WritePlanPathPolicy {
                status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                normalized_relative_path: None,
                project_root_display: ".".to_string(),
                blocked_reason: Some("dry-run only".to_string()),
            },
            safety_report,
        }
    }
}

pub fn build_dry_run_write_plan(project_root: &Path, request: WritePlanRequest) -> WritePlan {
    let requested_by = request.requested_by.clone();
    let path_policy = evaluate_path_policy(project_root, &request.target_path_display);
    let blocked_reason = path_policy.blocked_reason.clone();
    let allowed = matches!(path_policy.status, WritePlanPathPolicyStatus::Allowed);
    let current_hash_optional = path_policy
        .normalized_relative_path
        .as_deref()
        .and_then(|relative| compute_existing_hash(project_root, relative));
    let secret_scan_status = match path_policy.status {
        WritePlanPathPolicyStatus::BlockedSensitivePath => WritePlanSecretScanStatus::BlockedSensitivePath,
        WritePlanPathPolicyStatus::Allowed => WritePlanSecretScanStatus::Clean,
        _ => WritePlanSecretScanStatus::NotScanned,
    };

    let safety_findings = build_safety_findings(&path_policy, request.dirty_tree_policy_status.clone());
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
        dirty_tree_policy_status: request.dirty_tree_policy_status.clone(),
        rollback_hint: rollback_hint.clone(),
    };

    let operation = WritePlanOperation {
        operation_kind: request.operation_kind,
        target_path: path_policy
            .normalized_relative_path
            .clone()
            .unwrap_or_else(|| request.target_path_display.clone()),
        target_path_display: request.target_path_display,
        current_hash_optional,
        proposed_hash_optional: None,
        diff_preview_optional: request.diff_preview_optional,
        risk_level: risk_level.clone(),
        approval_required: approval_required.clone(),
        is_executable: false,
        execution_enabled: false,
        blocked_reason: blocked_reason.clone(),
        summary: request.summary,
        safety_report: safety_report.clone(),
    };

    WritePlan {
        plan_id: Uuid::new_v4().to_string(),
        created_at: Utc::now().to_rfc3339(),
        requested_by,
        operations: vec![operation],
        risk_level,
        approval_required,
        is_executable: false,
        execution_enabled: false,
        blocked_reason,
        write_tools_enabled: false,
        path_policy,
        safety_report,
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
    if matches!(dirty_tree_policy_status, WritePlanDirtyTreePolicyStatus::Dirty) {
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
        WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath => "BLOCKED_GENERATED_ARTIFACT_PATH",
        WritePlanPathPolicyStatus::BlockedOutsideProjectRoot => "BLOCKED_OUTSIDE_PROJECT_ROOT",
        WritePlanPathPolicyStatus::BlockedEmptyPath => "BLOCKED_EMPTY_PATH",
        WritePlanPathPolicyStatus::BlockedInvalidPath => "BLOCKED_INVALID_PATH",
    }
}

fn compute_existing_hash(project_root: &Path, relative_path: &str) -> Option<String> {
    let full_path = project_root.join(relative_path);
    let bytes = std::fs::read(full_path).ok()?;
    let content = String::from_utf8_lossy(&bytes);
    Some(hash_input(content.as_ref()))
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
        };
    }

    let requested = Path::new(trimmed);
    if requested.is_absolute() {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedAbsolutePath,
            normalized_relative_path: None,
            project_root_display,
            blocked_reason: Some("absolute target paths are blocked for dry-run write planning".to_string()),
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
                    blocked_reason: Some("parent traversal is blocked for dry-run write planning".to_string()),
                };
            }
            _ => {
                return WritePlanPathPolicy {
                    status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                    normalized_relative_path: None,
                    project_root_display,
                    blocked_reason: Some("target path contains invalid path components".to_string()),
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
        };
    }

    if path_has_generated_dir(&normalized) {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath,
            normalized_relative_path: Some(normalized.to_string_lossy().to_string()),
            project_root_display,
            blocked_reason: Some("generated artifact paths are blocked for dry-run write planning".to_string()),
        };
    }

    if is_sensitive_filename(&normalized) {
        return WritePlanPathPolicy {
            status: WritePlanPathPolicyStatus::BlockedSensitivePath,
            normalized_relative_path: Some(normalized.to_string_lossy().to_string()),
            project_root_display,
            blocked_reason: Some("sensitive or secret-bearing paths are blocked for dry-run write planning".to_string()),
        };
    }

    let candidate = project_root.join(&normalized);
    if let Ok(canonical_root) = std::fs::canonicalize(project_root) {
        if candidate.exists() {
            match std::fs::canonicalize(&candidate) {
                Ok(canonical_candidate) if !canonical_candidate.starts_with(&canonical_root) => {
                    return WritePlanPathPolicy {
                        status: WritePlanPathPolicyStatus::BlockedOutsideProjectRoot,
                        normalized_relative_path: Some(normalized.to_string_lossy().to_string()),
                        project_root_display,
                        blocked_reason: Some("target path resolves outside the project root".to_string()),
                    };
                }
                Ok(_) => {}
                Err(_) => {
                    return WritePlanPathPolicy {
                        status: WritePlanPathPolicyStatus::BlockedInvalidPath,
                        normalized_relative_path: Some(normalized.to_string_lossy().to_string()),
                        project_root_display,
                        blocked_reason: Some("target path could not be resolved safely".to_string()),
                    };
                }
            }
        }
    }

    WritePlanPathPolicy {
        status: WritePlanPathPolicyStatus::Allowed,
        normalized_relative_path: Some(normalized.to_string_lossy().to_string()),
        project_root_display,
        blocked_reason: None,
    }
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
    SENSITIVE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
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
            diff_preview_optional: None,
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
        assert_eq!(plan.operations[0].current_hash_optional, Some(hash_input("hello")));
    }

    #[test]
    fn dangerous_env_path_is_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request(".env"));
        assert_eq!(plan.path_policy.status, WritePlanPathPolicyStatus::BlockedSensitivePath);
        assert_eq!(plan.approval_required, WritePlanApproval::ReleaseModeBlocked);
    }

    #[test]
    fn private_key_paths_are_blocked() {
        let root = temp_root();
        let key_plan = build_dry_run_write_plan(root.path(), sample_request("keys/id_rsa"));
        assert_eq!(key_plan.path_policy.status, WritePlanPathPolicyStatus::BlockedSensitivePath);

        let pem_plan = build_dry_run_write_plan(root.path(), sample_request("keys/server.pem"));
        assert_eq!(pem_plan.path_policy.status, WritePlanPathPolicyStatus::BlockedSensitivePath);
    }

    #[test]
    fn absolute_paths_are_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request("/tmp/unsafe.txt"));
        assert_eq!(plan.path_policy.status, WritePlanPathPolicyStatus::BlockedAbsolutePath);
    }

    #[test]
    fn parent_traversal_is_blocked() {
        let root = temp_root();
        let plan = build_dry_run_write_plan(root.path(), sample_request("../outside.txt"));
        assert_eq!(plan.path_policy.status, WritePlanPathPolicyStatus::BlockedParentTraversal);
    }

    #[test]
    fn generated_artifact_paths_are_blocked() {
        let root = temp_root();
        let artifacts_plan = build_dry_run_write_plan(root.path(), sample_request("artifacts/logs/output.log"));
        assert_eq!(artifacts_plan.path_policy.status, WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath);

        let build_plan = build_dry_run_write_plan(root.path(), sample_request("build/output.txt"));
        assert_eq!(build_plan.path_policy.status, WritePlanPathPolicyStatus::BlockedGeneratedArtifactPath);
    }
}