use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::valve::hash_input;
use crate::write_executor::{
    WriteExecutionResult, WriteExecutionRollbackHandle, WriteExecutorMode, WriteExecutorState,
};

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
    if !matches!(execution.mode, WriteExecutorMode::FixtureOnly) || !execution.fixture_execution_enabled {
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
            detail: "Recovery packet is available only for fixture-only execution results.".to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "rollback_handle_present".to_string(),
            passed: true,
            detail: "Rollback handle is present and can be used for fixture restore or delete.".to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "production_recovery_supported".to_string(),
            passed: false,
            detail: "Production recovery remains unavailable in this batch.".to_string(),
        },
        WriteRecoverySafetyCheck {
            name: "repo_mutation_detected".to_string(),
            passed: false,
            detail: "No repository mutation was detected for this fixture-only execution.".to_string(),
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