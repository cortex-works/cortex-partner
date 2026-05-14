use anyhow::Result;
use chrono::Utc;
use cortex_core::context_capsule::{ContextFabricPack, context_fabric_pack_from_context_pack};
use cortex_storage::db::{ContextQueryHit, Database};

use crate::partner_workflow::{self, PartnerPlannerGuardrails};

pub(crate) struct IngestedContextPack {
    pub context_pack: ContextFabricPack,
    pub created_at: String,
}

pub(crate) fn build_context_pack(
    workflow: &str,
    project_id: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> ContextFabricPack {
    let compact_pack =
        partner_workflow::context_pack_for_workflow_with_guardrails(workflow, guardrails);
    context_fabric_pack_from_context_pack(project_id, &compact_pack)
}

pub(crate) fn ingest_context_pack(
    db: &Database,
    workflow: &str,
    project_id: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> Result<IngestedContextPack> {
    let context_pack = build_context_pack(workflow, project_id, guardrails);
    let created_at = Utc::now().to_rfc3339();
    db.ingest_context_fabric_pack(&context_pack, &created_at)?;
    Ok(IngestedContextPack {
        context_pack,
        created_at,
    })
}

pub(crate) fn query_context_items(
    db: &Database,
    project_id: &str,
    text: &str,
    limit: usize,
) -> Result<Vec<ContextQueryHit>> {
    Ok(db.query_context_items(project_id, text, limit)?)
}
