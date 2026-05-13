use std::path::{Component, Path, PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::valve::hash_input;
use crate::write_executor::{
    WriteExecutionDecision, WriteExecutionResult, WriteExecutionRollbackHandle, WriteExecutorMode,
    WriteExecutorState,
};
use crate::write_plan::{WritePlan, WritePlanOperationKind};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WriteRecoveryStatus {
    FixtureOnlyReady,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteRecoveryInstruction {
    pub step: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteRecoverySafetyCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteRecoveryFileEntry {
    pub target_path: String,
    pub fixture_path: Option<String>,
    pub snapshot_path: Option<String>,
    pub original_content_hash: Option<String>,
    pub content_hash_after: Option<String>,
    pub rollback_available: bool,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct WriteRecoveryPacket {
    pub plan_id: String,
    pub execution_id: String,
    pub status: WriteRecoveryStatus,
    pub fixture_root: String,
    pub rollback_handle: WriteExecutionRollbackHandle,
    pub files: Vec<WriteRecoveryFileEntry>,
    pub repo_root_hash: String,
    pub recovery_instructions: Vec<WriteRecoveryInstruction>,
    pub safety_checks: Vec<WriteRecoverySafetyCheck>,
    pub production_recovery_supported: bool,
    pub repo_mutation_detected: bool,
}

pub fn build_write_recovery_packet(
    execution: &WriteExecutionResult,
) -> Result<WriteRecoveryPacket, String> {
    if !matches!(execution.mode, WriteExecutorMode::FixtureOnly)
        || !execution.fixture_execution_enabled
    {
        return Err("write recovery packet requires fixture-only execution JSON".to_string());
    }

    if matches!(execution.state, WriteExecutorState::Blocked) {
        return Err("write recovery packet rejects blocked execution JSON".to_string());
    }

    let rollback_handle = execution
        .rollback_handle
        .clone()
        .ok_or_else(|| "write recovery packet requires a rollback handle".to_string())?;
    let fixture_root = execution
        .fixture_root
        .clone()
        .unwrap_or_else(|| rollback_handle.fixture_root.clone());
    let repo_root_hash = hash_input(&rollback_handle.repo_root);
    let repo_mutation_detected = execution.repo_mutated || execution.production_mutated;

    if repo_mutation_detected {
        return Err("write recovery packet rejects repo-mutating execution JSON".to_string());
    }

    let files = execution
        .files
        .iter()
        .map(|file| WriteRecoveryFileEntry {
            target_path: file.target_path.clone(),
            fixture_path: file.fixture_path.clone(),
            snapshot_path: file.snapshot_path.clone(),
            original_content_hash: file.original_content_hash.clone(),
            content_hash_after: file.content_hash_after.clone(),
            rollback_available: rollback_handle.target_path == file.target_path,
            blocked_reason: file.blocked_reason.clone(),
        })
        .collect();

    let recovery_instructions = vec![
        WriteRecoveryInstruction {
            step: "Inspect fixture output".to_string(),
            detail: format!(
                "Review the fixture-only file under {} before any follow-up work.",
                fixture_root
            ),
        },
        WriteRecoveryInstruction {
            step: "Use rollback handle".to_string(),
            detail: format!(
                "Use rollback id {} if you need to restore the fixture output.",
                rollback_handle.rollback_id
            ),
        },
        WriteRecoveryInstruction {
            step: "Run fixture rollback".to_string(),
            detail: "Use `cortex tools write-executor-fixture-rollback --execution-json <file> --json` to restore or delete the fixture target without touching repo files.".to_string(),
        },
    ];
    let safety_checks = vec![
        WriteRecoverySafetyCheck {
            name: "fixture_only_execution".to_string(),
            passed: true,
            detail: "Recovery packet is available only for fixture-only execution results."
                .to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "rollback_handle_present".to_string(),
            passed: true,
            detail: "Rollback handle is present and can be used for fixture restore or delete."
                .to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "production_recovery_supported".to_string(),
            passed: false,
            detail: "Production recovery remains unavailable in this batch.".to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "repo_mutation_detected".to_string(),
            passed: false,
            detail: "No repository mutation was detected for this fixture-only execution."
                .to_string(),
        },
    ];

    Ok(WriteRecoveryPacket {
        plan_id: execution.plan_id.clone(),
        execution_id: execution.execution_id.clone(),
        status: WriteRecoveryStatus::FixtureOnlyReady,
        fixture_root,
        rollback_handle,
        files,
        repo_root_hash,
        recovery_instructions,
        safety_checks,
        production_recovery_supported: false,
        repo_mutation_detected: false,
    })
}

pub fn build_write_recovery_packet_from_plan(
    plan: &WritePlan,
    decision: &WriteExecutionDecision,
    fixture_root: &Path,
) -> Result<WriteRecoveryPacket, String> {
    if !matches!(decision.mode, WriteExecutorMode::FixtureOnly)
        || !decision.fixture_execution_enabled
        || decision.production_execution_enabled
        || decision.repo_mutation_allowed
    {
        return Err(
            "write recovery packet requires a non-production fixture-only executor decision"
                .to_string(),
        );
    }

    if matches!(decision.state, WriteExecutorState::Blocked) || !decision.blockers.is_empty() {
        return Err(
            "write recovery packet requires a non-blocked fixture-only executor decision"
                .to_string(),
        );
    }

    if !fixture_root.is_absolute() {
        return Err("write recovery packet requires an absolute fixture root".to_string());
    }

    let repo_root = canonicalize_existing_dir(Path::new(&plan.path_policy.project_root_display))
        .ok_or_else(|| {
            "write recovery packet could not resolve the project root safely".to_string()
        })?;
    let fixture_root = canonicalize_existing_dir(fixture_root)
        .ok_or_else(|| "write recovery packet requires an existing fixture root".to_string())?;

    if fixture_root == repo_root || fixture_root.starts_with(&repo_root) {
        return Err(
            "write recovery packet requires a fixture root outside the repository root".to_string(),
        );
    }

    let operation = plan.operations.first().ok_or_else(|| {
        "write recovery packet requires at least one write-plan operation".to_string()
    })?;
    if !matches!(
        operation.operation_kind,
        WritePlanOperationKind::Replace | WritePlanOperationKind::Create
    ) {
        return Err(
            "write recovery packet supports only replace and create write-plan operations"
                .to_string(),
        );
    }

    let target_path = plan
        .path_policy
        .normalized_relative_path
        .clone()
        .unwrap_or_else(|| operation.target_path.clone());
    let repo_target_path = join_under_root(&repo_root, &target_path).ok_or_else(|| {
        "write recovery packet target path escaped the repository root".to_string()
    })?;
    let fixture_path = join_under_root(&fixture_root, &target_path)
        .ok_or_else(|| "write recovery packet target path escaped the fixture root".to_string())?;

    let original_content = std::fs::read_to_string(&repo_target_path).ok();
    let original_content_hash = original_content.as_deref().map(hash_input);
    let snapshot_path = original_content.as_deref().map(|_| {
        fixture_root
            .join(".cortex-write-executor")
            .join(&decision.execution_id)
            .join("snapshot")
            .join(&target_path)
    });
    let content_hash_after = operation.proposed_text.as_deref().map(hash_input);
    let rollback_handle = WriteExecutionRollbackHandle {
        rollback_id: Uuid::new_v4().to_string(),
        plan_id: plan.plan_id.clone(),
        repo_root: repo_root.display().to_string(),
        fixture_root: fixture_root.display().to_string(),
        target_path: target_path.clone(),
        fixture_path: fixture_path.display().to_string(),
        snapshot_path: snapshot_path
            .as_ref()
            .map(|path| path.display().to_string()),
        original_content_hash: original_content_hash.clone(),
    };

    Ok(WriteRecoveryPacket {
        plan_id: plan.plan_id.clone(),
        execution_id: decision.execution_id.clone(),
        status: WriteRecoveryStatus::FixtureOnlyReady,
        fixture_root: fixture_root.display().to_string(),
        rollback_handle,
        files: vec![WriteRecoveryFileEntry {
            target_path,
            fixture_path: Some(fixture_path.display().to_string()),
            snapshot_path: snapshot_path.as_ref().map(|path| path.display().to_string()),
            original_content_hash,
            content_hash_after,
            rollback_available: true,
            blocked_reason: None,
        }],
        repo_root_hash: hash_input(&repo_root.display().to_string()),
        recovery_instructions: vec![
            WriteRecoveryInstruction {
                step: "Review recovery packet".to_string(),
                detail: "Confirm the fixture target, snapshot path, and rollback handle before fixture apply runs.".to_string(),
            },
            WriteRecoveryInstruction {
                step: "Use recorded rollback handle".to_string(),
                detail: format!(
                    "Use rollback id {} with the fixture-only rollback command after apply completes.",
                    decision.execution_id
                ),
            },
        ],
        safety_checks: vec![
            WriteRecoverySafetyCheck {
                name: "fixture_only_decision".to_string(),
                passed: true,
                detail: "Recovery packet is available only for non-blocked fixture-only executor decisions.".to_string(),
            },
            WriteRecoverySafetyCheck {
                name: "production_recovery_supported".to_string(),
                passed: false,
                detail: "Production recovery remains unavailable in this batch.".to_string(),
            },
            WriteRecoverySafetyCheck {
                name: "repo_mutation_detected".to_string(),
                passed: false,
                detail: "No repository mutation was detected while preparing this fixture-only recovery packet.".to_string(),
            },
        ],
        production_recovery_supported: false,
        repo_mutation_detected: false,
    })
}

fn canonicalize_existing_dir(path: &Path) -> Option<PathBuf> {
    if !path.is_dir() {
        return None;
    }
    std::fs::canonicalize(path).ok()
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
