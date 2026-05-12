use std::{
    fs,
    path::{Path, PathBuf},
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    write_executor::{
        WriteExecutionBlocker, WriteExecutionBlockerCode, WriteExecutionDecision,
        WriteExecutorMode, WriteExecutorState,
    },
    write_plan::{WritePlan, WritePlanDirtyTreePolicyStatus, WritePlanPathPolicyStatus},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePreflightStatus {
    Blocked,
    PreviewOnly,
    FixtureOnlyReady,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePreflightBlockerCode {
    FixtureRootRequired,
    FixtureRootUnavailable,
    FixtureRootInsideRepository,
    UnsafePath,
    SandboxIneligible,
    CleanRepoRequired,
    DirtyTreePolicyRequired,
    DirtyTreePolicyBlocked,
    MissingApprovalToken,
    ApprovalTokenInvalid,
    MissingAuditSummary,
    AuditSummaryInvalid,
    MissingRecoveryPacket,
    RecoveryPacketInvalid,
    StagedConfirmationRequired,
    RollbackDrillRequired,
    DecisionBlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePreflightBlocker {
    pub code: WritePreflightBlockerCode,
    pub message: String,
}

impl WritePreflightBlocker {
    pub fn new(code: WritePreflightBlockerCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WritePreflightCapabilityName {
    FixtureDrillPreview,
    ProductionExecution,
    ApprovalToken,
    AuditLedger,
    RecoveryPacket,
    StagedConfirmation,
    RollbackDrill,
    RepoMutation,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePreflightCapability {
    pub name: WritePreflightCapabilityName,
    pub available: bool,
    pub required: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePreflightSafetySummary {
    pub repo_root: String,
    pub fixture_root: Option<String>,
    pub fixture_root_configured: bool,
    pub fixture_root_outside_repo: bool,
    pub repo_clean: bool,
    pub path_policy_status: WritePlanPathPolicyStatus,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
    pub sandbox_eligible: bool,
    pub decision_mode: Option<WriteExecutorMode>,
    pub decision_state: Option<WriteExecutorState>,
    pub production_execution_allowed: bool,
    pub fixture_execution_allowed: bool,
    pub repo_mutation_allowed: bool,
    pub supports_real_execution: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePreflightRequest {
    pub request_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub requested_by: String,
    pub repo_root: String,
    pub fixture_root: Option<String>,
    pub path_policy_status: WritePlanPathPolicyStatus,
    pub dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
    pub sandbox_eligible: bool,
    pub repo_clean: bool,
    pub decision_mode: Option<WriteExecutorMode>,
    pub decision_state: Option<WriteExecutorState>,
    pub decision_blockers: Vec<WriteExecutionBlocker>,
    pub approval_required: bool,
    pub approval_token_id: Option<String>,
    pub approval_fixture_only: bool,
    pub audit_required: bool,
    pub audit_summary_id: Option<String>,
    pub audit_fixture_only: bool,
    pub recovery_required: bool,
    pub recovery_packet_id: Option<String>,
    pub recovery_fixture_only: bool,
    pub staged_confirmation_required: bool,
    pub rollback_drill_required: bool,
}

impl Default for WritePreflightRequest {
    fn default() -> Self {
        Self {
            request_id: Uuid::new_v4().to_string(),
            plan_id: "unknown-plan".to_string(),
            decision_id: None,
            requested_by: "unknown".to_string(),
            repo_root: ".".to_string(),
            fixture_root: None,
            path_policy_status: WritePlanPathPolicyStatus::BlockedInvalidPath,
            dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
            sandbox_eligible: false,
            repo_clean: false,
            decision_mode: None,
            decision_state: None,
            decision_blockers: Vec::new(),
            approval_required: true,
            approval_token_id: None,
            approval_fixture_only: true,
            audit_required: true,
            audit_summary_id: None,
            audit_fixture_only: true,
            recovery_required: true,
            recovery_packet_id: None,
            recovery_fixture_only: true,
            staged_confirmation_required: true,
            rollback_drill_required: true,
        }
    }
}

impl WritePreflightRequest {
    pub fn from_plan(plan: &WritePlan, fixture_root: Option<&Path>) -> Self {
        let repo_clean = matches!(
            plan.safety_report.dirty_tree_policy_status,
            WritePlanDirtyTreePolicyStatus::Clean
        );

        Self {
            plan_id: plan.plan_id.clone(),
            requested_by: plan.requested_by.clone(),
            repo_root: plan.path_policy.project_root_display.clone(),
            fixture_root: fixture_root.map(path_to_string),
            path_policy_status: plan.path_policy.status.clone(),
            dirty_tree_policy_status: plan.safety_report.dirty_tree_policy_status.clone(),
            sandbox_eligible: plan.sandbox_eligible,
            repo_clean,
            ..Self::default()
        }
    }

    pub fn from_decision(
        decision: &WriteExecutionDecision,
        repo_root: impl Into<String>,
        dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus,
        path_policy_status: WritePlanPathPolicyStatus,
        sandbox_eligible: bool,
        fixture_root: Option<&Path>,
    ) -> Self {
        let repo_clean = matches!(
            dirty_tree_policy_status,
            WritePlanDirtyTreePolicyStatus::Clean
        );

        Self {
            plan_id: decision.plan_id.clone(),
            decision_id: Some(decision.execution_id.clone()),
            requested_by: decision.requested_by.clone(),
            repo_root: repo_root.into(),
            fixture_root: fixture_root.map(path_to_string),
            path_policy_status,
            dirty_tree_policy_status,
            sandbox_eligible,
            repo_clean,
            decision_mode: Some(decision.mode),
            decision_state: Some(decision.state),
            decision_blockers: decision.blockers.clone(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WritePreflightDecision {
    pub preflight_id: String,
    pub plan_id: String,
    pub decision_id: Option<String>,
    pub requested_by: String,
    pub status: WritePreflightStatus,
    pub production_available: bool,
    pub production_execution_allowed: bool,
    pub fixture_available: bool,
    pub fixture_execution_allowed: bool,
    pub repo_mutation_allowed: bool,
    pub approval_required: bool,
    pub audit_required: bool,
    pub recovery_required: bool,
    pub required_confirmations: Vec<String>,
    pub required_recovery_steps: Vec<String>,
    pub blockers: Vec<WritePreflightBlocker>,
    pub capabilities: Vec<WritePreflightCapability>,
    pub safety_summary: WritePreflightSafetySummary,
    pub approval_token_id: Option<String>,
    pub audit_summary_id: Option<String>,
    pub recovery_packet_id: Option<String>,
    pub supports_real_execution: bool,
}

pub fn build_write_preflight_decision(request: &WritePreflightRequest) -> WritePreflightDecision {
    let fixture_root_state =
        evaluate_fixture_root(&request.repo_root, request.fixture_root.as_deref());
    let fixture_available = fixture_root_state.outside_repo
        && matches!(
            request.path_policy_status,
            WritePlanPathPolicyStatus::Allowed
        )
        && request.sandbox_eligible
        && !request
            .decision_blockers
            .iter()
            .any(decision_blocker_blocks_fixture_availability);

    let mut blockers = Vec::new();

    match fixture_root_state.status {
        FixtureRootStatus::Missing => blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::FixtureRootRequired,
            "limited executor preflight requires an explicit fixture root outside the repository",
        )),
        FixtureRootStatus::Unavailable => blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::FixtureRootUnavailable,
            "limited executor preflight requires a fixture root directory that already exists",
        )),
        FixtureRootStatus::InsideRepo => blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::FixtureRootInsideRepository,
            "limited executor preflight requires a fixture root that stays outside the repository",
        )),
        FixtureRootStatus::OutsideRepo => {}
    }

    if !matches!(
        request.path_policy_status,
        WritePlanPathPolicyStatus::Allowed
    ) {
        blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::UnsafePath,
            "limited executor preflight accepts only safe project-relative write targets",
        ));
    }

    if !request.sandbox_eligible {
        blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::SandboxIneligible,
            "limited executor preflight requires a fixture-safe write plan that can run in isolation",
        ));
    }

    match request.dirty_tree_policy_status {
        WritePlanDirtyTreePolicyStatus::Unknown => blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::DirtyTreePolicyRequired,
            "limited executor preflight requires an explicit dirty-tree policy decision",
        )),
        WritePlanDirtyTreePolicyStatus::Dirty => blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::DirtyTreePolicyBlocked,
            "limited executor preflight requires a clean repository for future real execution",
        )),
        WritePlanDirtyTreePolicyStatus::Clean => {}
    }

    if !request.repo_clean {
        blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::CleanRepoRequired,
            "limited executor preflight requires a clean repository before any future real execution",
        ));
    }

    if request.approval_required {
        match request.approval_token_id.as_deref() {
            Some(_) if !request.approval_fixture_only => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::ApprovalTokenInvalid,
                "limited executor preflight requires a fixture-only approval token",
            )),
            Some(_) => {}
            None => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::MissingApprovalToken,
                "limited executor preflight requires an approval token before any future executor step",
            )),
        }
    }

    if request.audit_required {
        match request.audit_summary_id.as_deref() {
            Some(_) if !request.audit_fixture_only => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::AuditSummaryInvalid,
                "limited executor preflight requires fixture-only audit ledger metadata",
            )),
            Some(_) => {}
            None => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::MissingAuditSummary,
                "limited executor preflight requires audit ledger metadata before any future executor step",
            )),
        }
    }

    if request.recovery_required {
        match request.recovery_packet_id.as_deref() {
            Some(_) if !request.recovery_fixture_only => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::RecoveryPacketInvalid,
                "limited executor preflight requires a fixture-only recovery packet",
            )),
            Some(_) => {}
            None => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::MissingRecoveryPacket,
                "limited executor preflight requires a recovery packet before any future executor step",
            )),
        }
    }

    if request.staged_confirmation_required {
        blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::StagedConfirmationRequired,
            "limited executor preflight still requires staged user confirmation before any fixture drill can be considered ready",
        ));
    }

    if request.rollback_drill_required {
        blockers.push(WritePreflightBlocker::new(
            WritePreflightBlockerCode::RollbackDrillRequired,
            "limited executor preflight still requires a successful fixture-only rollback drill",
        ));
    }

    for decision_blocker in &request.decision_blockers {
        match decision_blocker.code {
            WriteExecutionBlockerCode::UnsafePath => blockers.push(WritePreflightBlocker::new(
                WritePreflightBlockerCode::UnsafePath,
                decision_blocker.message.clone(),
            )),
            WriteExecutionBlockerCode::SandboxIneligible => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::SandboxIneligible,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::DirtyTreeNotClean => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::DirtyTreePolicyBlocked,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::MissingApproval => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::MissingApprovalToken,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::MissingAuditPlan => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::MissingAuditSummary,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::MissingRollbackManifest => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::MissingRecoveryPacket,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::FixtureRootRequired => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::FixtureRootRequired,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::FixtureRootInsideRepository => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::FixtureRootInsideRepository,
                    decision_blocker.message.clone(),
                ))
            }
            WriteExecutionBlockerCode::SecretContentDetected
            | WriteExecutionBlockerCode::ProductionExecutionBlocked
            | WriteExecutionBlockerCode::ProductionExecutorNotImplemented
            | WriteExecutionBlockerCode::WriteToolsDisabled
            | WriteExecutionBlockerCode::DisabledByDefault => {
                blockers.push(WritePreflightBlocker::new(
                    WritePreflightBlockerCode::DecisionBlocked,
                    decision_blocker.message.clone(),
                ))
            }
            _ => {}
        }
    }

    dedupe_blockers(&mut blockers);

    let has_hard_blocker = blockers.iter().any(|blocker| {
        matches!(
            blocker.code,
            WritePreflightBlockerCode::FixtureRootRequired
                | WritePreflightBlockerCode::FixtureRootUnavailable
                | WritePreflightBlockerCode::FixtureRootInsideRepository
                | WritePreflightBlockerCode::UnsafePath
                | WritePreflightBlockerCode::SandboxIneligible
                | WritePreflightBlockerCode::CleanRepoRequired
                | WritePreflightBlockerCode::DirtyTreePolicyRequired
                | WritePreflightBlockerCode::DirtyTreePolicyBlocked
                | WritePreflightBlockerCode::DecisionBlocked
        )
    });

    let status = if has_hard_blocker {
        WritePreflightStatus::Blocked
    } else if blockers.is_empty() {
        WritePreflightStatus::FixtureOnlyReady
    } else {
        WritePreflightStatus::PreviewOnly
    };

    let safety_summary = WritePreflightSafetySummary {
        repo_root: request.repo_root.clone(),
        fixture_root: request.fixture_root.clone(),
        fixture_root_configured: fixture_root_state.configured,
        fixture_root_outside_repo: fixture_root_state.outside_repo,
        repo_clean: request.repo_clean,
        path_policy_status: request.path_policy_status.clone(),
        dirty_tree_policy_status: request.dirty_tree_policy_status.clone(),
        sandbox_eligible: request.sandbox_eligible,
        decision_mode: request.decision_mode,
        decision_state: request.decision_state,
        production_execution_allowed: false,
        fixture_execution_allowed: false,
        repo_mutation_allowed: false,
        supports_real_execution: false,
    };

    let capabilities = vec![
        capability(
            WritePreflightCapabilityName::FixtureDrillPreview,
            fixture_available,
            false,
            if fixture_available {
                "fixture drill preview is available because the fixture root is explicit and isolated"
            } else {
                "fixture drill preview is unavailable until the fixture root and plan safety checks pass"
            },
        ),
        capability(
            WritePreflightCapabilityName::ProductionExecution,
            false,
            true,
            "production execution remains blocked in this batch",
        ),
        capability(
            WritePreflightCapabilityName::ApprovalToken,
            request.approval_token_id.is_some() && request.approval_fixture_only,
            request.approval_required,
            "preflight requires a fixture-only approval token",
        ),
        capability(
            WritePreflightCapabilityName::AuditLedger,
            request.audit_summary_id.is_some() && request.audit_fixture_only,
            request.audit_required,
            "preflight requires fixture-only audit metadata",
        ),
        capability(
            WritePreflightCapabilityName::RecoveryPacket,
            request.recovery_packet_id.is_some() && request.recovery_fixture_only,
            request.recovery_required,
            "preflight requires a fixture-only recovery packet",
        ),
        capability(
            WritePreflightCapabilityName::StagedConfirmation,
            !request.staged_confirmation_required,
            true,
            "preflight requires staged user confirmation before any future limited executor enablement",
        ),
        capability(
            WritePreflightCapabilityName::RollbackDrill,
            !request.rollback_drill_required,
            true,
            "preflight requires a successful fixture-only rollback drill",
        ),
        capability(
            WritePreflightCapabilityName::RepoMutation,
            false,
            false,
            "repo mutation remains unavailable in this batch",
        ),
    ];

    WritePreflightDecision {
        preflight_id: Uuid::new_v4().to_string(),
        plan_id: request.plan_id.clone(),
        decision_id: request.decision_id.clone(),
        requested_by: request.requested_by.clone(),
        status,
        production_available: false,
        production_execution_allowed: false,
        fixture_available,
        fixture_execution_allowed: false,
        repo_mutation_allowed: false,
        approval_required: request.approval_required,
        audit_required: request.audit_required,
        recovery_required: request.recovery_required,
        required_confirmations: vec![
            "review_plan".to_string(),
            "review_diff".to_string(),
            "review_approval".to_string(),
            "review_recovery".to_string(),
            "final_user_confirmation".to_string(),
        ],
        required_recovery_steps: vec![
            "issue_fixture_only_approval".to_string(),
            "persist_write_audit_metadata".to_string(),
            "build_fixture_recovery_packet".to_string(),
            "complete_fixture_rollback_drill".to_string(),
            "verify_apply_and_rollback_audit".to_string(),
        ],
        blockers,
        capabilities,
        safety_summary,
        approval_token_id: request.approval_token_id.clone(),
        audit_summary_id: request.audit_summary_id.clone(),
        recovery_packet_id: request.recovery_packet_id.clone(),
        supports_real_execution: false,
    }
}

fn capability(
    name: WritePreflightCapabilityName,
    available: bool,
    required: bool,
    detail: impl Into<String>,
) -> WritePreflightCapability {
    WritePreflightCapability {
        name,
        available,
        required,
        detail: detail.into(),
    }
}

fn dedupe_blockers(blockers: &mut Vec<WritePreflightBlocker>) {
    let mut deduped = Vec::with_capacity(blockers.len());
    for blocker in blockers.drain(..) {
        if !deduped
            .iter()
            .any(|existing: &WritePreflightBlocker| existing.code == blocker.code)
        {
            deduped.push(blocker);
        }
    }
    *blockers = deduped;
}

fn decision_blocker_blocks_fixture_availability(blocker: &WriteExecutionBlocker) -> bool {
    matches!(
        blocker.code,
        WriteExecutionBlockerCode::UnsafePath
            | WriteExecutionBlockerCode::SandboxIneligible
            | WriteExecutionBlockerCode::SecretContentDetected
            | WriteExecutionBlockerCode::MissingRollbackManifest
            | WriteExecutionBlockerCode::MissingAuditPlan
            | WriteExecutionBlockerCode::FixtureRootRequired
            | WriteExecutionBlockerCode::FixtureRootInsideRepository
            | WriteExecutionBlockerCode::FixturePathOutsideRoot
            | WriteExecutionBlockerCode::NotFixtureExecution
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixtureRootStatus {
    Missing,
    Unavailable,
    InsideRepo,
    OutsideRepo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FixtureRootEvaluation {
    configured: bool,
    outside_repo: bool,
    status: FixtureRootStatus,
}

fn evaluate_fixture_root(repo_root: &str, fixture_root: Option<&str>) -> FixtureRootEvaluation {
    let Some(fixture_root) = fixture_root else {
        return FixtureRootEvaluation {
            configured: false,
            outside_repo: false,
            status: FixtureRootStatus::Missing,
        };
    };

    let Some(canonical_fixture_root) = canonicalize_existing_dir(Path::new(fixture_root)) else {
        return FixtureRootEvaluation {
            configured: true,
            outside_repo: false,
            status: FixtureRootStatus::Unavailable,
        };
    };

    let Some(canonical_repo_root) = canonicalize_existing_dir(Path::new(repo_root)) else {
        return FixtureRootEvaluation {
            configured: true,
            outside_repo: false,
            status: FixtureRootStatus::Unavailable,
        };
    };

    if canonical_fixture_root == canonical_repo_root
        || canonical_fixture_root.starts_with(&canonical_repo_root)
    {
        return FixtureRootEvaluation {
            configured: true,
            outside_repo: false,
            status: FixtureRootStatus::InsideRepo,
        };
    }

    FixtureRootEvaluation {
        configured: true,
        outside_repo: true,
        status: FixtureRootStatus::OutsideRepo,
    }
}

fn canonicalize_existing_dir(path: &Path) -> Option<PathBuf> {
    let canonical = fs::canonicalize(path).ok()?;
    canonical.is_dir().then_some(canonical)
}

fn path_to_string(path: &Path) -> String {
    path.display().to_string()
}
