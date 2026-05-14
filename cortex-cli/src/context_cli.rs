use anyhow::Result;
use serde_json::json;

use crate::{context_support, open_db, partner_workflow};

fn print_pack_text(context_pack: &cortex_core::context_capsule::ContextFabricPack) {
    println!("context_pack_id: {}", context_pack.pack_id);
    println!("workflow_id: {}", context_pack.workflow_id);
    println!("summary: {}", context_pack.summary);
    println!(
        "selected_capsules: {}",
        context_pack.selected_capsules.len()
    );
    println!("omitted_capsules: {}", context_pack.omitted_capsules.len());
    println!("compact_tokens_sent: {}", context_pack.compact_tokens_sent);
    println!("raw_tokens_avoided: {}", context_pack.raw_tokens_avoided);
}

pub(crate) fn run_pack(
    workflow: &str,
    max_tokens: Option<u64>,
    project_id: &str,
    json_output: bool,
) -> Result<()> {
    let guardrails = max_tokens.map(|value| partner_workflow::PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..partner_workflow::PartnerPlannerGuardrails::default()
    });
    let context_pack =
        context_support::build_context_pack(workflow, project_id, guardrails.as_ref());

    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true,
                "context_pack": context_pack,
            }))?
        );
    } else {
        print_pack_text(&context_pack);
    }

    Ok(())
}

pub(crate) fn run_ingest(
    workflow: &str,
    max_tokens: Option<u64>,
    project_id: &str,
    json_output: bool,
) -> Result<()> {
    let db = open_db()?;
    let guardrails = max_tokens.map(|value| partner_workflow::PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..partner_workflow::PartnerPlannerGuardrails::default()
    });
    let ingested =
        context_support::ingest_context_pack(&db, workflow, project_id, guardrails.as_ref())?;
    let context_pack = ingested.context_pack;
    let created_at = ingested.created_at;

    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true,
                "persisted": true,
                "project_id": project_id,
                "created_at": created_at,
                "context_pack": context_pack,
                "stored": {
                    "pack_id": context_pack.pack_id,
                    "trace_id": context_pack.trace.trace_id,
                    "selected_capsules": context_pack.selected_capsules.len(),
                    "omitted_capsules": context_pack.omitted_capsules.len(),
                }
            }))?
        );
    } else {
        println!("persisted: true");
        println!("project_id: {}", project_id);
        println!("created_at: {}", created_at);
        print_pack_text(&context_pack);
    }

    Ok(())
}

pub(crate) fn run_query(
    text: &str,
    project_id: &str,
    limit: usize,
    json_output: bool,
) -> Result<()> {
    let db = open_db()?;
    let hits = context_support::query_context_items(&db, project_id, text, limit)?;

    if json_output {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": true,
                "project_id": project_id,
                "query": text,
                "hit_count": hits.len(),
                "hits": hits,
            }))?
        );
    } else if hits.is_empty() {
        println!(
            "No context hits for project_id={} query={}",
            project_id, text
        );
    } else {
        println!("project_id: {}", project_id);
        println!("query: {}", text);
        println!("hit_count: {}", hits.len());
        for hit in hits {
            println!(
                "- {} [{}] score={} tokens={} uri={}",
                hit.summary.unwrap_or_else(|| "(no summary)".to_string()),
                hit.kind,
                hit.score,
                hit.token_estimate,
                hit.source_uri,
            );
        }
    }

    Ok(())
}
