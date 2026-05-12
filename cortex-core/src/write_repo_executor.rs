use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepoExecutorMode {
    RepoRootDesignGate,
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
pub enum RepoExecutorBlockerCode {
    RepoRootExecutorDisabled,
    RepoRootMutationBlocked,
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
            preflight_preview_available: false,
            approval_preview_available: false,
            recovery_requirements_available: false,
            attempt_preview_available: false,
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

#[cfg(test)]
mod tests {
    use super::{
        RepoExecutorBlockerCode, RepoExecutorDesignStatus, RepoExecutorGateStatus,
        RepoExecutorMode, build_repo_executor_status,
    };

    #[test]
    fn repo_executor_status_defaults_to_design_gate() {
        let status = build_repo_executor_status();

        assert_eq!(status.design.design_status, RepoExecutorDesignStatus::Ready);
        assert_eq!(status.design.mode, RepoExecutorMode::RepoRootDesignGate);
        assert_eq!(status.design.status, RepoExecutorGateStatus::DisabledByDefault);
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
        assert!(status
            .blockers
            .iter()
            .any(|blocker| blocker.code == RepoExecutorBlockerCode::RepoRootExecutorDisabled));
    }
}