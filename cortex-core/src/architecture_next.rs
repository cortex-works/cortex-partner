use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    write_readiness_decision::WriteReadinessBlocker,
    write_readiness_freeze::{WriteReadinessFreeze, build_write_readiness_freeze},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArchitectureNextStatus {
    ReadyForContinuousArchitectureWork,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArchitectureWorkCategory {
    DocsOnly,
    SchemaOnly,
    MetadataOnlyMcp,
    DashboardVisibility,
    ProofOnly,
    LocalFixtureOnly,
    ForbiddenWithoutExplicitReleaseOrWriteApproval,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArchitectureBlockedAction {
    ReleasePublish,
    TagCreateOrMove,
    LiveProviderExecution,
    ProductionWriteEnablement,
    ExecuteRealEnablement,
    WriteCapableMcpToolExposure,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ArchitectureWorkItem {
    pub id: String,
    pub label: String,
    pub category: ArchitectureWorkCategory,
    pub summary: String,
    pub requires_explicit_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ArchitectureBlockedActionItem {
    pub action: ArchitectureBlockedAction,
    pub label: String,
    pub category: ArchitectureWorkCategory,
    pub summary: String,
    pub blocked_without_explicit_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct ArchitectureNextPlan {
    pub architecture_next_status: ArchitectureNextStatus,
    pub continuous_architecture_work_allowed: bool,
    pub irreversible_actions_blocked: bool,
    pub release_actions_blocked: bool,
    pub live_provider_actions_blocked: bool,
    pub production_write_actions_blocked: bool,
    pub proof_health_status: String,
    pub write_readiness_status: String,
    pub write_readiness_freeze_status: String,
    pub remaining_blockers: Vec<WriteReadinessBlocker>,
    pub next_safe_work_items: Vec<ArchitectureWorkItem>,
    pub blocked_irreversible_work_items: Vec<ArchitectureBlockedActionItem>,
    pub docs_references: Vec<String>,
}

pub fn build_architecture_next_plan(proof_health: &Value) -> ArchitectureNextPlan {
    let freeze = build_write_readiness_freeze(proof_health);
    build_architecture_next_plan_from_freeze(&freeze)
}

pub fn build_architecture_next_plan_from_freeze(
    freeze: &WriteReadinessFreeze,
) -> ArchitectureNextPlan {
    ArchitectureNextPlan {
        architecture_next_status: ArchitectureNextStatus::ReadyForContinuousArchitectureWork,
        continuous_architecture_work_allowed: true,
        irreversible_actions_blocked: true,
        release_actions_blocked: true,
        live_provider_actions_blocked: true,
        production_write_actions_blocked: true,
        proof_health_status: freeze.proof_health_status.clone(),
        write_readiness_status: serde_json::to_value(freeze.write_readiness_status)
            .ok()
            .and_then(|value| value.as_str().map(ToOwned::to_owned))
            .unwrap_or_else(|| "not_ready".to_string()),
        write_readiness_freeze_status: "frozen".to_string(),
        remaining_blockers: freeze.blockers.clone(),
        next_safe_work_items: vec![
            ArchitectureWorkItem {
                id: "docs-refresh".to_string(),
                label: "Refresh frozen-state docs".to_string(),
                category: ArchitectureWorkCategory::DocsOnly,
                summary: "Update roadmap, decision packets, README, and closure notes to reflect the current frozen boundary and safe follow-on architecture work.".to_string(),
                requires_explicit_approval: false,
            },
            ArchitectureWorkItem {
                id: "schema-modeling".to_string(),
                label: "Model future architecture schema".to_string(),
                category: ArchitectureWorkCategory::SchemaOnly,
                summary: "Add metadata-only schemas for future readiness architecture without enabling release, tag, live-provider, or write execution flows.".to_string(),
                requires_explicit_approval: false,
            },
            ArchitectureWorkItem {
                id: "mcp-metadata".to_string(),
                label: "Extend metadata-only MCP visibility".to_string(),
                category: ArchitectureWorkCategory::MetadataOnlyMcp,
                summary: "Expose architecture planning state over read-only MCP tools while keeping executable write tools unavailable.".to_string(),
                requires_explicit_approval: false,
            },
            ArchitectureWorkItem {
                id: "dashboard-status".to_string(),
                label: "Add dashboard architecture visibility".to_string(),
                category: ArchitectureWorkCategory::DashboardVisibility,
                summary: "Render current frozen state, safe next architecture work, and blocked irreversible actions as labels only.".to_string(),
                requires_explicit_approval: false,
            },
            ArchitectureWorkItem {
                id: "proof-coverage".to_string(),
                label: "Extend proof coverage".to_string(),
                category: ArchitectureWorkCategory::ProofOnly,
                summary: "Add proof scripts, proof-health inventory, and meta-audit coverage for new architecture-only status surfaces.".to_string(),
                requires_explicit_approval: false,
            },
            ArchitectureWorkItem {
                id: "fixture-validation".to_string(),
                label: "Validate with local fixtures".to_string(),
                category: ArchitectureWorkCategory::LocalFixtureOnly,
                summary: "Use local temp-dir fixtures and dry-run metadata to validate architecture surfaces without repository mutation.".to_string(),
                requires_explicit_approval: false,
            },
        ],
        blocked_irreversible_work_items: vec![
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::ReleasePublish,
                label: "Publish release artifacts".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "Release publishing remains blocked in normal mode and requires explicit approval.".to_string(),
                blocked_without_explicit_approval: true,
            },
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::TagCreateOrMove,
                label: "Create or move git tags".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "Tag creation or movement remains blocked in normal mode and requires explicit approval.".to_string(),
                blocked_without_explicit_approval: true,
            },
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::LiveProviderExecution,
                label: "Call live providers".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "Live provider execution remains env-gated and unavailable in normal architecture work.".to_string(),
                blocked_without_explicit_approval: true,
            },
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::ProductionWriteEnablement,
                label: "Enable production writes".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "Production write enablement remains blocked until the modeled write-readiness blockers are resolved and explicit approval exists.".to_string(),
                blocked_without_explicit_approval: true,
            },
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::ExecuteRealEnablement,
                label: "Enable Execute Real".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "Execute Real remains disabled and cannot be enabled during normal architecture-only work.".to_string(),
                blocked_without_explicit_approval: true,
            },
            ArchitectureBlockedActionItem {
                action: ArchitectureBlockedAction::WriteCapableMcpToolExposure,
                label: "Expose write-capable MCP tools".to_string(),
                category: ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval,
                summary: "MCP surfaces must remain metadata-only and cannot expose write-capable tools during normal architecture work.".to_string(),
                blocked_without_explicit_approval: true,
            },
        ],
        docs_references: vec![
            "docs/beta-readiness-roadmap.md".to_string(),
            "docs/beta-planning-packet.md".to_string(),
            "docs/beta-batch-t-write-readiness-freeze-closure.md".to_string(),
            "docs/write-readiness-decision-packet.md".to_string(),
            "docs/write-tool-safety-model.md".to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        ArchitectureBlockedAction, ArchitectureNextStatus, ArchitectureWorkCategory,
        build_architecture_next_plan,
    };
    use crate::write_readiness_decision::WriteReadinessBlocker;

    #[test]
    fn architecture_next_plan_allows_safe_continuation() {
        let plan = build_architecture_next_plan(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert_eq!(
            plan.architecture_next_status,
            ArchitectureNextStatus::ReadyForContinuousArchitectureWork
        );
        assert!(plan.continuous_architecture_work_allowed);
        assert!(plan.irreversible_actions_blocked);
        assert!(plan.release_actions_blocked);
        assert!(plan.live_provider_actions_blocked);
        assert!(plan.production_write_actions_blocked);
        assert_eq!(plan.proof_health_status, "pass");
        assert_eq!(plan.write_readiness_status, "not_ready");
        assert_eq!(plan.write_readiness_freeze_status, "frozen");
        assert!(
            plan.remaining_blockers
                .contains(&WriteReadinessBlocker::ExecuteRealDisabled)
        );
    }

    #[test]
    fn architecture_next_plan_lists_safe_categories_and_blocked_actions() {
        let plan = build_architecture_next_plan(&json!({
            "status": "pass",
            "write_tools_enabled": false,
            "mcp_executable_write_tools": false,
        }));

        assert!(
            plan.next_safe_work_items
                .iter()
                .any(|item| item.category == ArchitectureWorkCategory::DocsOnly)
        );
        assert!(
            plan.next_safe_work_items
                .iter()
                .any(|item| item.category == ArchitectureWorkCategory::MetadataOnlyMcp)
        );
        assert!(
            plan.next_safe_work_items
                .iter()
                .any(|item| item.category == ArchitectureWorkCategory::LocalFixtureOnly)
        );
        assert!(
            plan.blocked_irreversible_work_items
                .iter()
                .any(|item| item.action == ArchitectureBlockedAction::ProductionWriteEnablement)
        );
        assert!(
            plan.blocked_irreversible_work_items
                .iter()
                .all(|item| item.category
                    == ArchitectureWorkCategory::ForbiddenWithoutExplicitReleaseOrWriteApproval)
        );
    }
}
