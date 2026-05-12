use chrono::Utc;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::write_plan::{
    WritePlanApproval, WritePlanDirtyTreePolicyStatus, WritePlanPathPolicyStatus,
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
    pub fixture_root: String,
    pub target_path: String,
    pub fixture_path: String,
    pub snapshot_path: Option<String>,
    pub original_content_hash: Option<String>,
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
            WriteExecutorMode::Disabled => decision.add_blocker(WriteExecutionBlocker::disabled_by_default()),
            WriteExecutorMode::FixtureOnly => {}
            WriteExecutorMode::ProductionBlocked => {
                decision.add_blocker(WriteExecutionBlocker::production_execution_blocked())
            }
        }

        decision
    }

    pub fn add_blocker(&mut self, blocker: WriteExecutionBlocker) {
        if !self.blockers.iter().any(|existing| existing.code == blocker.code) {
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