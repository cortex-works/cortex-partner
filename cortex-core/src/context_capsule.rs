use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    types::{
        ContextBudgetDecision, ContextPack, ContextPackItem, ToolResultKind, ToolResultSafety,
    },
    valve::hash_input,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ContextCapsuleKind {
    ToolResult,
    FileExcerpt,
    FileList,
    SearchHits,
    GitStatus,
    GitDiffSummary,
    ProviderHealth,
    Error,
}

impl From<ToolResultKind> for ContextCapsuleKind {
    fn from(value: ToolResultKind) -> Self {
        match value {
            ToolResultKind::TextSummary => Self::ToolResult,
            ToolResultKind::FilePreview => Self::FileExcerpt,
            ToolResultKind::FileList => Self::FileList,
            ToolResultKind::SearchHits => Self::SearchHits,
            ToolResultKind::GitStatus => Self::GitStatus,
            ToolResultKind::GitDiffSummary => Self::GitDiffSummary,
            ToolResultKind::ProviderHealth => Self::ProviderHealth,
            ToolResultKind::Error => Self::Error,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum ContextLevel {
    L0,
    L1,
    L2,
    L3,
    L4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ContextFreshness {
    Current,
    Stale,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextCapsuleSafety {
    pub read_only: bool,
    pub secret_scanned: bool,
    pub raw_output_stored: bool,
}

impl Default for ContextCapsuleSafety {
    fn default() -> Self {
        Self {
            read_only: true,
            secret_scanned: true,
            raw_output_stored: false,
        }
    }
}

impl From<ToolResultSafety> for ContextCapsuleSafety {
    fn from(value: ToolResultSafety) -> Self {
        Self {
            read_only: value.read_only,
            secret_scanned: value.secret_scanned,
            raw_output_stored: value.raw_output_stored,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextCapsule {
    pub capsule_id: String,
    pub project_id: String,
    pub kind: ContextCapsuleKind,
    pub level: ContextLevel,
    pub summary: String,
    pub preview: String,
    pub source_uri: String,
    pub content_hash: String,
    pub freshness: ContextFreshness,
    pub confidence: f64,
    pub noise_score: f64,
    pub token_estimate: u64,
    pub byte_count: u64,
    pub safety: ContextCapsuleSafety,
    pub expandable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SelectedContextCapsule {
    pub capsule: ContextCapsule,
    pub why_selected: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OmittedContextCapsule {
    pub capsule_id: String,
    pub item_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_uri: Option<String>,
    pub token_estimate: u64,
    pub why_omitted: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ContextTraceLane {
    pub lane: String,
    pub hits: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextTrace {
    pub trace_id: String,
    pub request_hash: String,
    pub workflow_id: String,
    pub retrieval: Vec<ContextTraceLane>,
    pub selected_capsules: Vec<String>,
    pub omitted_capsules: Vec<String>,
    pub token_budget: u64,
    pub tokens_sent: u64,
    pub raw_tokens_avoided: u64,
    pub safety_status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextFabricPack {
    pub pack_id: String,
    pub project_id: String,
    pub workflow_id: String,
    pub summary: String,
    pub max_tokens: u64,
    pub selected_capsules: Vec<SelectedContextCapsule>,
    pub omitted_capsules: Vec<OmittedContextCapsule>,
    pub budget_decision: ContextBudgetDecision,
    pub trace: ContextTrace,
    pub safety_status: String,
    pub raw_tokens_avoided: u64,
    pub compact_tokens_sent: u64,
    pub created_from: String,
}

fn capsule_hash(parts: &[&str]) -> String {
    hash_input(&parts.join("\n"))
}

fn capsule_id_from_hash(hash: &str) -> String {
    format!("cap_{}", &hash[..16])
}

fn context_source_uri(item: &ContextPackItem) -> String {
    item.resource_uri
        .clone()
        .or_else(|| item.resource_ref.clone())
        .unwrap_or_else(|| format!("cortex://tool/{}/{}", item.tool_id, item.item_id))
}

pub fn capsule_from_context_pack_item(project_id: &str, item: &ContextPackItem) -> ContextCapsule {
    let preview = item.preview_lines.join("\n");
    let source_uri = context_source_uri(item);
    let content_hash = capsule_hash(&[
        &item.item_id,
        &item.tool_id,
        &item.summary,
        &preview,
        &source_uri,
    ]);
    ContextCapsule {
        capsule_id: capsule_id_from_hash(&content_hash),
        project_id: project_id.to_string(),
        kind: item.kind.into(),
        level: if item.preview_lines.is_empty() {
            ContextLevel::L1
        } else {
            ContextLevel::L2
        },
        summary: item.summary.clone(),
        preview,
        source_uri,
        content_hash,
        freshness: ContextFreshness::Current,
        confidence: 0.86,
        noise_score: 0.05,
        token_estimate: item.token_estimate,
        byte_count: item
            .summary
            .len()
            .saturating_add(item.preview_lines.join("\n").len()) as u64,
        safety: ContextCapsuleSafety::default(),
        expandable: item.resource_uri.is_some(),
        resource_uri: item.resource_uri.clone(),
    }
}

pub fn context_fabric_pack_from_context_pack(
    project_id: &str,
    pack: &ContextPack,
) -> ContextFabricPack {
    let selected_capsules = pack
        .items
        .iter()
        .map(|item| {
            let capsule = capsule_from_context_pack_item(project_id, item);
            SelectedContextCapsule {
                why_selected: format!(
                    "priority {} compact {} selected within tool_context_budget",
                    item.priority, item.tool_id
                ),
                capsule,
            }
        })
        .collect::<Vec<_>>();

    let selected_ids = selected_capsules
        .iter()
        .map(|entry| entry.capsule.capsule_id.clone())
        .collect::<Vec<_>>();

    let omitted_capsules = pack
        .decision
        .omitted_items
        .iter()
        .map(|item_id| {
            let hash = capsule_hash(&[project_id, &pack.workflow_id, item_id]);
            OmittedContextCapsule {
                capsule_id: capsule_id_from_hash(&hash),
                item_id: item_id.clone(),
                source_uri: None,
                token_estimate: 0,
                why_omitted: pack.decision.reason.clone(),
            }
        })
        .collect::<Vec<_>>();

    let omitted_ids = omitted_capsules
        .iter()
        .map(|entry| entry.capsule_id.clone())
        .collect::<Vec<_>>();

    let pack_hash = capsule_hash(&[
        project_id,
        &pack.workflow_id,
        &selected_ids.join(","),
        &omitted_ids.join(","),
        &pack.compact_context_tokens.to_string(),
    ]);
    let pack_id = format!("ctxpack_{}", &pack_hash[..16]);
    let trace_hash = capsule_hash(&[&pack_id, "trace"]);
    let trace_id = format!("ctxtrace_{}", &trace_hash[..16]);
    let summary = format!(
        "{} context pack: {} selected, {} omitted, {} compact tokens sent, {} raw tokens avoided.",
        pack.workflow_id,
        selected_ids.len(),
        omitted_ids.len(),
        pack.compact_context_tokens,
        pack.raw_context_avoided_tokens
    );

    ContextFabricPack {
        pack_id,
        project_id: project_id.to_string(),
        workflow_id: pack.workflow_id.clone(),
        summary,
        max_tokens: pack.budget.max_input_tokens,
        selected_capsules,
        omitted_capsules,
        budget_decision: pack.decision.clone(),
        trace: ContextTrace {
            trace_id,
            request_hash: capsule_hash(&[project_id, &pack.workflow_id]),
            workflow_id: pack.workflow_id.clone(),
            retrieval: vec![ContextTraceLane {
                lane: "compact_dynamic_tools".to_string(),
                hits: pack.items.len() as u64 + pack.decision.omitted_count,
            }],
            selected_capsules: selected_ids,
            omitted_capsules: omitted_ids,
            token_budget: pack.budget.max_input_tokens,
            tokens_sent: pack.compact_context_tokens,
            raw_tokens_avoided: pack.raw_context_avoided_tokens,
            safety_status: pack.safety_status.clone(),
        },
        safety_status: pack.safety_status.clone(),
        raw_tokens_avoided: pack.raw_context_avoided_tokens,
        compact_tokens_sent: pack.compact_context_tokens,
        created_from: "compact_context_pack".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ContextBudget, ContextBudgetDecision, ContextPackItem};

    fn item(item_id: &str, token_estimate: u64) -> ContextPackItem {
        ContextPackItem {
            item_id: item_id.to_string(),
            tool_id: "git.diff_summary".to_string(),
            kind: ToolResultKind::GitDiffSummary,
            priority: 1,
            summary: "Two Rust files changed.".to_string(),
            preview_lines: vec!["cortex-core/src/context_capsule.rs".to_string()],
            token_estimate,
            raw_tokens_avoided: 420,
            omitted_tokens: 12,
            resource_ref: Some("git diff summary".to_string()),
            resource_uri: Some("cortex://dynamic/git.diff_summary/test".to_string()),
        }
    }

    #[test]
    fn capsule_from_pack_item_has_required_contract_fields() {
        let capsule = capsule_from_context_pack_item("default", &item("1:git.diff_summary", 48));

        assert!(capsule.capsule_id.starts_with("cap_"));
        assert_eq!(capsule.project_id, "default");
        assert_eq!(capsule.kind, ContextCapsuleKind::GitDiffSummary);
        assert_eq!(capsule.level, ContextLevel::L2);
        assert!(capsule.expandable);
        assert!(capsule.safety.read_only);
        assert!(capsule.safety.secret_scanned);
        assert!(!capsule.safety.raw_output_stored);
        assert!(!capsule.content_hash.is_empty());
    }

    #[test]
    fn fabric_pack_records_selected_omitted_and_trace() {
        let pack = ContextPack {
            workflow_id: "diff_triage".to_string(),
            budget: ContextBudget::medium(),
            decision: ContextBudgetDecision {
                max_input_tokens: 3_000,
                reserved_output_tokens: 600,
                tool_context_budget: 1_200,
                used_tokens: 48,
                omitted_tokens: 30,
                selected_items: vec!["1:git.diff_summary".to_string()],
                omitted_items: vec!["2:project.files.read".to_string()],
                omitted_count: 1,
                compression_ratio: 0.2,
                reason: "omitted lower-priority tool context to stay within budget".to_string(),
            },
            items: vec![item("1:git.diff_summary", 48)],
            safety_status: "safe".to_string(),
            raw_context_avoided_tokens: 420,
            compact_context_tokens: 48,
            final_prompt_estimate_tokens: 180,
            savings_estimate_percent: 89.0,
            workflow_ready_for_model: true,
        };

        let fabric = context_fabric_pack_from_context_pack("default", &pack);

        assert!(fabric.pack_id.starts_with("ctxpack_"));
        assert_eq!(fabric.selected_capsules.len(), 1);
        assert_eq!(fabric.omitted_capsules.len(), 1);
        assert_eq!(fabric.trace.selected_capsules.len(), 1);
        assert_eq!(fabric.trace.omitted_capsules.len(), 1);
        assert_eq!(fabric.trace.tokens_sent, 48);
        assert_eq!(fabric.raw_tokens_avoided, 420);
        assert!(
            fabric.selected_capsules[0]
                .why_selected
                .contains("tool_context_budget")
        );
        assert!(
            fabric.omitted_capsules[0]
                .why_omitted
                .contains("omitted lower-priority")
        );
    }
}
