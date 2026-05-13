use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::Utc;
use cortex_core::valve::hash_input;
use cortex_core::write_approval::{WriteApprovalIssueDecision, WriteApprovalScope};
use cortex_core::write_executor::{
    WriteExecutionDecision, WriteExecutionResult, WriteExecutorMode, WriteExecutorState,
};
use cortex_core::write_fixture_executor::{FixtureExecutorResult, FixtureExecutorState};
use cortex_storage::db::{Database, WriteAuditEventRecord};
use uuid::Uuid;

pub fn run_write_audit_status(json: bool) -> Result<()> {
    let db = open_audit_db()?;
    let summary = db.write_audit_summary()?;

    if json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        println!("=== Write Audit Status ===");
        println!("total_events={}", summary.total_events);
        println!("retained_limit={}", summary.retained_limit);
        println!("preview_event_count={}", summary.preview_event_count);
        println!("fixture_event_count={}", summary.fixture_event_count);
        println!(
            "production_event_insert_available={}",
            summary.production_event_insert_available
        );
    }
    Ok(())
}

pub fn run_write_audit_list(limit: usize, json: bool) -> Result<()> {
    let db = open_audit_db()?;
    let rows = db.list_write_audit_events(limit)?;

    if json {
        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else if rows.is_empty() {
        println!("No write audit events found.");
    } else {
        println!(
            "{:<36}  {:<28}  {:<8}  {:<12}  {:<26}",
            "event_id", "event_kind", "scope", "fixture_only", "created_at"
        );
        for row in &rows {
            println!(
                "{:<36}  {:<28}  {:<8}  {:<12}  {:<26}",
                row.event_id, row.event_kind, row.event_scope, row.fixture_only, row.created_at
            );
        }
    }
    Ok(())
}

pub fn run_write_audit_read(id: &str, json: bool) -> Result<()> {
    let db = open_audit_db()?;
    let row = db
        .get_write_audit_event(id)?
        .ok_or_else(|| anyhow::anyhow!("write audit event not found: {id}"))?;

    if json {
        println!("{}", serde_json::to_string_pretty(&row)?);
    } else {
        println!("=== Write Audit Event ===");
        println!("event_id={}", row.event_id);
        println!("plan_id={}", row.plan_id);
        println!(
            "execution_id={}",
            row.execution_id.as_deref().unwrap_or("none")
        );
        println!(
            "approval_token_id={}",
            row.approval_token_id.as_deref().unwrap_or("none")
        );
        println!("event_kind={}", row.event_kind);
        println!("event_scope={}", row.event_scope);
        println!("redacted_summary={}", row.redacted_summary);
        println!("fixture_only={}", row.fixture_only);
        println!("production_allowed={}", row.production_allowed);
        println!("created_at={}", row.created_at);
    }
    Ok(())
}

pub fn record_write_executor_decision(decision: &WriteExecutionDecision) -> Result<()> {
    if !matches!(decision.mode, WriteExecutorMode::FixtureOnly) {
        return Ok(());
    }

    let event_kind = if decision.blockers.is_empty() {
        "fixture_decision_preview"
    } else {
        "fixture_decision_blocked"
    };
    let redacted_summary = if decision.blockers.is_empty() {
        "fixture-only executor decision preview recorded"
    } else {
        "blocked fixture-only executor decision preview recorded"
    };

    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: decision.plan_id.clone(),
        execution_id: Some(decision.execution_id.clone()),
        approval_token_id: None,
        event_kind: event_kind.to_string(),
        event_scope: "preview".to_string(),
        redacted_summary: redacted_summary.to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} execution_id={} state={:?} blockers={}",
            decision.plan_id,
            decision.execution_id,
            decision.state,
            decision.blockers.len(),
        )),
        repo_context_hash: Some(hash_input(&format!(
            "plan_id={} execution_id={} mode={:?} fixture_execution_enabled={} repo_mutation_allowed={}",
            decision.plan_id,
            decision.execution_id,
            decision.mode,
            decision.fixture_execution_enabled,
            decision.repo_mutation_allowed,
        ))),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
    .map(|_| ())
}

pub fn record_write_approval_issue(issued: &WriteApprovalIssueDecision) -> Result<()> {
    if !matches!(issued.scope, WriteApprovalScope::FixtureOnly) {
        return Ok(());
    }

    let event_kind = if issued.issued {
        "approval_token_issued"
    } else {
        "approval_token_denied"
    };
    let redacted_summary = if issued.issued {
        "fixture-only approval token metadata recorded"
    } else {
        "fixture-only approval issue denial recorded"
    };

    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: issued.plan_id.clone(),
        execution_id: issued
            .execution_id
            .clone()
            .or_else(|| issued.decision_id.clone()),
        approval_token_id: issued.token.as_ref().map(|token| token.token_id.clone()),
        event_kind: event_kind.to_string(),
        event_scope: "preview".to_string(),
        redacted_summary: redacted_summary.to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} decision_id={:?} execution_id={:?} issued={} denial_reason={:?}",
            issued.plan_id,
            issued.decision_id,
            issued.execution_id,
            issued.issued,
            issued.denial_reason,
        )),
        repo_context_hash: issued
            .token
            .as_ref()
            .and_then(|token| token.repo_context_hash.clone()),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
    .map(|_| ())
}

pub fn record_write_execution_result(result: &WriteExecutionResult) -> Result<()> {
    if !matches!(result.mode, WriteExecutorMode::FixtureOnly) || !result.fixture_execution_enabled {
        return Ok(());
    }

    let (event_kind, redacted_summary) = match result.state {
        WriteExecutorState::AppliedInFixture => {
            ("fixture_apply", "fixture-only apply metadata recorded")
        }
        WriteExecutorState::CompletedFixtureOnly => (
            "fixture_rollback",
            "fixture-only rollback metadata recorded",
        ),
        _ => return Ok(()),
    };

    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: result.plan_id.clone(),
        execution_id: Some(result.execution_id.clone()),
        approval_token_id: None,
        event_kind: event_kind.to_string(),
        event_scope: "fixture".to_string(),
        redacted_summary: redacted_summary.to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} execution_id={} state={:?} files={} audit_events={}",
            result.plan_id,
            result.execution_id,
            result.state,
            result.files.len(),
            result.audit_events.len(),
        )),
        repo_context_hash: Some(hash_input(&format!(
            "plan_id={} execution_id={} fixture_root={:?} repo_mutated={} production_mutated={}",
            result.plan_id,
            result.execution_id,
            result.fixture_root,
            result.repo_mutated,
            result.production_mutated,
        ))),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
    .map(|_| ())
}

pub fn record_fixture_executor_apply_request(
    plan_id: &str,
    execution_id: &str,
    approval_token_id: Option<&str>,
    target_path: &str,
) -> Result<String> {
    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: plan_id.to_string(),
        execution_id: Some(execution_id.to_string()),
        approval_token_id: approval_token_id.map(str::to_string),
        event_kind: "fixture_apply_requested".to_string(),
        event_scope: "fixture".to_string(),
        redacted_summary: "fixture-only apply request metadata recorded".to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} execution_id={} target_path={}",
            plan_id, execution_id, target_path,
        )),
        repo_context_hash: Some(hash_input(&format!(
            "plan_id={} execution_id={} target_path={} scope=fixture_apply_requested",
            plan_id, execution_id, target_path,
        ))),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
}

pub fn record_fixture_executor_rollback_request(
    plan_id: &str,
    execution_id: &str,
    target_path: &str,
) -> Result<String> {
    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: plan_id.to_string(),
        execution_id: Some(execution_id.to_string()),
        approval_token_id: None,
        event_kind: "fixture_rollback_requested".to_string(),
        event_scope: "fixture".to_string(),
        redacted_summary: "fixture-only rollback request metadata recorded".to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} execution_id={} target_path={}",
            plan_id, execution_id, target_path,
        )),
        repo_context_hash: Some(hash_input(&format!(
            "plan_id={} execution_id={} target_path={} scope=fixture_rollback_requested",
            plan_id, execution_id, target_path,
        ))),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
}

pub fn record_fixture_executor_result(
    result: &FixtureExecutorResult,
    approval_token_id: Option<&str>,
) -> Result<String> {
    let (event_kind, redacted_summary) = match result.state {
        FixtureExecutorState::AppliedFixtureOnly => {
            ("fixture_apply", "fixture-only apply metadata recorded")
        }
        FixtureExecutorState::RolledBackFixtureOnly => (
            "fixture_rollback",
            "fixture-only rollback metadata recorded",
        ),
        FixtureExecutorState::Blocked => (
            "fixture_apply_blocked",
            "fixture-only apply block metadata recorded",
        ),
    };

    insert_event(WriteAuditEventRecord {
        event_id: Uuid::new_v4().to_string(),
        plan_id: result.plan_id.clone(),
        execution_id: Some(result.execution_id.clone()),
        approval_token_id: approval_token_id.map(str::to_string),
        event_kind: event_kind.to_string(),
        event_scope: "fixture".to_string(),
        redacted_summary: redacted_summary.to_string(),
        detail_hash: hash_input(&format!(
            "plan_id={} execution_id={} state={:?} blockers={} audit_events={}",
            result.plan_id,
            result.execution_id,
            result.state,
            result.blockers.len(),
            result.audit_event_ids.len(),
        )),
        repo_context_hash: Some(hash_input(&format!(
            "plan_id={} execution_id={} fixture_root={} target_path={} repo_mutation={} production_execution={}",
            result.plan_id,
            result.execution_id,
            result.fixture_root,
            result.target_path,
            result.repo_mutation,
            result.production_execution,
        ))),
        production_allowed: false,
        fixture_only: true,
        created_at: Utc::now().to_rfc3339(),
    })
}

fn insert_event(record: WriteAuditEventRecord) -> Result<String> {
    let event_id = record.event_id.clone();
    let db = open_audit_db()?;
    db.insert_write_audit_event(&record)
        .context("failed to persist write audit event")?;
    Ok(event_id)
}

fn open_audit_db() -> Result<Database> {
    let data_dir = data_dir();
    std::fs::create_dir_all(&data_dir)
        .with_context(|| format!("failed to create data dir {}", data_dir.display()))?;
    let db_path = data_dir.join("cortex.db");
    let db = Database::open(&db_path)
        .with_context(|| format!("failed to open write audit db {}", db_path.display()))?;
    db.migrate().context("failed to migrate write audit db")?;
    Ok(db)
}

fn data_dir() -> PathBuf {
    std::env::var("CORTEX_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".cortex")
        })
}
