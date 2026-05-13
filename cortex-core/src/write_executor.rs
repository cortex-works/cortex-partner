use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::valve::hash_input;
use crate::write_plan::{
    WriteApprovalStatus, WritePlan, WritePlanApproval, WritePlanDirtyTreePolicyStatus,
    WritePlanOperationKind, WritePlanPathPolicyStatus, WritePlanSecretScanStatus,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteExecutorMode {
    Disabled,
    FixtureOnly,
    ProductionBlocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteExecutorState {
    Planned,
    SafetyChecked,
    ApprovalChecked,
    SnapshotCaptured,
    AppliedInFixture,
    RollbackPreviewed,
    CompletedFixtureOnly,
    Blocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteExecutionBlockerCode {
    DisabledByDefault,
    WriteToolsDisabled,
    ProductionExecutionBlocked,
    ProductionExecutorNotImplemented,
    UnsafePath,
    MissingApproval,
    DirtyTreeNotClean,
    MissingRollbackManifest,
    MissingAuditPlan,
    SandboxIneligible,
    SecretContentDetected,
    FixtureRootRequired,
    FixtureRootInsideRepository,
    FixturePathOutsideRoot,
    MissingRollbackHandle,
    TamperedFixtureRoot,
    NotFixtureExecution,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteProductionExecutorStatus {
    NotImplemented,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteProductionAttemptResult {
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionBlocker {
    pub code: WriteExecutionBlockerCode,
    pub message: String,
}

impl WriteExecutionBlocker {
    pub fn new(code: WriteExecutionBlockerCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn disabled_by_default() -> Self {
        Self::new(
            WriteExecutionBlockerCode::DisabledByDefault,
            "write executor is disabled by default",
        )
    }

    pub fn production_execution_blocked() -> Self {
        Self::new(
            WriteExecutionBlockerCode::ProductionExecutionBlocked,
            "production write execution is blocked in this batch",
        )
    }

    pub fn unsafe_path() -> Self {
        Self::new(
            WriteExecutionBlockerCode::UnsafePath,
            "write plan path policy is not safe for execution",
        )
    }

    pub fn missing_approval() -> Self {
        Self::new(
            WriteExecutionBlockerCode::MissingApproval,
            "explicit approval is required before any executor path can proceed",
        )
    }

    pub fn dirty_tree_not_clean() -> Self {
        Self::new(
            WriteExecutionBlockerCode::DirtyTreeNotClean,
            "working tree is dirty and the executor policy requires a clean tree",
        )
    }

    pub fn write_tools_disabled() -> Self {
        Self::new(
            WriteExecutionBlockerCode::WriteToolsDisabled,
            "write tools remain disabled for real execution in this batch",
        )
    }

    pub fn production_executor_not_implemented() -> Self {
        Self::new(
            WriteExecutionBlockerCode::ProductionExecutorNotImplemented,
            "production executor is not implemented in this batch",
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionRequest {
    pub request_id: String,
    pub plan_id: String,
    pub requested_by: String,
    pub mode: WriteExecutorMode,
    pub path_policy_status: WritePlanPathPolicyStatus,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
    pub approval_required: WritePlanApproval,
    pub allow_fixture_dirty_tree: bool,
    pub requires_clean_tree: bool,
    pub requires_approval: bool,
    pub requires_snapshot: bool,
    pub requires_audit: bool,
}

impl Default for WriteExecutionRequest {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            plan_id: "unknown-plan".to_string(),
            requested_by: "unknown".to_string(),
            mode: WriteExecutorMode::Disabled,
            path_policy_status: WritePlanPathPolicyStatus::BlockedInvalidPath,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
            approval_required: WritePlanApproval::DryRunPlan,
            allow_fixture_dirty_tree: false,
            requires_clean_tree: true,
            requires_approval: true,
            requires_snapshot: true,
            requires_audit: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteExecutorAuditKind {
    ExecutionPlanned,
    SafetyChecked,
    ApprovalChecked,
    SnapshotCaptured,
    FixtureApplied,
    FixtureRollbackPreviewed,
    FixtureCompleted,
    ExecutionBlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutorAuditEvent {
    pub event_id: String,
    pub execution_id: String,
    pub kind: WriteExecutorAuditKind,
    pub created_at: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionRollbackHandle {
    pub rollback_id: String,
    pub plan_id: String,
    pub repo_root: String,
    pub fixture_root: String,
    pub target_path: String,
    pub fixture_path: String,
    pub snapshot_path: Option<String>,
    pub original_content_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionFileResult {
    pub operation_kind: WritePlanOperationKind,
    pub target_path: String,
    pub fixture_path: Option<String>,
    pub snapshot_path: Option<String>,
    pub applied: bool,
    pub restored: bool,
    pub deleted: bool,
    pub original_content_hash: Option<String>,
    pub content_hash_after: Option<String>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionDecision {
    pub execution_id: String,
    pub plan_id: String,
    pub requested_by: String,
    pub mode: WriteExecutorMode,
    pub state: WriteExecutorState,
    pub execution_enabled: bool,
    pub production_execution_enabled: bool,
    pub fixture_execution_enabled: bool,
    pub repo_mutation_allowed: bool,
    pub requires_clean_tree: bool,
    pub requires_approval: bool,
    pub requires_snapshot: bool,
    pub requires_audit: bool,
    pub blockers: Vec<WriteExecutionBlocker>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteProductionGuardStatus {
    pub production_execute_real_available: bool,
    pub repo_root_write_allowed: bool,
    pub production_executor_status: WriteProductionExecutorStatus,
    pub production_attempt_result: WriteProductionAttemptResult,
    pub blockers: Vec<WriteExecutionBlocker>,
}

impl Default for WriteExecutionDecision {
    fn default() -> Self {
        Self::from_request(&WriteExecutionRequest::default())
    }
}

impl WriteExecutionDecision {
    pub fn from_request(request: &WriteExecutionRequest) -> Self {
        let mut decision = Self {
            execution_id: Uuid::new_v4().to_string(),
            plan_id: request.plan_id.clone(),
            requested_by: request.requested_by.clone(),
            mode: request.mode,
            state: WriteExecutorState::Planned,
            execution_enabled: false,
            production_execution_enabled: false,
            fixture_execution_enabled: matches!(request.mode, WriteExecutorMode::FixtureOnly),
            repo_mutation_allowed: false,
            requires_clean_tree: request.requires_clean_tree,
            requires_approval: request.requires_approval,
            requires_snapshot: request.requires_snapshot,
            requires_audit: request.requires_audit,
            blockers: Vec::new(),
            blocked_reason: None,
        };

        match request.mode {
            WriteExecutorMode::Disabled => {
                decision.add_blocker(WriteExecutionBlocker::disabled_by_default())
            }
            WriteExecutorMode::FixtureOnly => {}
            WriteExecutorMode::ProductionBlocked => {
                decision.add_blocker(WriteExecutionBlocker::production_execution_blocked())
            }
        }

        decision
    }

    pub fn add_blocker(&mut self, blocker: WriteExecutionBlocker) {
        if !self
            .blockers
            .iter()
            .any(|existing| existing.code == blocker.code)
        {
            self.blockers.push(blocker);
        }
        self.refresh_blocked_state();
    }

    pub fn add_blockers<I>(&mut self, blockers: I)
    where
        I: IntoIterator<Item = WriteExecutionBlocker>,
    {
        for blocker in blockers {
            self.add_blocker(blocker);
        }
    }

    pub fn dirty_tree_blockers(
        mode: WriteExecutorMode,
        dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
        allow_fixture_dirty_tree: bool,
    ) -> Vec<WriteExecutionBlocker> {
        match dirty_tree_policy_status {
            WritePlanDirtyTreePolicyStatus::Dirty => match mode {
                WriteExecutorMode::FixtureOnly if allow_fixture_dirty_tree => Vec::new(),
                _ => vec![WriteExecutionBlocker::dirty_tree_not_clean()],
            },
            _ => Vec::new(),
        }
    }

    fn refresh_blocked_state(&mut self) {
        if self.blockers.is_empty() {
            self.state = WriteExecutorState::Planned;
            self.blocked_reason = None;
        } else {
            self.state = WriteExecutorState::Blocked;
            self.blocked_reason = Some(
                self.blockers
                    .iter()
                    .map(|blocker| blocker.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
            );
        }
    }
}

pub fn build_write_execution_decision(
    plan: &WritePlan,
    mode: WriteExecutorMode,
) -> WriteExecutionDecision {
    let request = WriteExecutionRequest {
        plan_id: plan.plan_id.clone(),
        requested_by: plan.requested_by.clone(),
        mode,
        path_policy_status: plan.path_policy.status.clone(),
        dirty_tree_policy_status: plan.safety_report.dirty_tree_policy_status.clone(),
        approval_required: plan.approval_required.clone(),
        allow_fixture_dirty_tree: matches!(mode, WriteExecutorMode::FixtureOnly),
        requires_clean_tree: true,
        requires_approval: requires_approval(plan),
        requires_snapshot: true,
        requires_audit: true,
        ..WriteExecutionRequest::default()
    };

    let mut decision = WriteExecutionDecision::from_request(&request);

    if !matches!(plan.path_policy.status, WritePlanPathPolicyStatus::Allowed) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::UnsafePath,
            plan.path_policy
                .blocked_reason
                .clone()
                .unwrap_or_else(|| "write plan path policy blocked execution".to_string()),
        ));
    }

    if matches!(
        plan.safety_report.secret_scan_status,
        WritePlanSecretScanStatus::BlockedSecretContent
    ) || plan.audit_summary.raw_secret_present
    {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::SecretContentDetected,
            "write plan contains raw secret-like content and cannot enter the executor boundary",
        ));
    }

    if request.requires_approval && !approval_satisfied(plan) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::MissingApproval,
            format!(
                "approval status {:?} does not satisfy required scope {:?}",
                plan.approval_request.status, plan.approval_required
            ),
        ));
    }

    if missing_rollback_manifest(plan) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::MissingRollbackManifest,
            "rollback manifest is missing required preview entries or does not match the plan",
        ));
    }

    if missing_audit_plan(plan) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::MissingAuditPlan,
            "audit plan is missing required preview events or does not match the plan",
        ));
    }

    if matches!(mode, WriteExecutorMode::FixtureOnly) && !plan.sandbox_eligible {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::SandboxIneligible,
            plan.sandbox_reason.clone(),
        ));
    }

    if request.requires_clean_tree {
        decision.add_blockers(WriteExecutionDecision::dirty_tree_blockers(
            mode,
            plan.safety_report.dirty_tree_policy_status.clone(),
            request.allow_fixture_dirty_tree,
        ));
    }

    decision
}

pub fn build_write_execution_production_check(plan: &WritePlan) -> WriteExecutionDecision {
    let mut decision = build_write_execution_decision(plan, WriteExecutorMode::ProductionBlocked);
    decision.add_blocker(WriteExecutionBlocker::production_executor_not_implemented());

    if !plan.write_tools_enabled {
        decision.add_blocker(WriteExecutionBlocker::write_tools_disabled());
    }

    decision.production_execution_enabled = false;
    decision.execution_enabled = false;
    decision.repo_mutation_allowed = false;
    decision
}

pub fn build_write_production_guard_status() -> WriteProductionGuardStatus {
    WriteProductionGuardStatus {
        production_execute_real_available: false,
        repo_root_write_allowed: false,
        production_executor_status: WriteProductionExecutorStatus::NotImplemented,
        production_attempt_result: WriteProductionAttemptResult::Blocked,
        blockers: vec![WriteExecutionBlocker::production_executor_not_implemented()],
    }
}

fn requires_approval(plan: &WritePlan) -> bool {
    matches!(
        plan.approval_required,
        WritePlanApproval::UserConfirmedSingleFile
            | WritePlanApproval::UserConfirmedMultiFile
            | WritePlanApproval::RepoOwnerConfirmed
    )
}

fn approval_satisfied(plan: &WritePlan) -> bool {
    matches!(
        plan.approval_request.status,
        WriteApprovalStatus::PreviewOnlySatisfied
    )
}

fn missing_rollback_manifest(plan: &WritePlan) -> bool {
    plan.rollback_manifest.plan_id != plan.plan_id || plan.rollback_manifest.entries.is_empty()
}

fn missing_audit_plan(plan: &WritePlan) -> bool {
    plan.audit_summary.plan_id != plan.plan_id
        || plan.audit_summary.event_count == 0
        || plan.audit_summary.events.is_empty()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteExecutionResult {
    pub execution_id: String,
    pub plan_id: String,
    pub mode: WriteExecutorMode,
    pub state: WriteExecutorState,
    pub execution_enabled: bool,
    pub production_execution_enabled: bool,
    pub fixture_execution_enabled: bool,
    pub repo_mutation_allowed: bool,
    pub repo_mutated: bool,
    pub production_mutated: bool,
    pub fixture_root: Option<String>,
    pub rollback_handle: Option<WriteExecutionRollbackHandle>,
    pub files: Vec<WriteExecutionFileResult>,
    pub blockers: Vec<WriteExecutionBlocker>,
    pub blocked_reason: Option<String>,
    pub audit_events: Vec<WriteExecutorAuditEvent>,
}

impl WriteExecutionResult {
    pub fn from_decision(decision: &WriteExecutionDecision) -> Self {
        Self {
            execution_id: decision.execution_id.clone(),
            plan_id: decision.plan_id.clone(),
            mode: decision.mode,
            state: decision.state,
            execution_enabled: decision.execution_enabled,
            production_execution_enabled: decision.production_execution_enabled,
            fixture_execution_enabled: decision.fixture_execution_enabled,
            repo_mutation_allowed: decision.repo_mutation_allowed,
            repo_mutated: false,
            production_mutated: false,
            fixture_root: None,
            rollback_handle: None,
            files: Vec::new(),
            blockers: decision.blockers.clone(),
            blocked_reason: decision.blocked_reason.clone(),
            audit_events: Vec::new(),
        }
    }

    pub fn push_audit_event(&mut self, kind: WriteExecutorAuditKind, detail: impl Into<String>) {
        self.audit_events.push(WriteExecutorAuditEvent {
            event_id: Uuid::new_v4().to_string(),
            execution_id: self.execution_id.clone(),
            kind,
            created_at: Utc::now().to_rfc3339(),
            detail: detail.into(),
        });
    }
}

pub fn execute_write_plan_in_fixture(
    plan: &WritePlan,
    fixture_root: &Path,
) -> WriteExecutionResult {
    let mut decision = build_write_execution_decision(plan, WriteExecutorMode::FixtureOnly);
    let mut result = WriteExecutionResult::from_decision(&decision);
    result.fixture_root = Some(fixture_root.display().to_string());

    let repo_root_path = PathBuf::from(&plan.path_policy.project_root_display);
    let repo_root = match canonicalize_existing_dir(&repo_root_path) {
        Some(path) => path,
        None => {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixtureRootInsideRepository,
                format!(
                    "project root could not be resolved from {}",
                    plan.path_policy.project_root_display
                ),
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked before repo root resolution",
            );
        }
    };

    let canonical_fixture_root = match canonicalize_existing_dir(fixture_root) {
        Some(path) => path,
        None => {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixtureRootRequired,
                format!(
                    "fixture root must exist and be a directory: {}",
                    fixture_root.display()
                ),
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because the fixture root is invalid",
            );
        }
    };
    result.fixture_root = Some(canonical_fixture_root.display().to_string());

    if canonical_fixture_root == repo_root || canonical_fixture_root.starts_with(&repo_root) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::FixtureRootInsideRepository,
            format!(
                "fixture root must stay outside the repository root: {}",
                canonical_fixture_root.display()
            ),
        ));
        return blocked_fixture_result(
            decision,
            result,
            "fixture apply blocked because the fixture root is inside the repository",
        );
    }

    let operation = match plan.operations.first() {
        Some(operation) => operation,
        None => {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::NotFixtureExecution,
                "fixture apply requires at least one write-plan operation",
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because the plan had no operations",
            );
        }
    };

    if !matches!(
        operation.operation_kind,
        WritePlanOperationKind::Replace | WritePlanOperationKind::Create
    ) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::SandboxIneligible,
            "fixture apply currently supports only replace and create write-plan operations",
        ));
        return blocked_fixture_result(
            decision,
            result,
            "fixture apply blocked because the operation kind is not supported",
        );
    }

    let target_path = plan
        .path_policy
        .normalized_relative_path
        .clone()
        .unwrap_or_else(|| operation.target_path.clone());
    let fixture_path = match join_under_root(&canonical_fixture_root, &target_path) {
        Some(path) => path,
        None => {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixturePathOutsideRoot,
                format!(
                    "target path {} cannot be mapped safely under the fixture root",
                    target_path
                ),
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because the target path escaped the fixture root",
            );
        }
    };

    if !decision.blockers.is_empty() {
        return blocked_fixture_result(
            decision,
            result,
            "fixture apply blocked by executor decision",
        );
    }

    let proposed_text = match operation.proposed_text.as_deref() {
        Some(proposed_text) => proposed_text,
        None => {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::SandboxIneligible,
                "fixture apply requires stored proposed text in the write plan",
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because proposed text is unavailable",
            );
        }
    };

    let repo_target_path = repo_root.join(&target_path);
    let original_content = fs::read_to_string(&repo_target_path).ok();
    let original_content_hash = original_content.as_deref().map(hash_input);

    if let Some(parent) = fixture_path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::FixtureRootRequired,
            format!("failed to create fixture parent directory: {error}"),
        ));
        return blocked_fixture_result(
            decision,
            result,
            "fixture apply blocked because fixture directories could not be created",
        );
    }

    let snapshot_path = if let Some(content) = original_content.as_deref() {
        let snapshot_path = canonical_fixture_root
            .join(".cortex-write-executor")
            .join(&result.execution_id)
            .join("snapshot")
            .join(&target_path);
        if let Some(parent) = snapshot_path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixtureRootRequired,
                format!("failed to create snapshot directory: {error}"),
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because snapshot directories could not be created",
            );
        }
        if let Err(error) = fs::write(&snapshot_path, content) {
            decision.add_blocker(WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixtureRootRequired,
                format!("failed to write fixture snapshot: {error}"),
            ));
            return blocked_fixture_result(
                decision,
                result,
                "fixture apply blocked because the snapshot could not be written",
            );
        }
        Some(snapshot_path)
    } else {
        None
    };

    if let Err(error) = fs::write(&fixture_path, proposed_text) {
        decision.add_blocker(WriteExecutionBlocker::new(
            WriteExecutionBlockerCode::FixtureRootRequired,
            format!("failed to write fixture content: {error}"),
        ));
        return blocked_fixture_result(
            decision,
            result,
            "fixture apply blocked because the fixture file could not be written",
        );
    }

    let content_hash_after = Some(hash_input(proposed_text));
    result.state = WriteExecutorState::AppliedInFixture;
    result.fixture_root = Some(canonical_fixture_root.display().to_string());
    result.rollback_handle = Some(WriteExecutionRollbackHandle {
        rollback_id: Uuid::new_v4().to_string(),
        plan_id: plan.plan_id.clone(),
        repo_root: repo_root.display().to_string(),
        fixture_root: canonical_fixture_root.display().to_string(),
        target_path: target_path.clone(),
        fixture_path: fixture_path.display().to_string(),
        snapshot_path: snapshot_path
            .as_ref()
            .map(|path| path.display().to_string()),
        original_content_hash: original_content_hash.clone(),
    });
    result.files.push(WriteExecutionFileResult {
        operation_kind: operation.operation_kind.clone(),
        target_path: target_path.clone(),
        fixture_path: Some(fixture_path.display().to_string()),
        snapshot_path: snapshot_path
            .as_ref()
            .map(|path| path.display().to_string()),
        applied: true,
        restored: false,
        deleted: false,
        original_content_hash,
        content_hash_after,
        blocked_reason: None,
    });
    result.push_audit_event(
        WriteExecutorAuditKind::ExecutionPlanned,
        format!("fixture apply planned for {}", target_path),
    );
    result.push_audit_event(
        WriteExecutorAuditKind::SafetyChecked,
        format!(
            "fixture root {} stayed outside repo root",
            canonical_fixture_root.display()
        ),
    );
    result.push_audit_event(
        WriteExecutorAuditKind::ApprovalChecked,
        format!("approval gate satisfied for {:?}", plan.approval_required),
    );
    result.push_audit_event(
        WriteExecutorAuditKind::SnapshotCaptured,
        if snapshot_path.is_some() {
            format!("captured fixture snapshot for {}", target_path)
        } else {
            format!("no existing repo content to snapshot for {}", target_path)
        },
    );
    result.push_audit_event(
        WriteExecutorAuditKind::FixtureApplied,
        format!("applied fixture-only write to {}", fixture_path.display()),
    );
    result
}

pub fn rollback_write_execution_in_fixture(
    execution: &WriteExecutionResult,
) -> WriteExecutionResult {
    let mut result = execution.clone();
    result.blockers.clear();
    result.blocked_reason = None;
    result.repo_mutated = false;
    result.production_mutated = false;

    if !matches!(result.mode, WriteExecutorMode::FixtureOnly) || !result.fixture_execution_enabled {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::NotFixtureExecution,
                "fixture rollback accepts only fixture-only execution JSON",
            ),
            "fixture rollback blocked because the execution JSON was not fixture-only",
        );
    }

    let Some(rollback_handle) = result.rollback_handle.clone() else {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::MissingRollbackHandle,
                "fixture rollback requires a rollback handle from fixture apply output",
            ),
            "fixture rollback blocked because the rollback handle was missing",
        );
    };

    let fixture_root_display = result
        .fixture_root
        .clone()
        .unwrap_or_else(|| rollback_handle.fixture_root.clone());
    let fixture_root = match canonicalize_existing_dir(Path::new(&fixture_root_display)) {
        Some(path) => path,
        None => {
            return block_existing_execution(
                result,
                WriteExecutionBlocker::new(
                    WriteExecutionBlockerCode::TamperedFixtureRoot,
                    format!(
                        "recorded fixture root could not be resolved safely: {}",
                        fixture_root_display
                    ),
                ),
                "fixture rollback blocked because the recorded fixture root is invalid",
            );
        }
    };
    let repo_root = match canonicalize_existing_dir(Path::new(&rollback_handle.repo_root)) {
        Some(path) => path,
        None => {
            return block_existing_execution(
                result,
                WriteExecutionBlocker::new(
                    WriteExecutionBlockerCode::TamperedFixtureRoot,
                    format!(
                        "recorded repo root could not be resolved safely: {}",
                        rollback_handle.repo_root
                    ),
                ),
                "fixture rollback blocked because the recorded repo root is invalid",
            );
        }
    };

    if fixture_root == repo_root || fixture_root.starts_with(&repo_root) {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::TamperedFixtureRoot,
                format!(
                    "recorded fixture root moved inside the repository root: {}",
                    fixture_root.display()
                ),
            ),
            "fixture rollback blocked because the recorded fixture root escaped the executor boundary",
        );
    }

    if result.files.is_empty() {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::NotFixtureExecution,
                "fixture rollback requires file metadata from fixture apply output",
            ),
            "fixture rollback blocked because file metadata was missing",
        );
    }

    let fixture_path = PathBuf::from(&rollback_handle.fixture_path);
    if !path_is_within_root(&fixture_path, &fixture_root) {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixturePathOutsideRoot,
                format!(
                    "recorded fixture path escaped the fixture root: {}",
                    fixture_path.display()
                ),
            ),
            "fixture rollback blocked because the fixture path escaped the recorded root",
        );
    }

    let file = result.files.first_mut().expect("checked above");
    file.fixture_path = Some(fixture_path.display().to_string());

    if let Some(snapshot_path_text) = rollback_handle.snapshot_path.as_deref() {
        let snapshot_path = PathBuf::from(snapshot_path_text);
        if !path_is_within_root(&snapshot_path, &fixture_root) {
            return block_existing_execution(
                result,
                WriteExecutionBlocker::new(
                    WriteExecutionBlockerCode::FixturePathOutsideRoot,
                    format!(
                        "recorded snapshot path escaped the fixture root: {}",
                        snapshot_path.display()
                    ),
                ),
                "fixture rollback blocked because the snapshot path escaped the recorded root",
            );
        }

        let snapshot_contents = match fs::read_to_string(&snapshot_path) {
            Ok(contents) => contents,
            Err(error) => {
                return block_existing_execution(
                    result,
                    WriteExecutionBlocker::new(
                        WriteExecutionBlockerCode::MissingRollbackHandle,
                        format!("recorded snapshot could not be read: {error}"),
                    ),
                    "fixture rollback blocked because the recorded snapshot was unavailable",
                );
            }
        };

        if let Some(parent) = fixture_path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            return block_existing_execution(
                result,
                WriteExecutionBlocker::new(
                    WriteExecutionBlockerCode::FixtureRootRequired,
                    format!("failed to create fixture rollback parent: {error}"),
                ),
                "fixture rollback blocked because fixture directories could not be created",
            );
        }

        if let Err(error) = fs::write(&fixture_path, &snapshot_contents) {
            return block_existing_execution(
                result,
                WriteExecutionBlocker::new(
                    WriteExecutionBlockerCode::FixtureRootRequired,
                    format!("failed to restore fixture snapshot: {error}"),
                ),
                "fixture rollback blocked because the snapshot could not be restored",
            );
        }

        file.snapshot_path = Some(snapshot_path.display().to_string());
        file.restored = true;
        file.deleted = false;
        file.content_hash_after = Some(hash_input(&snapshot_contents));
        file.blocked_reason = None;
        result.state = WriteExecutorState::CompletedFixtureOnly;
        result.fixture_root = Some(fixture_root.display().to_string());
        result.push_audit_event(
            WriteExecutorAuditKind::FixtureRollbackPreviewed,
            format!("restored fixture snapshot to {}", fixture_path.display()),
        );
        result.push_audit_event(
            WriteExecutorAuditKind::FixtureCompleted,
            format!(
                "fixture-only execution completed for {}",
                rollback_handle.target_path
            ),
        );
        return result;
    }

    if !fixture_path.exists() {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::MissingRollbackHandle,
                format!(
                    "fixture rollback expected an applied fixture file to remove: {}",
                    fixture_path.display()
                ),
            ),
            "fixture rollback blocked because the created fixture file was already missing",
        );
    }

    if let Err(error) = fs::remove_file(&fixture_path) {
        return block_existing_execution(
            result,
            WriteExecutionBlocker::new(
                WriteExecutionBlockerCode::FixtureRootRequired,
                format!("failed to delete created fixture file: {error}"),
            ),
            "fixture rollback blocked because the created fixture file could not be removed",
        );
    }

    file.restored = false;
    file.deleted = true;
    file.content_hash_after = None;
    file.blocked_reason = None;
    result.state = WriteExecutorState::CompletedFixtureOnly;
    result.fixture_root = Some(fixture_root.display().to_string());
    result.push_audit_event(
        WriteExecutorAuditKind::FixtureRollbackPreviewed,
        format!("deleted created fixture file {}", fixture_path.display()),
    );
    result.push_audit_event(
        WriteExecutorAuditKind::FixtureCompleted,
        format!(
            "fixture-only execution completed for {}",
            rollback_handle.target_path
        ),
    );
    result
}

fn canonicalize_existing_dir(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return None;
    }
    fs::canonicalize(path).ok()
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

fn path_is_within_root(path: &Path, root: &Path) -> bool {
    if path.exists() {
        return fs::canonicalize(path)
            .map(|canonical_path| canonical_path.starts_with(root))
            .unwrap_or(false);
    }

    let Some(parent) = path.parent() else {
        return false;
    };
    fs::canonicalize(parent)
        .map(|canonical_parent| canonical_parent.starts_with(root))
        .unwrap_or(false)
}

fn blocked_fixture_result(
    decision: WriteExecutionDecision,
    mut result: WriteExecutionResult,
    detail: &str,
) -> WriteExecutionResult {
    result.state = WriteExecutorState::Blocked;
    result.blockers = decision.blockers.clone();
    result.blocked_reason = decision.blocked_reason.clone();
    result.push_audit_event(WriteExecutorAuditKind::ExecutionBlocked, detail.to_string());
    result
}

fn block_existing_execution(
    mut result: WriteExecutionResult,
    blocker: WriteExecutionBlocker,
    detail: &str,
) -> WriteExecutionResult {
    result.state = WriteExecutorState::Blocked;
    result.blockers = vec![blocker.clone()];
    result.blocked_reason = Some(blocker.message);
    result.push_audit_event(WriteExecutorAuditKind::ExecutionBlocked, detail.to_string());
    result
}
