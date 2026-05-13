use std::{
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    secret_scan::{SecretScanMode, SecretScanStatus, scan_text},
    valve::hash_input,
    write_approval::WriteApprovalScope,
    write_recovery::{WriteRecoveryPacket, WriteRecoveryStatus},
};

const SENSITIVE_EXACT_FILES: &[&str] = &[".env", "id_rsa", "id_ed25519"];
const SENSITIVE_SUFFIXES: &[&str] = &[".key", ".pem"];
const SENSITIVE_COMPONENT_MARKERS: &[&str] = &[".ssh", "ssh", "private-key", "secret"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FixtureExecutorOperation {
    CreateFile,
    ReplaceFile,
    Unsupported,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FixtureExecutorState {
    AppliedFixtureOnly,
    RolledBackFixtureOnly,
    Blocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FixtureExecutorBlockerCode {
    FixtureRootMustBeAbsolute,
    FixtureRootMissing,
    FixtureRootInsideRepository,
    RepoRootInvalid,
    MissingTargetPath,
    TargetPathOutsideFixtureRoot,
    UnsupportedOperation,
    OperationMismatch,
    SymlinkTraversalBlocked,
    SensitivePathBlocked,
    SecretContentBlocked,
    MissingRecoveryPacket,
    RecoveryPacketMismatch,
    AuditLedgerUnavailable,
    ProductionExecutionUnavailable,
    PreflightBlocked,
    ConfirmationBlocked,
    ApprovalRequired,
    ApprovalScopeInvalid,
    MissingProposedText,
    InvalidExecutionId,
    SnapshotWriteFailed,
    FixtureWriteFailed,
    ApplyResultInvalid,
    RollbackFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FixtureExecutorBlocker {
    pub code: FixtureExecutorBlockerCode,
    pub message: String,
}

impl FixtureExecutorBlocker {
    pub fn new(code: FixtureExecutorBlockerCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FixtureExecutorMutationSummary {
    pub operation: FixtureExecutorOperation,
    pub target_path: String,
    pub fixture_path: String,
    pub snapshot_path: Option<String>,
    pub original_content_hash: Option<String>,
    pub content_hash_after: Option<String>,
    pub created_file: bool,
    pub replaced_file: bool,
    pub restored_file: bool,
    pub deleted_file: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FixtureExecutorRequest {
    pub request_id: String,
    pub plan_id: String,
    pub execution_id: String,
    pub repo_root: String,
    pub fixture_root: String,
    pub operation: FixtureExecutorOperation,
    pub target_path: String,
    pub proposed_text: Option<String>,
    pub preflight_passed: bool,
    pub confirmation_passed: bool,
    pub approval_token_id: Option<String>,
    pub approval_scope: WriteApprovalScope,
    pub approval_fixture_only: bool,
    pub recovery_packet: Option<WriteRecoveryPacket>,
    pub audit_storage_available: bool,
    pub production_mode: bool,
}

impl Default for FixtureExecutorRequest {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            plan_id: "unknown-plan".to_string(),
            execution_id: String::new(),
            repo_root: ".".to_string(),
            fixture_root: ".".to_string(),
            operation: FixtureExecutorOperation::Unsupported,
            target_path: String::new(),
            proposed_text: None,
            preflight_passed: false,
            confirmation_passed: false,
            approval_token_id: None,
            approval_scope: WriteApprovalScope::FixtureOnly,
            approval_fixture_only: true,
            recovery_packet: None,
            audit_storage_available: false,
            production_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FixtureExecutorResult {
    pub request_id: String,
    pub plan_id: String,
    pub execution_id: String,
    pub state: FixtureExecutorState,
    pub operation: FixtureExecutorOperation,
    pub fixture_root: String,
    pub target_path: String,
    pub repo_mutation: bool,
    pub production_execution: bool,
    pub recovery_handle_id: Option<String>,
    pub audit_event_ids: Vec<String>,
    pub mutation_summary: Option<FixtureExecutorMutationSummary>,
    pub blockers: Vec<FixtureExecutorBlocker>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct FixtureExecutorStatus {
    pub cli_apply_available: bool,
    pub cli_rollback_available: bool,
    pub temp_fixture_root_only: bool,
    pub repo_root_write_allowed: bool,
    pub production_execution_allowed: bool,
}

impl FixtureExecutorResult {
    fn from_request(request: &FixtureExecutorRequest) -> Self {
        Self {
            request_id: request.request_id.clone(),
            plan_id: request.plan_id.clone(),
            execution_id: request.execution_id.clone(),
            state: FixtureExecutorState::Blocked,
            operation: request.operation,
            fixture_root: request.fixture_root.clone(),
            target_path: request.target_path.clone(),
            repo_mutation: false,
            production_execution: false,
            recovery_handle_id: None,
            audit_event_ids: Vec::new(),
            mutation_summary: None,
            blockers: Vec::new(),
            blocked_reason: None,
        }
    }
}

pub fn build_fixture_executor_status() -> FixtureExecutorStatus {
    FixtureExecutorStatus {
        cli_apply_available: true,
        cli_rollback_available: true,
        temp_fixture_root_only: true,
        repo_root_write_allowed: false,
        production_execution_allowed: false,
    }
}

pub fn execute_fixture_executor_request(request: &FixtureExecutorRequest) -> FixtureExecutorResult {
    let mut result = FixtureExecutorResult::from_request(request);
    let mut blockers = Vec::new();

    if request.execution_id.trim().is_empty() {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::InvalidExecutionId,
            "fixture executor requires a non-empty execution id",
        ));
    }

    if request.production_mode {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::ProductionExecutionUnavailable,
            "fixture executor remains unavailable for production execution",
        ));
    }

    if !request.preflight_passed {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::PreflightBlocked,
            "fixture executor requires a passing preflight decision before mutation",
        ));
    }

    if !request.confirmation_passed {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::ConfirmationBlocked,
            "fixture executor requires an accepted fixture-only confirmation before mutation",
        ));
    }

    if request
        .approval_token_id
        .as_deref()
        .is_none_or(|value| value.trim().is_empty())
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::ApprovalRequired,
            "fixture executor requires a fixture-only approval token before mutation",
        ));
    }

    if !matches!(request.approval_scope, WriteApprovalScope::FixtureOnly)
        || !request.approval_fixture_only
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::ApprovalScopeInvalid,
            "fixture executor accepts only fixture-only approval scope",
        ));
    }

    if !request.audit_storage_available {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::AuditLedgerUnavailable,
            "fixture executor requires audit ledger availability before mutation",
        ));
    }

    if request.target_path.trim().is_empty() {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::MissingTargetPath,
            "fixture executor requires a non-empty target path",
        ));
    }

    if !request.fixture_root.trim().is_empty() && !Path::new(&request.fixture_root).is_absolute() {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::FixtureRootMustBeAbsolute,
            "fixture executor requires an absolute fixture root",
        ));
    }

    if fixture_root_is_symlink(Path::new(&request.fixture_root)) {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::SymlinkTraversalBlocked,
            "fixture executor blocks symlinked fixture roots",
        ));
    }

    let repo_root = match canonicalize_existing_dir(Path::new(&request.repo_root)) {
        Some(path) => path,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RepoRootInvalid,
                "fixture executor could not resolve the repository root safely",
            ));
            PathBuf::new()
        }
    };

    let fixture_root = match canonicalize_existing_dir(Path::new(&request.fixture_root)) {
        Some(path) => path,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::FixtureRootMissing,
                "fixture executor requires an existing fixture root directory",
            ));
            PathBuf::new()
        }
    };

    if !repo_root.as_os_str().is_empty()
        && !fixture_root.as_os_str().is_empty()
        && (fixture_root == repo_root || fixture_root.starts_with(&repo_root))
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::FixtureRootInsideRepository,
            "fixture executor requires the fixture root to stay outside the repository root",
        ));
    }

    if target_path_is_sensitive(&request.target_path) {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::SensitivePathBlocked,
            "fixture executor blocks secret-like target paths under fixture roots",
        ));
    }

    let fixture_path = match join_under_root(&fixture_root, &request.target_path) {
        Some(path) => path,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::TargetPathOutsideFixtureRoot,
                "fixture executor target path must stay under the fixture root",
            ));
            PathBuf::new()
        }
    };
    let repo_target_path = match join_under_root(&repo_root, &request.target_path) {
        Some(path) => path,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::TargetPathOutsideFixtureRoot,
                "fixture executor target path must resolve under the repository root",
            ));
            PathBuf::new()
        }
    };

    if !fixture_root.as_os_str().is_empty()
        && let Err(blocker) = ensure_no_symlink_traversal(&fixture_root, &request.target_path)
    {
        blockers.push(blocker);
    }
    if !repo_root.as_os_str().is_empty()
        && let Err(blocker) = ensure_no_symlink_traversal(&repo_root, &request.target_path)
    {
        blockers.push(blocker);
    }

    match request.operation {
        FixtureExecutorOperation::CreateFile | FixtureExecutorOperation::ReplaceFile => {}
        FixtureExecutorOperation::Unsupported => blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::UnsupportedOperation,
            "fixture executor supports only create_file and replace_file operations",
        )),
    }

    let proposed_text = match request.proposed_text.as_deref() {
        Some(value) => value,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::MissingProposedText,
                "fixture executor requires stored proposed text before mutation",
            ));
            ""
        }
    };

    if !proposed_text.is_empty()
        && !matches!(
            scan_text(proposed_text, SecretScanMode::Block).status,
            SecretScanStatus::Clean
        )
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::SecretContentBlocked,
            "fixture executor blocks proposed content flagged by the secret scanner",
        ));
    }

    let recovery_packet = match request.recovery_packet.as_ref() {
        Some(packet) => packet,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::MissingRecoveryPacket,
                "fixture executor requires a recovery packet before mutation",
            ));
            return finalize_blocked_result(result, blockers);
        }
    };

    let recovery_validation =
        validate_recovery_packet(recovery_packet, request, &repo_root, &fixture_root);
    if let Err(blocker) = recovery_validation.as_ref() {
        blockers.push(blocker.clone());
    }

    let target_exists = repo_target_path.is_file();
    match request.operation {
        FixtureExecutorOperation::CreateFile if target_exists => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::OperationMismatch,
                "fixture executor create_file requires the repo target to be absent",
            ))
        }
        FixtureExecutorOperation::ReplaceFile if !target_exists => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::OperationMismatch,
                "fixture executor replace_file requires the repo target to exist",
            ))
        }
        _ => {}
    }

    if !blockers.is_empty() {
        return finalize_blocked_result(result, blockers);
    }

    let recovery_validation = recovery_validation.expect("checked above");
    let rollback_handle = &recovery_packet.rollback_handle;
    let original_content = fs::read_to_string(&repo_target_path).ok();
    let original_content_hash = original_content.as_deref().map(hash_input);

    if let Some(parent) = fixture_path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        return finalize_blocked_result(
            result,
            vec![FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::FixtureWriteFailed,
                format!("fixture executor failed to prepare fixture directories: {error}"),
            )],
        );
    }

    if let Some(content) = original_content.as_deref() {
        let Some(snapshot_path) = recovery_validation.snapshot_path.as_ref() else {
            return finalize_blocked_result(
                result,
                vec![FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                    "fixture executor requires a snapshot path for replace_file recovery",
                )],
            );
        };

        if let Some(parent) = snapshot_path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            return finalize_blocked_result(
                result,
                vec![FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::SnapshotWriteFailed,
                    format!("fixture executor failed to prepare snapshot directories: {error}"),
                )],
            );
        }

        if let Err(error) = fs::write(snapshot_path, content) {
            return finalize_blocked_result(
                result,
                vec![FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::SnapshotWriteFailed,
                    format!("fixture executor failed to write the recovery snapshot: {error}"),
                )],
            );
        }
    }

    if let Err(error) = fs::write(&fixture_path, proposed_text) {
        return finalize_blocked_result(
            result,
            vec![FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::FixtureWriteFailed,
                format!("fixture executor failed to write fixture content: {error}"),
            )],
        );
    }

    result.state = FixtureExecutorState::AppliedFixtureOnly;
    result.fixture_root = fixture_root.display().to_string();
    result.recovery_handle_id = Some(rollback_handle.rollback_id.clone());
    result.mutation_summary = Some(FixtureExecutorMutationSummary {
        operation: request.operation,
        target_path: request.target_path.clone(),
        fixture_path: fixture_path.display().to_string(),
        snapshot_path: recovery_validation
            .snapshot_path
            .as_ref()
            .map(|path| path.display().to_string()),
        original_content_hash,
        content_hash_after: Some(hash_input(proposed_text)),
        created_file: matches!(request.operation, FixtureExecutorOperation::CreateFile),
        replaced_file: matches!(request.operation, FixtureExecutorOperation::ReplaceFile),
        restored_file: false,
        deleted_file: false,
    });
    result
}

pub fn rollback_fixture_executor_result(
    apply_result: &FixtureExecutorResult,
    recovery_packet: &WriteRecoveryPacket,
    fixture_root: &Path,
) -> FixtureExecutorResult {
    let mut result = apply_result.clone();
    result.state = FixtureExecutorState::Blocked;
    result.repo_mutation = false;
    result.production_execution = false;
    result.audit_event_ids.clear();
    result.blockers.clear();
    result.blocked_reason = None;

    let mut blockers = Vec::new();
    if !matches!(apply_result.state, FixtureExecutorState::AppliedFixtureOnly) {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::ApplyResultInvalid,
            "fixture rollback requires an applied fixture-only result",
        ));
    }

    if !fixture_root.is_absolute() {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::FixtureRootMustBeAbsolute,
            "fixture rollback requires an absolute fixture root",
        ));
    }

    let repo_root =
        match canonicalize_existing_dir(Path::new(&recovery_packet.rollback_handle.repo_root)) {
            Some(path) => path,
            None => {
                blockers.push(FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::RepoRootInvalid,
                    "fixture rollback could not resolve the repository root safely",
                ));
                PathBuf::new()
            }
        };
    let fixture_root = match canonicalize_existing_dir(fixture_root) {
        Some(path) => path,
        None => {
            blockers.push(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::FixtureRootMissing,
                "fixture rollback requires an existing fixture root directory",
            ));
            PathBuf::new()
        }
    };

    if !repo_root.as_os_str().is_empty()
        && !fixture_root.as_os_str().is_empty()
        && (fixture_root == repo_root || fixture_root.starts_with(&repo_root))
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::FixtureRootInsideRepository,
            "fixture rollback requires the fixture root to stay outside the repository root",
        ));
    }

    if recovery_packet.plan_id != apply_result.plan_id
        || recovery_packet.execution_id != apply_result.execution_id
        || recovery_packet.production_recovery_supported
        || recovery_packet.repo_mutation_detected
        || apply_result.recovery_handle_id.as_deref()
            != Some(recovery_packet.rollback_handle.rollback_id.as_str())
    {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture rollback requires a recovery packet that matches the applied result",
        ));
    }

    let declared_fixture_root = Path::new(&recovery_packet.rollback_handle.fixture_root);
    let fixture_path = PathBuf::from(&recovery_packet.rollback_handle.fixture_path);
    if !path_is_within_root(&fixture_path, declared_fixture_root) {
        blockers.push(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture rollback requires the recorded fixture path to stay under the fixture root",
        ));
    }
    if let Err(blocker) = ensure_no_symlink_traversal_absolute(&fixture_path, declared_fixture_root)
    {
        blockers.push(blocker);
    }

    if !blockers.is_empty() {
        return finalize_blocked_result(result, blockers);
    }

    if let Some(snapshot_path_text) = recovery_packet.rollback_handle.snapshot_path.as_deref() {
        let snapshot_path = PathBuf::from(snapshot_path_text);
        let snapshot_contents = match fs::read_to_string(&snapshot_path) {
            Ok(contents) => contents,
            Err(error) => {
                return finalize_blocked_result(
                    result,
                    vec![FixtureExecutorBlocker::new(
                        FixtureExecutorBlockerCode::RollbackFailed,
                        format!("fixture rollback could not read the recovery snapshot: {error}"),
                    )],
                );
            }
        };

        if let Some(parent) = fixture_path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            return finalize_blocked_result(
                result,
                vec![FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::RollbackFailed,
                    format!("fixture rollback could not prepare fixture directories: {error}"),
                )],
            );
        }

        if let Err(error) = fs::write(&fixture_path, &snapshot_contents) {
            return finalize_blocked_result(
                result,
                vec![FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::RollbackFailed,
                    format!("fixture rollback could not restore the recovery snapshot: {error}"),
                )],
            );
        }

        result.state = FixtureExecutorState::RolledBackFixtureOnly;
        result.fixture_root = fixture_root.display().to_string();
        if let Some(summary) = result.mutation_summary.as_mut() {
            summary.snapshot_path = Some(snapshot_path.display().to_string());
            summary.content_hash_after = Some(hash_input(&snapshot_contents));
            summary.restored_file = true;
            summary.deleted_file = false;
        }
        return result;
    }

    if !fixture_path.exists() {
        return finalize_blocked_result(
            result,
            vec![FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RollbackFailed,
                "fixture rollback expected a created fixture file to remove",
            )],
        );
    }

    if let Err(error) = fs::remove_file(&fixture_path) {
        return finalize_blocked_result(
            result,
            vec![FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RollbackFailed,
                format!("fixture rollback could not remove the created fixture file: {error}"),
            )],
        );
    }

    result.state = FixtureExecutorState::RolledBackFixtureOnly;
    result.fixture_root = fixture_root.display().to_string();
    if let Some(summary) = result.mutation_summary.as_mut() {
        summary.content_hash_after = None;
        summary.restored_file = false;
        summary.deleted_file = true;
    }
    result
}

fn finalize_blocked_result(
    mut result: FixtureExecutorResult,
    blockers: Vec<FixtureExecutorBlocker>,
) -> FixtureExecutorResult {
    result.state = FixtureExecutorState::Blocked;
    result.blocked_reason = blockers.first().map(|blocker| blocker.message.clone());
    result.blockers = blockers;
    result
}

struct RecoveryValidation {
    snapshot_path: Option<PathBuf>,
}

fn validate_recovery_packet(
    packet: &WriteRecoveryPacket,
    request: &FixtureExecutorRequest,
    repo_root: &Path,
    fixture_root: &Path,
) -> Result<RecoveryValidation, FixtureExecutorBlocker> {
    if !matches!(packet.status, WriteRecoveryStatus::FixtureOnlyReady) {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires a fixture-only-ready recovery packet",
        ));
    }

    if packet.plan_id != request.plan_id || packet.execution_id != request.execution_id {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires a recovery packet that matches the plan and execution ids",
        ));
    }

    if packet.production_recovery_supported || packet.repo_mutation_detected {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires a fixture-only recovery packet with no repo mutation",
        ));
    }

    let rollback_handle = &packet.rollback_handle;
    if rollback_handle.plan_id != request.plan_id
        || rollback_handle.target_path != request.target_path
    {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires a recovery handle that matches the requested target path",
        ));
    }

    let rollback_repo_root = canonicalize_existing_dir(Path::new(&rollback_handle.repo_root))
        .ok_or_else(|| {
            FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                "fixture executor could not resolve the recovery packet repo root safely",
            )
        })?;
    let rollback_fixture_root = canonicalize_existing_dir(Path::new(&rollback_handle.fixture_root))
        .ok_or_else(|| {
            FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                "fixture executor could not resolve the recovery packet fixture root safely",
            )
        })?;

    if rollback_repo_root != repo_root || rollback_fixture_root != fixture_root {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires recovery metadata scoped to the same repo and fixture roots",
        ));
    }

    let declared_fixture_root = Path::new(&rollback_handle.fixture_root);
    let expected_fixture_path = join_under_root(declared_fixture_root, &request.target_path)
        .ok_or_else(|| {
            FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                "fixture executor requires a recovery handle target path that stays under the declared fixture root",
            )
        })?;
    if Path::new(&rollback_handle.fixture_path) != expected_fixture_path {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires a recovery handle fixture path that matches the target path",
        ));
    }

    let file_entry = packet
        .files
        .iter()
        .find(|entry| entry.target_path == request.target_path)
        .ok_or_else(|| {
            FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                "fixture executor requires recovery metadata for the requested target path",
            )
        })?;
    if !file_entry.rollback_available {
        return Err(FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires rollback availability for the requested target path",
        ));
    }

    let snapshot_path = rollback_handle.snapshot_path.as_deref().map(PathBuf::from);
    if let Some(snapshot_path) = snapshot_path.as_ref() {
        if !path_is_within_root(snapshot_path, declared_fixture_root) {
            return Err(FixtureExecutorBlocker::new(
                FixtureExecutorBlockerCode::RecoveryPacketMismatch,
                "fixture executor requires recovery snapshot paths to stay under the fixture root",
            ));
        }
        ensure_no_symlink_traversal_absolute(snapshot_path, declared_fixture_root)?;
    }

    Ok(RecoveryValidation { snapshot_path })
}

fn canonicalize_existing_dir(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return None;
    }
    fs::canonicalize(path).ok()
}

fn fixture_root_is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_symlink())
        .unwrap_or(false)
}

fn join_under_root(root: &Path, relative_path: &str) -> Option<PathBuf> {
    let mut full_path = root.to_path_buf();
    for component in Path::new(relative_path).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(value) => full_path.push(value),
            _ => return None,
        }
    }
    Some(full_path)
}

fn ensure_no_symlink_traversal(
    root: &Path,
    relative_path: &str,
) -> Result<(), FixtureExecutorBlocker> {
    let mut current = root.to_path_buf();
    for component in Path::new(relative_path).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(value) => current.push(value),
            _ => {
                return Err(FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::TargetPathOutsideFixtureRoot,
                    "fixture executor target path must stay under the declared root",
                ));
            }
        }

        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::SymlinkTraversalBlocked,
                    "fixture executor blocks symlink traversal under fixture roots",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => break,
            Err(_) => {
                return Err(FixtureExecutorBlocker::new(
                    FixtureExecutorBlockerCode::SymlinkTraversalBlocked,
                    "fixture executor could not resolve the target path safely",
                ));
            }
        }
    }
    Ok(())
}

fn ensure_no_symlink_traversal_absolute(
    path: &Path,
    root: &Path,
) -> Result<(), FixtureExecutorBlocker> {
    let relative_path = path.strip_prefix(root).map_err(|_| {
        FixtureExecutorBlocker::new(
            FixtureExecutorBlockerCode::RecoveryPacketMismatch,
            "fixture executor requires snapshot paths that stay under the fixture root",
        )
    })?;
    ensure_no_symlink_traversal(root, &relative_path.display().to_string())
}

fn path_is_within_root(path: &Path, root: &Path) -> bool {
    if path.exists() {
        return match (fs::canonicalize(path), fs::canonicalize(root)) {
            (Ok(canonical_path), Ok(canonical_root)) => canonical_path.starts_with(canonical_root),
            _ => false,
        };
    }

    let Ok(relative_path) = path.strip_prefix(root) else {
        return false;
    };

    relative_path
        .components()
        .all(|component| matches!(component, Component::CurDir | Component::Normal(_)))
}

fn target_path_is_sensitive(target_path: &str) -> bool {
    for component in Path::new(target_path).components() {
        let Component::Normal(value) = component else {
            continue;
        };

        let name = value.to_string_lossy().to_ascii_lowercase();
        if SENSITIVE_EXACT_FILES.contains(&name.as_str())
            || name.starts_with(".env.")
            || SENSITIVE_SUFFIXES
                .iter()
                .any(|suffix| name.ends_with(suffix))
            || SENSITIVE_COMPONENT_MARKERS
                .iter()
                .any(|marker| name.contains(marker))
        {
            return true;
        }
    }
    false
}
