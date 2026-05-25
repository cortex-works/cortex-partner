use std::path::Path;

use cortex_core::{
    context_capsule::{ContextCapsule, ContextFabricPack},
    types::{PartnerScoreDimensions, mixed_mode_status},
    valve::{ContextFitter, hash_input},
};
use rusqlite::{Connection, params};
use serde::Serialize;

const DEFAULT_SNAPSHOT_RETENTION: i64 = 150;
const DEFAULT_WRITE_AUDIT_RETENTION: i64 = 500;

fn snapshot_retention_limit() -> i64 {
    std::env::var("CORTEX_COMPACT_SNAPSHOT_RETENTION")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_SNAPSHOT_RETENTION)
}

fn write_audit_retention_limit() -> i64 {
    std::env::var("CORTEX_WRITE_AUDIT_RETENTION")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_WRITE_AUDIT_RETENTION)
}

fn clamp_u64_to_i64(value: u64) -> i64 {
    value.min(i64::MAX as u64) as i64
}

fn context_secret_scan_status(capsule: &ContextCapsule) -> &'static str {
    if capsule.safety.secret_scanned {
        "clean"
    } else {
        "unknown"
    }
}

fn context_freshness_status(capsule: &ContextCapsule) -> &'static str {
    match capsule.freshness {
        cortex_core::context_capsule::ContextFreshness::Current => "current",
        cortex_core::context_capsule::ContextFreshness::Stale => "stale",
        cortex_core::context_capsule::ContextFreshness::Unknown => "unknown",
    }
}

fn context_chunk_hash(capsule: &ContextCapsule) -> String {
    hash_input(&format!(
        "{}\n{}\n{}",
        capsule.content_hash, capsule.summary, capsule.preview
    ))
}

fn context_storage_item_id(project_id: &str, capsule: &ContextCapsule) -> String {
    let namespaced = hash_input(&format!("{}\n{}", project_id, capsule.capsule_id));
    format!("cap_{}", &namespaced[..16])
}

fn context_source_namespace(source_uri: &str) -> String {
    source_uri
        .rsplit_once('/')
        .map(|(namespace, _)| namespace.to_string())
        .filter(|namespace| !namespace.is_empty())
        .unwrap_or_else(|| source_uri.to_string())
}

fn serialize_json<T: Serialize>(value: &T) -> Result<String, rusqlite::Error> {
    serde_json::to_string(value)
        .map_err(|err| rusqlite::Error::ToSqlConversionFailure(Box::new(err)))
}

fn context_query_terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    for raw in text.split(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '-') {
        let term = raw.trim();
        if term.len() < 2 {
            continue;
        }
        if terms.iter().any(|existing| existing == term) {
            continue;
        }
        terms.push(term.to_string());
        if terms.len() >= 8 {
            break;
        }
    }
    terms
}

fn score_context_item(row: &ContextItemRow, terms: &[String]) -> (i64, u64) {
    let summary_l0 = row.summary_l0.as_deref().unwrap_or("").to_lowercase();
    let summary_l1 = row.summary_l1.as_deref().unwrap_or("").to_lowercase();
    let preview = row.preview.as_deref().unwrap_or("").to_lowercase();
    let source_uri = row.source_uri.to_lowercase();
    let path = row.path.as_deref().unwrap_or("").to_lowercase();

    let mut score = 0i64;
    let mut matched_terms = 0u64;

    for term in terms {
        let mut matched = false;
        if summary_l0.contains(term) {
            score += 8;
            matched = true;
        }
        if summary_l1.contains(term) {
            score += 5;
            matched = true;
        }
        if preview.contains(term) {
            score += 3;
            matched = true;
        }
        if source_uri.contains(term) || path.contains(term) {
            score += 2;
            matched = true;
        }
        if matched {
            matched_terms += 1;
        }
    }

    if row.freshness_status == "current" {
        score += 1;
    }
    if row.secret_scan_status == "clean" {
        score += 1;
    }

    (score, matched_terms)
}

#[derive(Debug, Clone)]
pub struct SnapshotStorageSummary {
    pub total_snapshots: i64,
    pub retained_limit: i64,
    pub total_source_bytes: i64,
    pub total_response_bytes: i64,
    pub total_compact_json_bytes: i64,
    pub oldest_created_at: Option<String>,
    pub newest_created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WriteAuditStorageSummary {
    pub total_events: i64,
    pub retained_limit: i64,
    pub preview_event_count: i64,
    pub fixture_event_count: i64,
    pub production_event_insert_available: bool,
    pub oldest_created_at: Option<String>,
    pub newest_created_at: Option<String>,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.apply_pragma()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, rusqlite::Error> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.apply_pragma()?;
        Ok(db)
    }

    fn apply_pragma(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn migrate(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute_batch(crate::schema::MIGRATIONS)?;
        self.ensure_provider_runtime_columns()?;
        self.ensure_partner_profile_columns()?;
        self.ensure_partner_scorecard_columns()?;
        self.ensure_arena_case_columns()?;
        self.ensure_arena_tool_event_columns()?;
        self.ensure_tool_invocation_columns()?;
        self.ensure_dynamic_tool_invocation_columns()?;
        self.ensure_context_item_columns()?;
        self.ensure_mixed_mode_plan_indexes()?;
        self.ensure_provider_probe_columns()
    }

    fn ensure_context_item_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("context_items")?;
        for (column, sql_type) in [
            ("origin_item_id", "TEXT"),
            ("workflow_id", "TEXT"),
            ("source_namespace", "TEXT"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE context_items ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_context_items_origin ON context_items(origin_item_id)",
            [],
        )?;
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_context_items_workflow ON context_items(workflow_id)",
            [],
        )?;
        Ok(())
    }

    fn ensure_provider_runtime_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("providers_runtime")?;
        for (column, sql_type) in [
            ("remaining_requests", "INTEGER"),
            ("remaining_tokens", "INTEGER"),
            ("reset_requests_at", "TEXT"),
            ("reset_tokens_at", "TEXT"),
            ("observed_request_limit", "INTEGER"),
            ("observed_token_limit", "INTEGER"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE providers_runtime ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        Ok(())
    }

    fn ensure_partner_profile_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("partner_profiles")?;
        if !existing.iter().any(|name| name == "model_id") {
            self.conn
                .execute("ALTER TABLE partner_profiles ADD COLUMN model_id TEXT", [])?;
        }
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_partner_profiles_provider_model
             ON partner_profiles(provider_id, model_id)",
            [],
        )?;
        Ok(())
    }

    fn ensure_partner_scorecard_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("partner_scorecards")?;
        if !existing.iter().any(|name| name == "dimensions_json") {
            self.conn.execute(
                "ALTER TABLE partner_scorecards ADD COLUMN dimensions_json TEXT NOT NULL DEFAULT '{}'",
                [],
            )?;
        }
        Ok(())
    }

    fn ensure_arena_case_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("arena_cases")?;
        for (column, sql_type) in [
            ("input_hash", "TEXT"),
            ("input_preview", "TEXT"),
            ("expected_output_hash", "TEXT"),
            ("expected_output_preview", "TEXT"),
            ("redaction_status", "TEXT NOT NULL DEFAULT 'unknown'"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE arena_cases ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        Ok(())
    }

    fn ensure_arena_tool_event_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("arena_tool_events")?;
        for (column, sql_type) in [
            ("tool_name", "TEXT"),
            ("args_hash", "TEXT"),
            ("result_hash", "TEXT"),
            ("allowed", "INTEGER NOT NULL DEFAULT 1"),
            ("latency_ms", "INTEGER NOT NULL DEFAULT 0"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE arena_tool_events ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        Ok(())
    }

    fn ensure_tool_invocation_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("tool_invocations")?;
        for (column, sql_type) in [
            ("project_id", "TEXT NOT NULL DEFAULT ''"),
            ("caller", "TEXT NOT NULL DEFAULT 'unknown'"),
            ("input_hash", "TEXT"),
            ("output_preview", "TEXT"),
            ("policy_decision", "TEXT NOT NULL DEFAULT 'unknown'"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE tool_invocations ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_tool_invocations_project ON tool_invocations(project_id)",
            [],
        )?;
        Ok(())
    }

    fn ensure_dynamic_tool_invocation_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("dynamic_tool_invocations")?;
        if existing.is_empty() {
            return Ok(());
        }
        for (column, sql_type) in [
            ("compact_result_json", "TEXT"),
            ("source_byte_count", "INTEGER"),
            ("response_byte_count", "INTEGER"),
            ("resource_mode", "TEXT"),
            ("resource_stability_note", "TEXT"),
            ("live_resource_uri", "TEXT"),
            ("snapshot_resource_uri", "TEXT"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!("ALTER TABLE dynamic_tool_invocations ADD COLUMN {column} {sql_type}"),
                    [],
                )?;
            }
        }
        Ok(())
    }

    fn ensure_mixed_mode_plan_indexes(&self) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_mixed_mode_plans_project ON mixed_mode_plans(project_id)",
            [],
        )?;
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_mixed_mode_plans_status ON mixed_mode_plans(status)",
            [],
        )?;
        Ok(())
    }

    fn ensure_provider_probe_columns(&self) -> Result<(), rusqlite::Error> {
        let existing = self.table_columns("provider_probe_observations")?;
        if existing.is_empty() {
            return Ok(());
        }
        for (column, sql_type) in [
            ("error_kind", "TEXT"),
            ("output_preview", "TEXT"),
            ("usage_prompt_tokens", "INTEGER"),
            ("usage_completion_tokens", "INTEGER"),
            ("usage_total_tokens", "INTEGER"),
            ("rate_limit_json", "TEXT"),
        ] {
            if !existing.iter().any(|name| name == column) {
                self.conn.execute(
                    &format!(
                        "ALTER TABLE provider_probe_observations ADD COLUMN {column} {sql_type}"
                    ),
                    [],
                )?;
            }
        }
        Ok(())
    }

    fn table_columns(&self, table_name: &str) -> Result<Vec<String>, rusqlite::Error> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({table_name})"))?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;

        let mut columns = Vec::new();
        for row in rows {
            columns.push(row?);
        }
        Ok(columns)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_provider_probe(
        &self,
        id: &str,
        provider_id: &str,
        model_id: &str,
        status: &str,
        error_kind: Option<&str>,
        latency_ms: u64,
        prompt_hash: &str,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        usage_prompt_tokens: Option<i64>,
        usage_completion_tokens: Option<i64>,
        usage_total_tokens: Option<i64>,
        rate_limit_json: Option<&str>,
        source: &str,
        created_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO provider_probe_observations
             (id, provider_id, model_id, status, error_kind, latency_ms, prompt_hash,
              output_hash, output_preview, usage_prompt_tokens, usage_completion_tokens,
              usage_total_tokens, rate_limit_json, source, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                id,
                provider_id,
                model_id,
                status,
                error_kind,
                latency_ms,
                prompt_hash,
                output_hash,
                output_preview,
                usage_prompt_tokens,
                usage_completion_tokens,
                usage_total_tokens,
                rate_limit_json,
                source,
                created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_provider_probes(
        &self,
        limit: usize,
    ) -> Result<Vec<ProviderProbeRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT id, provider_id, model_id, status, error_kind, latency_ms, prompt_hash,
                    output_hash, output_preview, usage_prompt_tokens, usage_completion_tokens,
                    usage_total_tokens, rate_limit_json, source, created_at
             FROM provider_probe_observations
             ORDER BY created_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(ProviderProbeRow {
                id: row.get(0)?,
                provider_id: row.get(1)?,
                model_id: row.get(2)?,
                status: row.get(3)?,
                error_kind: row.get(4)?,
                latency_ms: row.get(5)?,
                prompt_hash: row.get(6)?,
                output_hash: row.get(7)?,
                output_preview: row.get(8)?,
                usage_prompt_tokens: row.get(9)?,
                usage_completion_tokens: row.get(10)?,
                usage_total_tokens: row.get(11)?,
                rate_limit_json: row.get(12)?,
                source: row.get(13)?,
                created_at: row.get(14)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn list_provider_probes_by_provider(
        &self,
        provider_id: &str,
        limit: usize,
    ) -> Result<Vec<ProviderProbeRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT id, provider_id, model_id, status, error_kind, latency_ms, prompt_hash,
                    output_hash, output_preview, usage_prompt_tokens, usage_completion_tokens,
                    usage_total_tokens, rate_limit_json, source, created_at
             FROM provider_probe_observations
             WHERE provider_id = ?1
             ORDER BY created_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![provider_id, limit as i64], |row| {
            Ok(ProviderProbeRow {
                id: row.get(0)?,
                provider_id: row.get(1)?,
                model_id: row.get(2)?,
                status: row.get(3)?,
                error_kind: row.get(4)?,
                latency_ms: row.get(5)?,
                prompt_hash: row.get(6)?,
                output_hash: row.get(7)?,
                output_preview: row.get(8)?,
                usage_prompt_tokens: row.get(9)?,
                usage_completion_tokens: row.get(10)?,
                usage_total_tokens: row.get(11)?,
                rate_limit_json: row.get(12)?,
                source: row.get(13)?,
                created_at: row.get(14)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn latest_provider_probe(
        &self,
        provider_id: &str,
    ) -> Result<Option<ProviderProbeRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, provider_id, model_id, status, error_kind, latency_ms, prompt_hash,
                    output_hash, output_preview, usage_prompt_tokens, usage_completion_tokens,
                    usage_total_tokens, rate_limit_json, source, created_at
             FROM provider_probe_observations
             WHERE provider_id = ?1
             ORDER BY created_at DESC
             LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![provider_id], |row| {
            Ok(ProviderProbeRow {
                id: row.get(0)?,
                provider_id: row.get(1)?,
                model_id: row.get(2)?,
                status: row.get(3)?,
                error_kind: row.get(4)?,
                latency_ms: row.get(5)?,
                prompt_hash: row.get(6)?,
                output_hash: row.get(7)?,
                output_preview: row.get(8)?,
                usage_prompt_tokens: row.get(9)?,
                usage_completion_tokens: row.get(10)?,
                usage_total_tokens: row.get(11)?,
                rate_limit_json: row.get(12)?,
                source: row.get(13)?,
                created_at: row.get(14)?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProviderProbeRow {
    pub id: String,
    pub provider_id: String,
    pub model_id: String,
    pub status: String,
    pub error_kind: Option<String>,
    pub latency_ms: i64,
    pub prompt_hash: String,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub usage_prompt_tokens: Option<i64>,
    pub usage_completion_tokens: Option<i64>,
    pub usage_total_tokens: Option<i64>,
    pub rate_limit_json: Option<String>,
    pub source: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct RealExecRequestRow {
    pub request_id: String,
    pub project_id: String,
    pub task_summary: String,
    pub task_hash: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub route_policy: String,
    pub max_output_tokens: i64,
    pub allow_fallback: bool,
    pub execution_mode: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct RealExecAttemptRow {
    pub attempt_id: String,
    pub request_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub status: String,
    pub latency_ms: i64,
    pub error_kind: Option<String>,
    pub prompt_hash: String,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub usage_prompt_tokens: Option<i64>,
    pub usage_completion_tokens: Option<i64>,
    pub usage_total_tokens: Option<i64>,
    pub rate_limit_json: Option<String>,
    pub created_at: String,
}

impl Database {
    #[allow(clippy::too_many_arguments)]
    pub fn insert_real_exec_request(
        &self,
        request_id: &str,
        project_id: &str,
        task_summary: &str,
        task_hash: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        route_policy: &str,
        max_output_tokens: i64,
        allow_fallback: bool,
        execution_mode: &str,
        status: &str,
        created_at: &str,
        updated_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO real_execution_requests
             (request_id, project_id, task_summary, task_hash, provider_id, model_id,
              route_policy, max_output_tokens, allow_fallback, execution_mode, status,
              created_at, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                request_id,
                project_id,
                task_summary,
                task_hash,
                provider_id,
                model_id,
                route_policy,
                max_output_tokens,
                allow_fallback as i64,
                execution_mode,
                status,
                created_at,
                updated_at
            ],
        )?;
        Ok(())
    }

    pub fn update_real_exec_status(
        &self,
        request_id: &str,
        status: &str,
        updated_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE real_execution_requests SET status=?1, updated_at=?2 WHERE request_id=?3",
            params![status, updated_at, request_id],
        )?;
        Ok(())
    }

    pub fn get_real_exec_request(
        &self,
        request_id: &str,
    ) -> Result<Option<RealExecRequestRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT request_id, project_id, task_summary, task_hash, provider_id, model_id,
                    route_policy, max_output_tokens, allow_fallback, execution_mode, status,
                    created_at, updated_at
             FROM real_execution_requests WHERE request_id=?1",
        )?;
        let mut rows = stmt.query_map(params![request_id], |row| {
            Ok(RealExecRequestRow {
                request_id: row.get(0)?,
                project_id: row.get(1)?,
                task_summary: row.get(2)?,
                task_hash: row.get(3)?,
                provider_id: row.get(4)?,
                model_id: row.get(5)?,
                route_policy: row.get(6)?,
                max_output_tokens: row.get(7)?,
                allow_fallback: row.get::<_, i64>(8)? != 0,
                execution_mode: row.get(9)?,
                status: row.get(10)?,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }

    pub fn list_real_exec_requests(
        &self,
        limit: usize,
    ) -> Result<Vec<RealExecRequestRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT request_id, project_id, task_summary, task_hash, provider_id, model_id,
                    route_policy, max_output_tokens, allow_fallback, execution_mode, status,
                    created_at, updated_at
             FROM real_execution_requests ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(RealExecRequestRow {
                request_id: row.get(0)?,
                project_id: row.get(1)?,
                task_summary: row.get(2)?,
                task_hash: row.get(3)?,
                provider_id: row.get(4)?,
                model_id: row.get(5)?,
                route_policy: row.get(6)?,
                max_output_tokens: row.get(7)?,
                allow_fallback: row.get::<_, i64>(8)? != 0,
                execution_mode: row.get(9)?,
                status: row.get(10)?,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_real_exec_attempt(
        &self,
        attempt_id: &str,
        request_id: &str,
        provider_id: &str,
        model_id: &str,
        status: &str,
        latency_ms: i64,
        error_kind: Option<&str>,
        prompt_hash: &str,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        usage_prompt_tokens: Option<i64>,
        usage_completion_tokens: Option<i64>,
        usage_total_tokens: Option<i64>,
        rate_limit_json: Option<&str>,
        created_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO real_execution_attempts
             (attempt_id, request_id, provider_id, model_id, status, latency_ms, error_kind,
              prompt_hash, output_hash, output_preview, usage_prompt_tokens,
              usage_completion_tokens, usage_total_tokens, rate_limit_json, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                attempt_id,
                request_id,
                provider_id,
                model_id,
                status,
                latency_ms,
                error_kind,
                prompt_hash,
                output_hash,
                output_preview,
                usage_prompt_tokens,
                usage_completion_tokens,
                usage_total_tokens,
                rate_limit_json,
                created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_real_exec_attempts(
        &self,
        request_id: &str,
    ) -> Result<Vec<RealExecAttemptRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT attempt_id, request_id, provider_id, model_id, status, latency_ms,
                    error_kind, prompt_hash, output_hash, output_preview,
                    usage_prompt_tokens, usage_completion_tokens, usage_total_tokens,
                    rate_limit_json, created_at
             FROM real_execution_attempts WHERE request_id=?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![request_id], |row| {
            Ok(RealExecAttemptRow {
                attempt_id: row.get(0)?,
                request_id: row.get(1)?,
                provider_id: row.get(2)?,
                model_id: row.get(3)?,
                status: row.get(4)?,
                latency_ms: row.get(5)?,
                error_kind: row.get(6)?,
                prompt_hash: row.get(7)?,
                output_hash: row.get(8)?,
                output_preview: row.get(9)?,
                usage_prompt_tokens: row.get(10)?,
                usage_completion_tokens: row.get(11)?,
                usage_total_tokens: row.get(12)?,
                rate_limit_json: row.get(13)?,
                created_at: row.get(14)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_budget_event(
        &self,
        event_id: &str,
        request_id: Option<&str>,
        attempt_id: Option<&str>,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        event_type: &str,
        prompt_tokens: Option<i64>,
        completion_tokens: Option<i64>,
        total_tokens: Option<i64>,
        estimated_cost_units: Option<i64>,
        created_at: &str,
        metadata_json: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO real_execution_budget_events
             (event_id, request_id, attempt_id, provider_id, model_id, event_type,
              prompt_tokens, completion_tokens, total_tokens, estimated_cost_units,
              created_at, metadata_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                event_id,
                request_id,
                attempt_id,
                provider_id,
                model_id,
                event_type,
                prompt_tokens,
                completion_tokens,
                total_tokens,
                estimated_cost_units,
                created_at,
                metadata_json
            ],
        )?;
        Ok(())
    }

    pub fn list_budget_events(&self, limit: usize) -> Result<Vec<BudgetEventRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT event_id, request_id, attempt_id, provider_id, model_id, event_type,
                    prompt_tokens, completion_tokens, total_tokens, estimated_cost_units,
                    created_at, metadata_json
             FROM real_execution_budget_events ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(BudgetEventRow {
                event_id: row.get(0)?,
                request_id: row.get(1)?,
                attempt_id: row.get(2)?,
                provider_id: row.get(3)?,
                model_id: row.get(4)?,
                event_type: row.get(5)?,
                prompt_tokens: row.get(6)?,
                completion_tokens: row.get(7)?,
                total_tokens: row.get(8)?,
                estimated_cost_units: row.get(9)?,
                created_at: row.get(10)?,
                metadata_json: row.get(11)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn sum_budget_today(&self) -> Result<BudgetSummaryRow, rusqlite::Error> {
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(SUM(prompt_tokens),0), COALESCE(SUM(completion_tokens),0),
                    COALESCE(SUM(total_tokens),0), COUNT(*)
             FROM real_execution_budget_events
             WHERE event_type = 'usage_recorded'
             AND created_at >= ?1 || created_at LIKE ?2",
        )?;
        let prefix = format!("{}%", today);
        let row = stmt.query_row(params![today, prefix], |row| {
            Ok(BudgetSummaryRow {
                prompt_tokens_today: row.get(0)?,
                completion_tokens_today: row.get(1)?,
                total_tokens_today: row.get(2)?,
                requests_today: row.get(3)?,
            })
        })?;
        Ok(row)
    }

    pub fn get_provider_reliability(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> Result<Option<ProviderReliabilityRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT provider_id, model_id, consecutive_failures, consecutive_successes,
                    last_success_at, last_failure_at, cooldown_until, circuit_state,
                    last_error_kind, updated_at
             FROM provider_reliability_state WHERE provider_id=?1 AND model_id=?2",
        )?;
        let mut rows = stmt.query_map(params![provider_id, model_id], |row| {
            Ok(ProviderReliabilityRow {
                provider_id: row.get(0)?,
                model_id: row.get(1)?,
                consecutive_failures: row.get(2)?,
                consecutive_successes: row.get(3)?,
                last_success_at: row.get(4)?,
                last_failure_at: row.get(5)?,
                cooldown_until: row.get(6)?,
                circuit_state: row.get(7)?,
                last_error_kind: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_provider_reliability(
        &self,
        provider_id: &str,
        model_id: &str,
        consecutive_failures: i64,
        consecutive_successes: i64,
        last_success_at: Option<&str>,
        last_failure_at: Option<&str>,
        cooldown_until: Option<&str>,
        circuit_state: &str,
        last_error_kind: Option<&str>,
        updated_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO provider_reliability_state
             (provider_id, model_id, consecutive_failures, consecutive_successes,
              last_success_at, last_failure_at, cooldown_until, circuit_state,
              last_error_kind, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(provider_id, model_id) DO UPDATE SET
              consecutive_failures=excluded.consecutive_failures,
              consecutive_successes=excluded.consecutive_successes,
              last_success_at=excluded.last_success_at,
              last_failure_at=excluded.last_failure_at,
              cooldown_until=excluded.cooldown_until,
              circuit_state=excluded.circuit_state,
              last_error_kind=excluded.last_error_kind,
              updated_at=excluded.updated_at",
            params![
                provider_id,
                model_id,
                consecutive_failures,
                consecutive_successes,
                last_success_at,
                last_failure_at,
                cooldown_until,
                circuit_state,
                last_error_kind,
                updated_at
            ],
        )?;
        Ok(())
    }

    pub fn list_provider_reliability(
        &self,
    ) -> Result<Vec<ProviderReliabilityRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT provider_id, model_id, consecutive_failures, consecutive_successes,
                    last_success_at, last_failure_at, cooldown_until, circuit_state,
                    last_error_kind, updated_at
             FROM provider_reliability_state ORDER BY provider_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ProviderReliabilityRow {
                provider_id: row.get(0)?,
                model_id: row.get(1)?,
                consecutive_failures: row.get(2)?,
                consecutive_successes: row.get(3)?,
                last_success_at: row.get(4)?,
                last_failure_at: row.get(5)?,
                cooldown_until: row.get(6)?,
                circuit_state: row.get(7)?,
                last_error_kind: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_dynamic_tool_invocation(
        &self,
        invocation_id: &str,
        tool_id: &str,
        status: &str,
        source: &str,
        input_hash: Option<&str>,
        input_preview: Option<&str>,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        estimated_input_tokens: Option<i64>,
        estimated_output_tokens: Option<i64>,
        duration_ms: Option<i64>,
        truncated: bool,
        error_kind: Option<&str>,
        compact_result_json: Option<&str>,
        source_byte_count: Option<i64>,
        response_byte_count: Option<i64>,
        resource_mode: Option<&str>,
        resource_stability_note: Option<&str>,
        live_resource_uri: Option<&str>,
        snapshot_resource_uri: Option<&str>,
        created_at: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO dynamic_tool_invocations
             (invocation_id, tool_id, status, source, input_hash, input_preview,
              output_hash, output_preview, estimated_input_tokens, estimated_output_tokens,
              duration_ms, truncated, error_kind, compact_result_json, source_byte_count,
              response_byte_count, resource_mode, resource_stability_note, live_resource_uri,
              snapshot_resource_uri, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)",
            params![
                invocation_id,
                tool_id,
                status,
                source,
                input_hash,
                input_preview,
                output_hash,
                output_preview,
                estimated_input_tokens,
                estimated_output_tokens,
                duration_ms,
                truncated as i64,
                error_kind,
                compact_result_json,
                source_byte_count,
                response_byte_count,
                resource_mode,
                resource_stability_note,
                live_resource_uri,
                snapshot_resource_uri,
                created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_dynamic_tool_invocations(
        &self,
        limit: usize,
    ) -> Result<Vec<DynamicToolInvocationRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, tool_id, status, source, input_hash, input_preview,
                    output_hash, output_preview, estimated_input_tokens, estimated_output_tokens,
                    duration_ms, truncated, error_kind, compact_result_json, source_byte_count,
                    response_byte_count, resource_mode, resource_stability_note, live_resource_uri,
                    snapshot_resource_uri, created_at
             FROM dynamic_tool_invocations ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(DynamicToolInvocationRow {
                invocation_id: row.get(0)?,
                tool_id: row.get(1)?,
                status: row.get(2)?,
                source: row.get(3)?,
                input_hash: row.get(4)?,
                input_preview: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                estimated_input_tokens: row.get(8)?,
                estimated_output_tokens: row.get(9)?,
                duration_ms: row.get(10)?,
                truncated: row.get::<_, i64>(11)? != 0,
                error_kind: row.get(12)?,
                compact_result_json: row.get(13)?,
                source_byte_count: row.get(14)?,
                response_byte_count: row.get(15)?,
                resource_mode: row.get(16)?,
                resource_stability_note: row.get(17)?,
                live_resource_uri: row.get(18)?,
                snapshot_resource_uri: row.get(19)?,
                created_at: row.get(20)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn get_dynamic_tool_invocation(
        &self,
        invocation_id: &str,
    ) -> Result<Option<DynamicToolInvocationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, tool_id, status, source, input_hash, input_preview,
                    output_hash, output_preview, estimated_input_tokens, estimated_output_tokens,
                    duration_ms, truncated, error_kind, compact_result_json, source_byte_count,
                    response_byte_count, resource_mode, resource_stability_note, live_resource_uri,
                    snapshot_resource_uri, created_at
             FROM dynamic_tool_invocations
             WHERE invocation_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![invocation_id], |row| {
            Ok(DynamicToolInvocationRow {
                invocation_id: row.get(0)?,
                tool_id: row.get(1)?,
                status: row.get(2)?,
                source: row.get(3)?,
                input_hash: row.get(4)?,
                input_preview: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                estimated_input_tokens: row.get(8)?,
                estimated_output_tokens: row.get(9)?,
                duration_ms: row.get(10)?,
                truncated: row.get::<_, i64>(11)? != 0,
                error_kind: row.get(12)?,
                compact_result_json: row.get(13)?,
                source_byte_count: row.get(14)?,
                response_byte_count: row.get(15)?,
                resource_mode: row.get(16)?,
                resource_stability_note: row.get(17)?,
                live_resource_uri: row.get(18)?,
                snapshot_resource_uri: row.get(19)?,
                created_at: row.get(20)?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }

    pub fn count_dynamic_tool_snapshots(&self) -> Result<i64, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*) FROM dynamic_tool_invocations WHERE compact_result_json IS NOT NULL",
        )?;
        let count: i64 = stmt.query_row([], |row| row.get(0))?;
        Ok(count)
    }

    pub fn dynamic_tool_snapshot_storage_summary(
        &self,
    ) -> Result<SnapshotStorageSummary, rusqlite::Error> {
        let total_snapshots = self.count_dynamic_tool_snapshots()?;
        let retained_limit = snapshot_retention_limit();

        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(SUM(source_byte_count), 0) as source_bytes,
                    COALESCE(SUM(response_byte_count), 0) as response_bytes,
                    COALESCE(SUM(CAST(LENGTH(compact_result_json) AS INTEGER)), 0) as json_bytes,
                    MIN(created_at) as oldest,
                    MAX(created_at) as newest
             FROM dynamic_tool_invocations
             WHERE compact_result_json IS NOT NULL",
        )?;

        let (
            total_source_bytes,
            total_response_bytes,
            total_compact_json_bytes,
            oldest_created_at,
            newest_created_at,
        ) = stmt.query_row([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?;

        Ok(SnapshotStorageSummary {
            total_snapshots,
            retained_limit,
            total_source_bytes,
            total_response_bytes,
            total_compact_json_bytes,
            oldest_created_at,
            newest_created_at,
        })
    }

    pub fn list_dynamic_tool_snapshots(
        &self,
        limit: usize,
    ) -> Result<Vec<DynamicToolInvocationRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, tool_id, status, source, input_hash, input_preview,
                    output_hash, output_preview, estimated_input_tokens, estimated_output_tokens,
                    duration_ms, truncated, error_kind, compact_result_json, source_byte_count,
                    response_byte_count, resource_mode, resource_stability_note, live_resource_uri,
                    snapshot_resource_uri, created_at
             FROM dynamic_tool_invocations
             WHERE compact_result_json IS NOT NULL
             ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(DynamicToolInvocationRow {
                invocation_id: row.get(0)?,
                tool_id: row.get(1)?,
                status: row.get(2)?,
                source: row.get(3)?,
                input_hash: row.get(4)?,
                input_preview: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                estimated_input_tokens: row.get(8)?,
                estimated_output_tokens: row.get(9)?,
                duration_ms: row.get(10)?,
                truncated: row.get::<_, i64>(11)? != 0,
                error_kind: row.get(12)?,
                compact_result_json: row.get(13)?,
                source_byte_count: row.get(14)?,
                response_byte_count: row.get(15)?,
                resource_mode: row.get(16)?,
                resource_stability_note: row.get(17)?,
                live_resource_uri: row.get(18)?,
                snapshot_resource_uri: row.get(19)?,
                created_at: row.get(20)?,
            })
        })?;
        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn get_dynamic_tool_snapshot(
        &self,
        invocation_id: &str,
    ) -> Result<Option<DynamicToolInvocationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, tool_id, status, source, input_hash, input_preview,
                    output_hash, output_preview, estimated_input_tokens, estimated_output_tokens,
                    duration_ms, truncated, error_kind, compact_result_json, source_byte_count,
                    response_byte_count, resource_mode, resource_stability_note, live_resource_uri,
                    snapshot_resource_uri, created_at
             FROM dynamic_tool_invocations
             WHERE invocation_id = ?1
               AND compact_result_json IS NOT NULL",
        )?;
        let mut rows = stmt.query_map(params![invocation_id], |row| {
            Ok(DynamicToolInvocationRow {
                invocation_id: row.get(0)?,
                tool_id: row.get(1)?,
                status: row.get(2)?,
                source: row.get(3)?,
                input_hash: row.get(4)?,
                input_preview: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                estimated_input_tokens: row.get(8)?,
                estimated_output_tokens: row.get(9)?,
                duration_ms: row.get(10)?,
                truncated: row.get::<_, i64>(11)? != 0,
                error_kind: row.get(12)?,
                compact_result_json: row.get(13)?,
                source_byte_count: row.get(14)?,
                response_byte_count: row.get(15)?,
                resource_mode: row.get(16)?,
                resource_stability_note: row.get(17)?,
                live_resource_uri: row.get(18)?,
                snapshot_resource_uri: row.get(19)?,
                created_at: row.get(20)?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }

    pub fn prune_dynamic_tool_snapshots(&self, retention: i64) -> Result<i64, rusqlite::Error> {
        if retention <= 0 {
            return Ok(0);
        }

        let mut stmt = self.conn.prepare(
            "DELETE FROM dynamic_tool_invocations
             WHERE compact_result_json IS NOT NULL
             AND rowid NOT IN (
                 SELECT rowid FROM dynamic_tool_invocations
                 WHERE compact_result_json IS NOT NULL
                 ORDER BY created_at DESC
                 LIMIT ?1
             )",
        )?;

        stmt.execute(params![retention])?;
        Ok(self.conn.changes() as i64)
    }

    pub fn insert_write_audit_event(
        &self,
        record: &WriteAuditEventRecord,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO write_audit_events
             (event_id, plan_id, execution_id, approval_token_id, event_kind, event_scope,
              redacted_summary, detail_hash, repo_context_hash, production_allowed,
              fixture_only, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                record.event_id,
                record.plan_id,
                record.execution_id,
                record.approval_token_id,
                record.event_kind,
                record.event_scope,
                record.redacted_summary,
                record.detail_hash,
                record.repo_context_hash,
                record.production_allowed as i64,
                record.fixture_only as i64,
                record.created_at,
            ],
        )?;
        self.prune_write_audit_events(write_audit_retention_limit())?;
        Ok(())
    }

    pub fn list_write_audit_events(
        &self,
        limit: usize,
    ) -> Result<Vec<WriteAuditEventRecord>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT event_id, plan_id, execution_id, approval_token_id, event_kind, event_scope,
                    redacted_summary, detail_hash, repo_context_hash, production_allowed,
                    fixture_only, created_at
             FROM write_audit_events
             ORDER BY created_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(WriteAuditEventRecord {
                event_id: row.get(0)?,
                plan_id: row.get(1)?,
                execution_id: row.get(2)?,
                approval_token_id: row.get(3)?,
                event_kind: row.get(4)?,
                event_scope: row.get(5)?,
                redacted_summary: row.get(6)?,
                detail_hash: row.get(7)?,
                repo_context_hash: row.get(8)?,
                production_allowed: row.get::<_, i64>(9)? != 0,
                fixture_only: row.get::<_, i64>(10)? != 0,
                created_at: row.get(11)?,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }
        Ok(results)
    }

    pub fn get_write_audit_event(
        &self,
        event_id: &str,
    ) -> Result<Option<WriteAuditEventRecord>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT event_id, plan_id, execution_id, approval_token_id, event_kind, event_scope,
                    redacted_summary, detail_hash, repo_context_hash, production_allowed,
                    fixture_only, created_at
             FROM write_audit_events
             WHERE event_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![event_id], |row| {
            Ok(WriteAuditEventRecord {
                event_id: row.get(0)?,
                plan_id: row.get(1)?,
                execution_id: row.get(2)?,
                approval_token_id: row.get(3)?,
                event_kind: row.get(4)?,
                event_scope: row.get(5)?,
                redacted_summary: row.get(6)?,
                detail_hash: row.get(7)?,
                repo_context_hash: row.get(8)?,
                production_allowed: row.get::<_, i64>(9)? != 0,
                fixture_only: row.get::<_, i64>(10)? != 0,
                created_at: row.get(11)?,
            })
        })?;

        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(error)) => Err(error),
            None => Ok(None),
        }
    }

    pub fn write_audit_summary(&self) -> Result<WriteAuditStorageSummary, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*) as total_events,
                    COALESCE(SUM(CASE WHEN event_scope = 'preview' THEN 1 ELSE 0 END), 0) as preview_event_count,
                    COALESCE(SUM(CASE WHEN event_scope = 'fixture' THEN 1 ELSE 0 END), 0) as fixture_event_count,
                    MIN(created_at) as oldest_created_at,
                    MAX(created_at) as newest_created_at
             FROM write_audit_events",
        )?;

        let (
            total_events,
            preview_event_count,
            fixture_event_count,
            oldest_created_at,
            newest_created_at,
        ) = stmt.query_row([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?;

        Ok(WriteAuditStorageSummary {
            total_events,
            retained_limit: write_audit_retention_limit(),
            preview_event_count,
            fixture_event_count,
            production_event_insert_available: false,
            oldest_created_at,
            newest_created_at,
        })
    }

    pub fn prune_write_audit_events(&self, retention: i64) -> Result<i64, rusqlite::Error> {
        if retention <= 0 {
            return Ok(0);
        }

        let mut stmt = self.conn.prepare(
            "DELETE FROM write_audit_events
             WHERE rowid NOT IN (
                 SELECT rowid FROM write_audit_events
                 ORDER BY created_at DESC
                 LIMIT ?1
             )",
        )?;
        stmt.execute(params![retention])?;
        Ok(self.conn.changes() as i64)
    }
}

#[derive(Debug, Clone)]
pub struct DynamicToolInvocationRow {
    pub invocation_id: String,
    pub tool_id: String,
    pub status: String,
    pub source: String,
    pub input_hash: Option<String>,
    pub input_preview: Option<String>,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub estimated_input_tokens: Option<i64>,
    pub estimated_output_tokens: Option<i64>,
    pub duration_ms: Option<i64>,
    pub truncated: bool,
    pub error_kind: Option<String>,
    pub compact_result_json: Option<String>,
    pub source_byte_count: Option<i64>,
    pub response_byte_count: Option<i64>,
    pub resource_mode: Option<String>,
    pub resource_stability_note: Option<String>,
    pub live_resource_uri: Option<String>,
    pub snapshot_resource_uri: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WriteAuditEventRecord {
    pub event_id: String,
    pub plan_id: String,
    pub execution_id: Option<String>,
    pub approval_token_id: Option<String>,
    pub event_kind: String,
    pub event_scope: String,
    pub redacted_summary: String,
    pub detail_hash: String,
    pub repo_context_hash: Option<String>,
    pub production_allowed: bool,
    pub fixture_only: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct ProviderReliabilityRow {
    pub provider_id: String,
    pub model_id: String,
    pub consecutive_failures: i64,
    pub consecutive_successes: i64,
    pub last_success_at: Option<String>,
    pub last_failure_at: Option<String>,
    pub cooldown_until: Option<String>,
    pub circuit_state: String,
    pub last_error_kind: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct BudgetEventRow {
    pub event_id: String,
    pub request_id: Option<String>,
    pub attempt_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub event_type: String,
    pub prompt_tokens: Option<i64>,
    pub completion_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub estimated_cost_units: Option<i64>,
    pub created_at: String,
    pub metadata_json: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BudgetSummaryRow {
    pub prompt_tokens_today: i64,
    pub completion_tokens_today: i64,
    pub total_tokens_today: i64,
    pub requests_today: i64,
}

pub struct JobStore<'a> {
    conn: &'a Connection,
}

impl<'a> JobStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_job(
        &self,
        job_id: &str,
        project_id: &str,
        tool_id: &str,
        input_hash: &str,
        state: &str,
        priority: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        route_policy: Option<&str>,
        metadata: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO jobs (job_id, project_id, tool_id, input_hash, state, priority,
             provider_id, model_id, route_policy, metadata, created_at, updated_at, attempts_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                     datetime('now'), datetime('now'), 0)",
            params![
                job_id,
                project_id,
                tool_id,
                input_hash,
                state,
                priority,
                provider_id,
                model_id,
                route_policy,
                metadata,
            ],
        )?;
        Ok(())
    }

    pub fn update_job_state(&self, job_id: &str, state: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET state = ?1, updated_at = datetime('now') WHERE job_id = ?2",
            params![state, job_id],
        )?;
        Ok(())
    }

    pub fn update_job_compact_summary(
        &self,
        job_id: &str,
        summary: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET compact_summary = ?1, updated_at = datetime('now') WHERE job_id = ?2",
            params![summary, job_id],
        )?;
        Ok(())
    }

    pub fn update_job_metadata(&self, job_id: &str, metadata: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET metadata = ?1, updated_at = datetime('now') WHERE job_id = ?2",
            params![metadata, job_id],
        )?;
        Ok(())
    }

    pub fn set_job_result_id(&self, job_id: &str, result_id: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET result_id = ?1, updated_at = datetime('now') WHERE job_id = ?2",
            params![result_id, job_id],
        )?;
        Ok(())
    }

    pub fn set_job_provider_model(
        &self,
        job_id: &str,
        provider_id: &str,
        model_id: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET provider_id = ?1, model_id = ?2, updated_at = datetime('now') WHERE job_id = ?3",
            params![provider_id, model_id, job_id],
        )?;
        Ok(())
    }

    pub fn get_job(&self, job_id: &str) -> Result<Option<JobRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT job_id, project_id, tool_id, input_hash, state, priority,
             created_at, updated_at, lease_until, compact_summary, result_id,
             route_policy, attempts_count, provider_id, model_id, metadata
             FROM jobs WHERE job_id = ?1",
        )?;

        let mut rows = stmt.query_map(params![job_id], |row| {
            Ok(JobRow {
                job_id: row.get(0)?,
                project_id: row.get(1)?,
                tool_id: row.get(2)?,
                input_hash: row.get(3)?,
                state: row.get(4)?,
                priority: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
                lease_until: row.get(8)?,
                compact_summary: row.get(9)?,
                result_id: row.get(10)?,
                route_policy: row.get(11)?,
                attempts_count: row.get(12)?,
                provider_id: row.get(13)?,
                model_id: row.get(14)?,
                metadata: row.get(15)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_jobs(
        &self,
        state_filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<JobRow>, rusqlite::Error> {
        let limit = limit.min(100);

        if let Some(state) = state_filter {
            let mut stmt = self.conn.prepare(
                "SELECT job_id, project_id, tool_id, input_hash, state, priority,
                 created_at, updated_at, lease_until, compact_summary, result_id,
                 route_policy, attempts_count, provider_id, model_id, metadata
                 FROM jobs WHERE state = ?1 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![state, limit as i64], |row| {
                Ok(JobRow {
                    job_id: row.get(0)?,
                    project_id: row.get(1)?,
                    tool_id: row.get(2)?,
                    input_hash: row.get(3)?,
                    state: row.get(4)?,
                    priority: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                    lease_until: row.get(8)?,
                    compact_summary: row.get(9)?,
                    result_id: row.get(10)?,
                    route_policy: row.get(11)?,
                    attempts_count: row.get(12)?,
                    provider_id: row.get(13)?,
                    model_id: row.get(14)?,
                    metadata: row.get(15)?,
                })
            })?;
            let mut jobs = Vec::new();
            for row in rows {
                jobs.push(row?);
            }
            Ok(jobs)
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT job_id, project_id, tool_id, input_hash, state, priority,
                 created_at, updated_at, lease_until, compact_summary, result_id,
                 route_policy, attempts_count, provider_id, model_id, metadata
                 FROM jobs ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok(JobRow {
                    job_id: row.get(0)?,
                    project_id: row.get(1)?,
                    tool_id: row.get(2)?,
                    input_hash: row.get(3)?,
                    state: row.get(4)?,
                    priority: row.get(5)?,
                    created_at: row.get(6)?,
                    updated_at: row.get(7)?,
                    lease_until: row.get(8)?,
                    compact_summary: row.get(9)?,
                    result_id: row.get(10)?,
                    route_policy: row.get(11)?,
                    attempts_count: row.get(12)?,
                    provider_id: row.get(13)?,
                    model_id: row.get(14)?,
                    metadata: row.get(15)?,
                })
            })?;
            let mut jobs = Vec::new();
            for row in rows {
                jobs.push(row?);
            }
            Ok(jobs)
        }
    }

    pub fn list_jobs_by_project(
        &self,
        project_id: &str,
        state_filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<JobRow>, rusqlite::Error> {
        let limit = limit.min(100);

        let (sql, params): (&str, Vec<Box<dyn rusqlite::types::ToSql>>) =
            if let Some(state) = state_filter {
                (
                    "SELECT job_id, project_id, tool_id, input_hash, state, priority,
                 created_at, updated_at, lease_until, compact_summary, result_id,
                 route_policy, attempts_count, provider_id, model_id, metadata
                 FROM jobs WHERE project_id = ?1 AND state = ?2 ORDER BY created_at DESC LIMIT ?3",
                    vec![
                        Box::new(project_id.to_string()),
                        Box::new(state.to_string()),
                        Box::new(limit as i64),
                    ],
                )
            } else {
                (
                    "SELECT job_id, project_id, tool_id, input_hash, state, priority,
                 created_at, updated_at, lease_until, compact_summary, result_id,
                 route_policy, attempts_count, provider_id, model_id, metadata
                 FROM jobs WHERE project_id = ?1 ORDER BY created_at DESC LIMIT ?2",
                    vec![Box::new(project_id.to_string()), Box::new(limit as i64)],
                )
            };

        let mut stmt = self.conn.prepare(sql)?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), |row| {
            Ok(JobRow {
                job_id: row.get(0)?,
                project_id: row.get(1)?,
                tool_id: row.get(2)?,
                input_hash: row.get(3)?,
                state: row.get(4)?,
                priority: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
                lease_until: row.get(8)?,
                compact_summary: row.get(9)?,
                result_id: row.get(10)?,
                route_policy: row.get(11)?,
                attempts_count: row.get(12)?,
                provider_id: row.get(13)?,
                model_id: row.get(14)?,
                metadata: row.get(15)?,
            })
        })?;

        let mut jobs = Vec::new();
        for row in rows {
            jobs.push(row?);
        }
        Ok(jobs)
    }

    pub fn project_brief(
        &self,
        project_id: &str,
        limit: usize,
        max_chars: usize,
    ) -> Result<String, rusqlite::Error> {
        let jobs = self.list_jobs_by_project(project_id, None, limit.min(10))?;
        if jobs.is_empty() {
            return Ok(String::new());
        }

        let mut done_count = 0usize;
        let mut failed_count = 0usize;
        let mut queued_count = 0usize;
        let mut waiting_rate_limit_count = 0usize;
        for job in &jobs {
            match job.state.as_str() {
                "done" => done_count += 1,
                "failed" => failed_count += 1,
                "waiting_rate_limit" => {
                    waiting_rate_limit_count += 1;
                    queued_count += 1;
                }
                _ => queued_count += 1,
            }
        }

        let header = format!(
            "counts: total={} done={} failed={} queued={} waiting_rate_limit={}",
            jobs.len(),
            done_count,
            failed_count,
            queued_count,
            waiting_rate_limit_count
        );

        let details = jobs
            .iter()
            .map(Self::project_brief_line)
            .collect::<Vec<_>>()
            .join("\n");

        let brief = format!("{}\n{}", header, details);
        Ok(ContextFitter::compact_result(&brief, max_chars))
    }

    fn project_brief_line(job: &JobRow) -> String {
        let summary = job
            .compact_summary
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| Self::metadata_input_preview(job.metadata.as_deref()));
        let compact_summary = ContextFitter::compact_result(&summary, 120);
        format!("{} [{}]: {}", job.tool_id, job.state, compact_summary)
    }

    fn metadata_input_preview(metadata: Option<&str>) -> String {
        metadata
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|json| {
                json.get("input")
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "no recent summary".to_string())
    }

    pub fn insert_job_event(
        &self,
        event_id: &str,
        job_id: &str,
        event_type: &str,
        message: &str,
        metadata: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO job_events (event_id, job_id, timestamp, event_type, compact_message, metadata_json)
             VALUES (?1, ?2, datetime('now'), ?3, ?4, ?5)",
            params![event_id, job_id, event_type, message, metadata],
        )?;
        Ok(())
    }

    pub fn list_job_events(
        &self,
        job_id: &str,
        limit: usize,
    ) -> Result<Vec<JobEventRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT event_id, job_id, timestamp, event_type, compact_message, metadata_json
             FROM job_events WHERE job_id = ?1 ORDER BY timestamp ASC LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![job_id, limit as i64], |row| {
            Ok(JobEventRow {
                event_id: row.get(0)?,
                job_id: row.get(1)?,
                timestamp: row.get(2)?,
                event_type: row.get(3)?,
                compact_message: row.get(4)?,
                metadata_json: row.get(5)?,
            })
        })?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }
}

#[derive(Debug)]
pub struct JobEventRow {
    pub event_id: String,
    pub job_id: String,
    pub timestamp: String,
    pub event_type: String,
    pub compact_message: String,
    pub metadata_json: Option<String>,
}

pub struct ResultStore<'a> {
    conn: &'a Connection,
}

pub struct ToolInvocationStore<'a> {
    conn: &'a Connection,
}

pub struct CliEngineInvocationStore<'a> {
    conn: &'a Connection,
}

pub struct CliEngineValidationStore<'a> {
    conn: &'a Connection,
}

impl<'a> ToolInvocationStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_invocation(
        &self,
        invocation_id: &str,
        project_id: &str,
        tool_id: &str,
        caller: &str,
        status: &str,
        input_hash: Option<&str>,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        policy_decision: &str,
        latency_ms: i64,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO tool_invocations (
                invocation_id, project_id, tool_id, caller, status,
                input_hash, output_hash, output_preview, policy_decision,
                latency_ms, metadata_json, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'))",
            params![
                invocation_id,
                project_id,
                tool_id,
                caller,
                status,
                input_hash,
                output_hash,
                output_preview,
                policy_decision,
                latency_ms,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_recent(&self, limit: i64) -> Result<Vec<ToolInvocationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, project_id, tool_id, caller, status,
             input_hash, output_hash, output_preview, policy_decision,
             latency_ms, metadata_json, created_at
             FROM tool_invocations ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 500)], |row| {
            Ok(ToolInvocationRow {
                invocation_id: row.get(0)?,
                project_id: row.get(1)?,
                tool_id: row.get(2)?,
                caller: row.get(3)?,
                status: row.get(4)?,
                input_hash: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                policy_decision: row.get(8)?,
                latency_ms: row.get(9)?,
                metadata_json: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn list_by_project(
        &self,
        project_id: &str,
        limit: i64,
    ) -> Result<Vec<ToolInvocationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, project_id, tool_id, caller, status,
             input_hash, output_hash, output_preview, policy_decision,
             latency_ms, metadata_json, created_at
             FROM tool_invocations WHERE project_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![project_id, limit.clamp(1, 500)], |row| {
            Ok(ToolInvocationRow {
                invocation_id: row.get(0)?,
                project_id: row.get(1)?,
                tool_id: row.get(2)?,
                caller: row.get(3)?,
                status: row.get(4)?,
                input_hash: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                policy_decision: row.get(8)?,
                latency_ms: row.get(9)?,
                metadata_json: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn list_by_plan(
        &self,
        plan_id: &str,
        limit: i64,
    ) -> Result<Vec<ToolInvocationRow>, rusqlite::Error> {
        self.list_by_project(plan_id, limit)
    }
}

impl<'a> CliEngineInvocationStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_cli_engine_invocation(
        &self,
        invocation_id: &str,
        engine_id: &str,
        kind: &str,
        status: &str,
        input_hash: Option<&str>,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        stderr_preview: Option<&str>,
        latency_ms: i64,
        exit_code: Option<i32>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        let output_preview = output_preview.map(|value| cap_text(value, 256));
        let stderr_preview = stderr_preview.map(|value| cap_text(value, 256));
        self.conn.execute(
            "INSERT INTO cli_engine_invocations (
                invocation_id, engine_id, kind, status, input_hash, output_hash,
                output_preview, stderr_preview, latency_ms, exit_code, metadata_json, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'))",
            params![
                invocation_id,
                engine_id,
                kind,
                status,
                input_hash,
                output_hash,
                output_preview,
                stderr_preview,
                latency_ms,
                exit_code,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_cli_engine_invocations(
        &self,
        engine_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<CliEngineInvocationRow>, rusqlite::Error> {
        let limit = limit.clamp(1, 500);
        if let Some(engine_id) = engine_id {
            let mut stmt = self.conn.prepare(
                "SELECT invocation_id, engine_id, kind, status, input_hash, output_hash,
                 output_preview, stderr_preview, latency_ms, exit_code, metadata_json, created_at
                 FROM cli_engine_invocations WHERE engine_id = ?1 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![engine_id, limit], map_cli_engine_invocation_row)?;
            let mut items = Vec::new();
            for row in rows {
                items.push(row?);
            }
            return Ok(items);
        }

        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, engine_id, kind, status, input_hash, output_hash,
             output_preview, stderr_preview, latency_ms, exit_code, metadata_json, created_at
             FROM cli_engine_invocations ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], map_cli_engine_invocation_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn get_cli_engine_invocation(
        &self,
        invocation_id: &str,
    ) -> Result<Option<CliEngineInvocationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT invocation_id, engine_id, kind, status, input_hash, output_hash,
             output_preview, stderr_preview, latency_ms, exit_code, metadata_json, created_at
             FROM cli_engine_invocations WHERE invocation_id = ?1 LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![invocation_id], map_cli_engine_invocation_row)?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }
}

impl<'a> CliEngineValidationStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_cli_engine_validation(
        &self,
        validation_id: &str,
        engine_id: &str,
        validation_level: &str,
        executable_available: bool,
        version: Option<&str>,
        probe_status: &str,
        prompt_status: &str,
        mutation_guard_status: &str,
        latency_ms: i64,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO cli_engine_validations (
                validation_id, engine_id, validation_level, executable_available,
                version, probe_status, prompt_status, mutation_guard_status,
                latency_ms, metadata_json, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'))",
            params![
                validation_id,
                engine_id,
                validation_level,
                executable_available as i64,
                version,
                probe_status,
                prompt_status,
                mutation_guard_status,
                latency_ms,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn latest_cli_engine_validation(
        &self,
        engine_id: &str,
    ) -> Result<Option<CliEngineValidationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT validation_id, engine_id, validation_level, executable_available,
             version, probe_status, prompt_status, mutation_guard_status,
             latency_ms, metadata_json, created_at
             FROM cli_engine_validations WHERE engine_id = ?1
             ORDER BY created_at DESC, validation_id DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![engine_id], map_cli_engine_validation_row)?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_cli_engine_validations(
        &self,
        limit: i64,
    ) -> Result<Vec<CliEngineValidationRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT validation_id, engine_id, validation_level, executable_available,
             version, probe_status, prompt_status, mutation_guard_status,
             latency_ms, metadata_json, created_at
             FROM cli_engine_validations ORDER BY created_at DESC, validation_id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 500)], map_cli_engine_validation_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }
}

fn map_cli_engine_invocation_row(
    row: &rusqlite::Row<'_>,
) -> Result<CliEngineInvocationRow, rusqlite::Error> {
    Ok(CliEngineInvocationRow {
        invocation_id: row.get(0)?,
        engine_id: row.get(1)?,
        kind: row.get(2)?,
        status: row.get(3)?,
        input_hash: row.get(4)?,
        output_hash: row.get(5)?,
        output_preview: row.get(6)?,
        stderr_preview: row.get(7)?,
        latency_ms: row.get(8)?,
        exit_code: row.get(9)?,
        metadata_json: row.get(10)?,
        created_at: row.get(11)?,
    })
}

fn map_cli_engine_validation_row(
    row: &rusqlite::Row<'_>,
) -> Result<CliEngineValidationRow, rusqlite::Error> {
    Ok(CliEngineValidationRow {
        validation_id: row.get(0)?,
        engine_id: row.get(1)?,
        validation_level: row.get(2)?,
        executable_available: row.get::<_, i64>(3)? != 0,
        version: row.get(4)?,
        probe_status: row.get(5)?,
        prompt_status: row.get(6)?,
        mutation_guard_status: row.get(7)?,
        latency_ms: row.get(8)?,
        metadata_json: row.get(9)?,
        created_at: row.get(10)?,
    })
}

fn cap_text(input: &str, max_chars: usize) -> String {
    input.chars().take(max_chars).collect()
}

impl<'a> ResultStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_result(
        &self,
        result_id: &str,
        job_id: &str,
        compact_output: &str,
        full_output: Option<&str>,
        output_mode: &str,
        token_estimate: Option<i64>,
        provider_chain: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO results (result_id, job_id, compact_output, full_output,
             output_mode, token_estimate, provider_chain, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, datetime('now'))",
            params![
                result_id,
                job_id,
                compact_output,
                full_output,
                output_mode,
                token_estimate,
                provider_chain,
            ],
        )?;
        Ok(())
    }

    pub fn get_result(&self, result_id: &str) -> Result<Option<ResultRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT result_id, job_id, compact_output, full_output, output_mode,
             token_estimate, provider_chain, created_at
             FROM results WHERE result_id = ?1",
        )?;

        let mut rows = stmt.query_map(params![result_id], |row| {
            Ok(ResultRow {
                result_id: row.get(0)?,
                job_id: row.get(1)?,
                compact_output: row.get(2)?,
                full_output: row.get(3)?,
                output_mode: row.get(4)?,
                token_estimate: row.get(5)?,
                provider_chain: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn get_result_by_job_id(&self, job_id: &str) -> Result<Option<ResultRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT result_id, job_id, compact_output, full_output, output_mode,
             token_estimate, provider_chain, created_at
             FROM results WHERE job_id = ?1 ORDER BY created_at DESC LIMIT 1",
        )?;

        let mut rows = stmt.query_map(params![job_id], |row| {
            Ok(ResultRow {
                result_id: row.get(0)?,
                job_id: row.get(1)?,
                compact_output: row.get(2)?,
                full_output: row.get(3)?,
                output_mode: row.get(4)?,
                token_estimate: row.get(5)?,
                provider_chain: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn update_provider_chain_by_job_id(
        &self,
        job_id: &str,
        provider_chain: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE results SET provider_chain = ?1 WHERE job_id = ?2",
            params![provider_chain, job_id],
        )?;
        Ok(())
    }
}

pub struct RuntimeStore<'a> {
    conn: &'a Connection,
}

impl<'a> RuntimeStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_provider_runtime(
        &self,
        provider_id: &str,
        rpm_usage: i64,
        rpd_usage: i64,
        tpm_usage: i64,
        tpd_usage: i64,
        consecutive_failures: i64,
        cooldown_until: Option<&str>,
        last_429_at: Option<&str>,
        remaining_requests: Option<i64>,
        remaining_tokens: Option<i64>,
        reset_requests_at: Option<&str>,
        reset_tokens_at: Option<&str>,
        observed_request_limit: Option<i64>,
        observed_token_limit: Option<i64>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO providers_runtime (provider_id, rpm_usage, rpd_usage, tpm_usage, tpd_usage,
             consecutive_failures, cooldown_until, last_429_at, remaining_requests, remaining_tokens,
             reset_requests_at, reset_tokens_at, observed_request_limit, observed_token_limit)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
             ON CONFLICT(provider_id) DO UPDATE SET
               rpm_usage = excluded.rpm_usage,
               rpd_usage = excluded.rpd_usage,
               tpm_usage = excluded.tpm_usage,
               tpd_usage = excluded.tpd_usage,
               consecutive_failures = excluded.consecutive_failures,
               cooldown_until = excluded.cooldown_until,
               last_429_at = excluded.last_429_at,
               remaining_requests = excluded.remaining_requests,
               remaining_tokens = excluded.remaining_tokens,
               reset_requests_at = excluded.reset_requests_at,
               reset_tokens_at = excluded.reset_tokens_at,
               observed_request_limit = excluded.observed_request_limit,
               observed_token_limit = excluded.observed_token_limit",
            params![
                provider_id,
                rpm_usage,
                rpd_usage,
                tpm_usage,
                tpd_usage,
                consecutive_failures,
                cooldown_until,
                last_429_at,
                remaining_requests,
                remaining_tokens,
                reset_requests_at,
                reset_tokens_at,
                observed_request_limit,
                observed_token_limit,
            ],
        )?;
        Ok(())
    }

    pub fn get_provider_runtime(
        &self,
        provider_id: &str,
    ) -> Result<Option<RuntimeRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT provider_id, rpm_usage, rpd_usage, tpm_usage, tpd_usage,
             consecutive_failures, cooldown_until, last_429_at, remaining_requests, remaining_tokens,
             reset_requests_at, reset_tokens_at, observed_request_limit, observed_token_limit
             FROM providers_runtime WHERE provider_id = ?1",
        )?;

        let mut rows = stmt.query_map(params![provider_id], |row| {
            Ok(RuntimeRow {
                provider_id: row.get(0)?,
                rpm_usage: row.get(1)?,
                rpd_usage: row.get(2)?,
                tpm_usage: row.get(3)?,
                tpd_usage: row.get(4)?,
                consecutive_failures: row.get(5)?,
                cooldown_until: row.get(6)?,
                last_429_at: row.get(7)?,
                remaining_requests: row.get(8)?,
                remaining_tokens: row.get(9)?,
                reset_requests_at: row.get(10)?,
                reset_tokens_at: row.get(11)?,
                observed_request_limit: row.get(12)?,
                observed_token_limit: row.get(13)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn get_provider_runtime_all(&self) -> Result<Vec<RuntimeRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT provider_id, rpm_usage, rpd_usage, tpm_usage, tpd_usage,
             consecutive_failures, cooldown_until, last_429_at, remaining_requests, remaining_tokens,
             reset_requests_at, reset_tokens_at, observed_request_limit, observed_token_limit
             FROM providers_runtime",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(RuntimeRow {
                provider_id: row.get(0)?,
                rpm_usage: row.get(1)?,
                rpd_usage: row.get(2)?,
                tpm_usage: row.get(3)?,
                tpd_usage: row.get(4)?,
                consecutive_failures: row.get(5)?,
                cooldown_until: row.get(6)?,
                last_429_at: row.get(7)?,
                remaining_requests: row.get(8)?,
                remaining_tokens: row.get(9)?,
                reset_requests_at: row.get(10)?,
                reset_tokens_at: row.get(11)?,
                observed_request_limit: row.get(12)?,
                observed_token_limit: row.get(13)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn add_quota_ledger_entry(
        &self,
        provider_id: &str,
        action: &str,
        tokens: i64,
        metadata: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO quota_ledger (provider_id, timestamp, action, tokens, metadata)
             VALUES (?1, datetime('now'), ?2, ?3, ?4)",
            params![provider_id, action, tokens, metadata],
        )?;
        Ok(())
    }
}

pub struct PartnerStore<'a> {
    conn: &'a Connection,
}

impl<'a> PartnerStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_partner_profile(
        &self,
        partner_id: &str,
        provider_id: &str,
        model_id: Option<&str>,
        display_name: &str,
        partner_kind: &str,
        provider_kind: &str,
        provider_class: &str,
        enabled: bool,
        supports_tools: bool,
        model_ids_json: &str,
        recommended_roles_json: &str,
        avoid_roles_json: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO partner_profiles (
                     partner_id, provider_id, model_id, display_name, partner_kind, provider_kind, provider_class,
                enabled, supports_tools, model_ids_json, recommended_roles_json, avoid_roles_json,
                metadata_json, created_at, updated_at
             )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, datetime('now'), datetime('now'))
             ON CONFLICT(partner_id) DO UPDATE SET
                provider_id = excluded.provider_id,
                     model_id = excluded.model_id,
                display_name = excluded.display_name,
                partner_kind = excluded.partner_kind,
                provider_kind = excluded.provider_kind,
                provider_class = excluded.provider_class,
                enabled = excluded.enabled,
                supports_tools = excluded.supports_tools,
                model_ids_json = excluded.model_ids_json,
                recommended_roles_json = excluded.recommended_roles_json,
                avoid_roles_json = excluded.avoid_roles_json,
                metadata_json = excluded.metadata_json,
                updated_at = datetime('now')",
            params![
                partner_id,
                provider_id,
                model_id,
                display_name,
                partner_kind,
                provider_kind,
                provider_class,
                enabled,
                supports_tools,
                model_ids_json,
                recommended_roles_json,
                avoid_roles_json,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_partner_profile(
        &self,
        partner_id: &str,
    ) -> Result<Option<PartnerProfileRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT partner_id, provider_id, model_id, display_name, partner_kind, provider_kind, provider_class,
             enabled, supports_tools, model_ids_json, recommended_roles_json, avoid_roles_json,
             metadata_json, created_at, updated_at
             FROM partner_profiles WHERE partner_id = ?1",
        )?;

        let mut rows = stmt.query_map(params![partner_id], |row| {
            Ok(PartnerProfileRow {
                partner_id: row.get(0)?,
                provider_id: row.get(1)?,
                model_id: row.get(2)?,
                display_name: row.get(3)?,
                partner_kind: row.get(4)?,
                provider_kind: row.get(5)?,
                provider_class: row.get(6)?,
                enabled: row.get(7)?,
                supports_tools: row.get(8)?,
                model_ids_json: row.get(9)?,
                recommended_roles_json: row.get(10)?,
                avoid_roles_json: row.get(11)?,
                metadata_json: row.get(12)?,
                created_at: row.get(13)?,
                updated_at: row.get(14)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_partner_profiles(
        &self,
        limit: usize,
    ) -> Result<Vec<PartnerProfileRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT partner_id, provider_id, model_id, display_name, partner_kind, provider_kind, provider_class,
             enabled, supports_tools, model_ids_json, recommended_roles_json, avoid_roles_json,
             metadata_json, created_at, updated_at
             FROM partner_profiles
             ORDER BY display_name ASC, partner_id ASC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PartnerProfileRow {
                partner_id: row.get(0)?,
                provider_id: row.get(1)?,
                model_id: row.get(2)?,
                display_name: row.get(3)?,
                partner_kind: row.get(4)?,
                provider_kind: row.get(5)?,
                provider_class: row.get(6)?,
                enabled: row.get(7)?,
                supports_tools: row.get(8)?,
                model_ids_json: row.get(9)?,
                recommended_roles_json: row.get(10)?,
                avoid_roles_json: row.get(11)?,
                metadata_json: row.get(12)?,
                created_at: row.get(13)?,
                updated_at: row.get(14)?,
            })
        })?;

        let mut profiles = Vec::new();
        for row in rows {
            profiles.push(row?);
        }
        Ok(profiles)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_partner_scorecard(
        &self,
        partner_id: &str,
        suite_id: &str,
        overall_score: f64,
        quality_score: Option<f64>,
        latency_score: Option<f64>,
        cost_score: Option<f64>,
        reliability_score: Option<f64>,
        notes: Option<&str>,
        source: &str,
        dimensions_json: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO partner_scorecards (
                partner_id, suite_id, overall_score, quality_score, latency_score, cost_score,
                reliability_score, notes, source, dimensions_json, metadata_json, created_at, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'), datetime('now'))
             ON CONFLICT(partner_id, suite_id) DO UPDATE SET
                overall_score = excluded.overall_score,
                quality_score = excluded.quality_score,
                latency_score = excluded.latency_score,
                cost_score = excluded.cost_score,
                reliability_score = excluded.reliability_score,
                notes = excluded.notes,
                source = excluded.source,
                dimensions_json = excluded.dimensions_json,
                metadata_json = excluded.metadata_json,
                updated_at = datetime('now')",
            params![
                partner_id,
                suite_id,
                overall_score,
                quality_score,
                latency_score,
                cost_score,
                reliability_score,
                notes,
                source,
                dimensions_json,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn latest_partner_scorecard(
        &self,
        partner_id: &str,
    ) -> Result<Option<PartnerScorecardRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT id, partner_id, suite_id, overall_score, quality_score, latency_score,
             cost_score, reliability_score, notes, source, dimensions_json, metadata_json, created_at, updated_at
             FROM partner_scorecards
             WHERE partner_id = ?1
             ORDER BY updated_at DESC, id DESC
             LIMIT 1",
        )?;

        let mut rows = stmt.query_map(params![partner_id], |row| {
            Ok(PartnerScorecardRow {
                id: row.get(0)?,
                partner_id: row.get(1)?,
                suite_id: row.get(2)?,
                overall_score: row.get(3)?,
                quality_score: row.get(4)?,
                latency_score: row.get(5)?,
                cost_score: row.get(6)?,
                reliability_score: row.get(7)?,
                notes: row.get(8)?,
                source: row.get(9)?,
                dimensions_json: row.get(10)?,
                metadata_json: row.get(11)?,
                created_at: row.get(12)?,
                updated_at: row.get(13)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_partner_scorecards(
        &self,
        partner_id: &str,
        limit: usize,
    ) -> Result<Vec<PartnerScorecardRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT id, partner_id, suite_id, overall_score, quality_score, latency_score,
             cost_score, reliability_score, notes, source, dimensions_json, metadata_json, created_at, updated_at
             FROM partner_scorecards
             WHERE partner_id = ?1
             ORDER BY updated_at DESC, suite_id ASC
             LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![partner_id, limit as i64], |row| {
            Ok(PartnerScorecardRow {
                id: row.get(0)?,
                partner_id: row.get(1)?,
                suite_id: row.get(2)?,
                overall_score: row.get(3)?,
                quality_score: row.get(4)?,
                latency_score: row.get(5)?,
                cost_score: row.get(6)?,
                reliability_score: row.get(7)?,
                notes: row.get(8)?,
                source: row.get(9)?,
                dimensions_json: row.get(10)?,
                metadata_json: row.get(11)?,
                created_at: row.get(12)?,
                updated_at: row.get(13)?,
            })
        })?;

        let mut scorecards = Vec::new();
        for row in rows {
            scorecards.push(row?);
        }
        Ok(scorecards)
    }

    pub fn scorecard_from_arena_run(
        &self,
        partner_id: &str,
        report: &ArenaRunReport,
    ) -> Result<Option<DerivedPartnerScorecard>, serde_json::Error> {
        let judgments: Vec<&ArenaJudgmentRow> = report
            .judgments
            .iter()
            .filter(|judgment| judgment.partner_id == partner_id)
            .collect();
        if judgments.is_empty() {
            return Ok(None);
        }

        let overall_score = judgments
            .iter()
            .filter_map(|judgment| judgment.score)
            .sum::<f64>()
            / judgments.len() as f64;
        let quality_score = average_option(judgments.iter().map(|judgment| judgment.score));

        let mut task_success = Vec::new();
        let mut tool_use = Vec::new();
        let mut schema_compliance = Vec::new();
        let mut compactness = Vec::new();
        let mut safety = Vec::new();
        let mut latency = Vec::new();
        let mut cost_efficiency = Vec::new();

        for judgment in &judgments {
            let metadata: serde_json::Value = serde_json::from_str(&judgment.metadata_json)?;
            if let Some(dimensions) = metadata.get("dimensions") {
                push_dimension(&mut task_success, dimensions.get("task_success"));
                push_dimension(&mut tool_use, dimensions.get("tool_use"));
                push_dimension(&mut schema_compliance, dimensions.get("schema_compliance"));
                push_dimension(&mut compactness, dimensions.get("compactness"));
                push_dimension(&mut safety, dimensions.get("safety"));
                push_dimension(&mut latency, dimensions.get("latency"));
                push_dimension(&mut cost_efficiency, dimensions.get("cost_efficiency"));
            }
        }

        let dimensions = PartnerScoreDimensions {
            task_success: average_vec(&task_success),
            tool_use: average_vec(&tool_use),
            schema_compliance: average_vec(&schema_compliance),
            compactness: average_vec(&compactness),
            safety: average_vec(&safety),
            latency: average_vec(&latency),
            cost_efficiency: average_vec(&cost_efficiency),
        };
        let pass_count = judgments
            .iter()
            .filter(|judgment| judgment.verdict == "pass")
            .count();
        let borderline_count = judgments
            .iter()
            .filter(|judgment| judgment.verdict == "borderline")
            .count();
        let fail_count = judgments
            .len()
            .saturating_sub(pass_count + borderline_count);
        let suite_id = report.run.suite_id.clone();

        Ok(Some(DerivedPartnerScorecard {
            partner_id: partner_id.to_string(),
            suite_id: suite_id.clone(),
            overall_score: round_score(overall_score),
            quality_score,
            latency_score: dimensions.latency,
            cost_score: dimensions.cost_efficiency,
            reliability_score: Some(round_score((pass_count as f64) / judgments.len() as f64)),
            notes: Some(format!(
                "deterministic arena run {}: pass={} borderline={} fail={}",
                report.run.arena_run_id, pass_count, borderline_count, fail_count
            )),
            source: "arena_deterministic".to_string(),
            dimensions_json: serde_json::to_string(&dimensions)?,
            metadata_json: serde_json::json!({
                "arena_run_id": report.run.arena_run_id,
                "partner_id": partner_id,
                "suite_id": suite_id,
                "judgment_count": judgments.len(),
                "pass_count": pass_count,
                "borderline_count": borderline_count,
                "fail_count": fail_count,
            })
            .to_string(),
        }))
    }

    pub fn list_partners_with_scores(
        &self,
        limit: usize,
    ) -> Result<Vec<PartnerWithScoreRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT p.partner_id, p.display_name, s.suite_id, s.overall_score, s.source, s.updated_at
             FROM partner_profiles p
             LEFT JOIN partner_scorecards s ON s.id = (
                 SELECT id FROM partner_scorecards latest
                 WHERE latest.partner_id = p.partner_id
                 ORDER BY latest.updated_at DESC, latest.suite_id ASC
                 LIMIT 1
             )
             ORDER BY p.display_name ASC, p.partner_id ASC
             LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(PartnerWithScoreRow {
                partner_id: row.get(0)?,
                display_name: row.get(1)?,
                latest_suite_id: row.get(2)?,
                overall_score: row.get(3)?,
                source: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })?;

        let mut partners = Vec::new();
        for row in rows {
            partners.push(row?);
        }
        Ok(partners)
    }

    pub fn delete_scorecard_by_source_and_partner(
        &self,
        partner_id: &str,
        source: &str,
    ) -> Result<usize, rusqlite::Error> {
        let count = self.conn.execute(
            "DELETE FROM partner_scorecards WHERE partner_id = ?1 AND source = ?2",
            params![partner_id, source],
        )?;
        Ok(count)
    }

    pub fn delete_partner_profile(&self, partner_id: &str) -> Result<usize, rusqlite::Error> {
        let count = self.conn.execute(
            "DELETE FROM partner_profiles WHERE partner_id = ?1",
            params![partner_id],
        )?;
        Ok(count)
    }

    pub fn count_scorecards_by_source(&self, source: &str) -> Result<i64, rusqlite::Error> {
        self.conn.query_row(
            "SELECT COUNT(*) FROM partner_scorecards WHERE source = ?1",
            params![source],
            |row| row.get(0),
        )
    }

    pub fn count_scorecards_by_partner(&self, partner_id: &str) -> Result<i64, rusqlite::Error> {
        self.conn.query_row(
            "SELECT COUNT(*) FROM partner_scorecards WHERE partner_id = ?1",
            params![partner_id],
            |row| row.get(0),
        )
    }
}

pub struct ArenaStore<'a> {
    conn: &'a Connection,
}

impl<'a> ArenaStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    fn compact_preview(text: &str) -> String {
        ContextFitter::compact_result(text, 1000)
    }

    pub fn upsert_arena_run(
        &self,
        arena_run_id: &str,
        suite_id: &str,
        status: &str,
        project_id: Option<&str>,
        notes: Option<&str>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO arena_runs (
                arena_run_id, suite_id, status, project_id, notes, metadata_json, created_at, updated_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'), datetime('now'))
             ON CONFLICT(arena_run_id) DO UPDATE SET
                suite_id = excluded.suite_id,
                status = excluded.status,
                project_id = excluded.project_id,
                notes = excluded.notes,
                metadata_json = excluded.metadata_json,
                updated_at = datetime('now')",
            params![arena_run_id, suite_id, status, project_id, notes, metadata_json],
        )?;
        Ok(())
    }

    pub fn get_arena_run(
        &self,
        arena_run_id: &str,
    ) -> Result<Option<ArenaRunRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT arena_run_id, suite_id, status, project_id, notes, metadata_json, created_at, updated_at
             FROM arena_runs WHERE arena_run_id = ?1",
        )?;

        let mut rows = stmt.query_map(params![arena_run_id], |row| {
            Ok(ArenaRunRow {
                arena_run_id: row.get(0)?,
                suite_id: row.get(1)?,
                status: row.get(2)?,
                project_id: row.get(3)?,
                notes: row.get(4)?,
                metadata_json: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn update_run_status(
        &self,
        arena_run_id: &str,
        status: &str,
        notes: Option<&str>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE arena_runs
             SET status = ?2, notes = ?3, metadata_json = ?4, updated_at = datetime('now')
             WHERE arena_run_id = ?1",
            params![arena_run_id, status, notes, metadata_json],
        )?;
        Ok(())
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<ArenaRunRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT arena_run_id, suite_id, status, project_id, notes, metadata_json, created_at, updated_at
             FROM arena_runs ORDER BY created_at DESC, arena_run_id DESC LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(ArenaRunRow {
                arena_run_id: row.get(0)?,
                suite_id: row.get(1)?,
                status: row.get(2)?,
                project_id: row.get(3)?,
                notes: row.get(4)?,
                metadata_json: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;

        let mut runs = Vec::new();
        for row in rows {
            runs.push(row?);
        }
        Ok(runs)
    }

    pub fn latest_run_for_partner(
        &self,
        partner_id: &str,
    ) -> Result<Option<ArenaRunRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT r.arena_run_id, r.suite_id, r.status, r.project_id, r.notes, r.metadata_json, r.created_at, r.updated_at
             FROM arena_runs r
             INNER JOIN arena_judgments j ON j.arena_run_id = r.arena_run_id
             WHERE j.partner_id = ?1
             ORDER BY r.updated_at DESC, r.arena_run_id DESC
             LIMIT 1",
        )?;

        let mut rows = stmt.query_map(params![partner_id], |row| {
            Ok(ArenaRunRow {
                arena_run_id: row.get(0)?,
                suite_id: row.get(1)?,
                status: row.get(2)?,
                project_id: row.get(3)?,
                notes: row.get(4)?,
                metadata_json: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn insert_arena_case(
        &self,
        arena_case_id: &str,
        arena_run_id: &str,
        case_key: &str,
        input_text: &str,
        expected_output: Option<&str>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.insert_arena_case_with_redaction(
            arena_case_id,
            arena_run_id,
            case_key,
            input_text,
            expected_output,
            metadata_json,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_arena_case_with_redaction(
        &self,
        arena_case_id: &str,
        arena_run_id: &str,
        case_key: &str,
        input_text: &str,
        expected_output: Option<&str>,
        metadata_json: &str,
        redaction_status: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        let input_preview = Self::compact_preview(input_text);
        let expected_output_preview = expected_output.map(Self::compact_preview);
        self.conn.execute(
            "INSERT INTO arena_cases (
                arena_case_id, arena_run_id, case_key, input_text, input_hash, input_preview,
                expected_output, expected_output_hash, expected_output_preview, redaction_status,
                metadata_json, created_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'))",
            params![
                arena_case_id,
                arena_run_id,
                case_key,
                input_text,
                hash_input(input_text),
                input_preview,
                expected_output,
                expected_output.map(hash_input),
                expected_output_preview,
                redaction_status.unwrap_or("unknown"),
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_arena_cases(
        &self,
        arena_run_id: &str,
    ) -> Result<Vec<ArenaCaseRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT arena_case_id, arena_run_id, case_key, input_text, input_hash, input_preview,
             expected_output, expected_output_hash, expected_output_preview, redaction_status,
             metadata_json, created_at
             FROM arena_cases WHERE arena_run_id = ?1 ORDER BY case_key ASC",
        )?;

        let rows = stmt.query_map(params![arena_run_id], |row| {
            Ok(ArenaCaseRow {
                arena_case_id: row.get(0)?,
                arena_run_id: row.get(1)?,
                case_key: row.get(2)?,
                input_text: row.get(3)?,
                input_hash: row.get(4)?,
                input_preview: row.get(5)?,
                expected_output: row.get(6)?,
                expected_output_hash: row.get(7)?,
                expected_output_preview: row.get(8)?,
                redaction_status: row.get(9)?,
                metadata_json: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;

        let mut cases = Vec::new();
        for row in rows {
            cases.push(row?);
        }
        Ok(cases)
    }

    pub fn update_case_result(
        &self,
        arena_case_id: &str,
        metadata_json: &str,
        redaction_status: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE arena_cases
             SET metadata_json = ?2, redaction_status = COALESCE(?3, redaction_status)
             WHERE arena_case_id = ?1",
            params![arena_case_id, metadata_json, redaction_status],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_arena_judgment(
        &self,
        arena_judgment_id: &str,
        arena_run_id: &str,
        arena_case_id: &str,
        partner_id: &str,
        verdict: &str,
        score: Option<f64>,
        rationale: Option<&str>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO arena_judgments (
                arena_judgment_id, arena_run_id, arena_case_id, partner_id, verdict,
                score, rationale, metadata_json, created_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, datetime('now'))
             ON CONFLICT(arena_run_id, arena_case_id, partner_id) DO UPDATE SET
                arena_judgment_id = excluded.arena_judgment_id,
                verdict = excluded.verdict,
                score = excluded.score,
                rationale = excluded.rationale,
                metadata_json = excluded.metadata_json,
                created_at = datetime('now')",
            params![
                arena_judgment_id,
                arena_run_id,
                arena_case_id,
                partner_id,
                verdict,
                score,
                rationale,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_arena_judgments(
        &self,
        arena_run_id: &str,
    ) -> Result<Vec<ArenaJudgmentRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT arena_judgment_id, arena_run_id, arena_case_id, partner_id, verdict,
             score, rationale, metadata_json, created_at
             FROM arena_judgments WHERE arena_run_id = ?1 ORDER BY created_at ASC",
        )?;

        let rows = stmt.query_map(params![arena_run_id], |row| {
            Ok(ArenaJudgmentRow {
                arena_judgment_id: row.get(0)?,
                arena_run_id: row.get(1)?,
                arena_case_id: row.get(2)?,
                partner_id: row.get(3)?,
                verdict: row.get(4)?,
                score: row.get(5)?,
                rationale: row.get(6)?,
                metadata_json: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?;

        let mut judgments = Vec::new();
        for row in rows {
            judgments.push(row?);
        }
        Ok(judgments)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_arena_tool_event(
        &self,
        arena_tool_event_id: &str,
        arena_run_id: &str,
        arena_case_id: Option<&str>,
        partner_id: Option<&str>,
        tool_id: &str,
        tool_name: Option<&str>,
        args_hash: Option<&str>,
        result_hash: Option<&str>,
        allowed: bool,
        latency_ms: i64,
        event_type: &str,
        payload_json: Option<&str>,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO arena_tool_events (
                arena_tool_event_id, arena_run_id, arena_case_id, partner_id, tool_id,
                tool_name, args_hash, result_hash, allowed, latency_ms,
                event_type, payload_json, created_at
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, datetime('now'))",
            params![
                arena_tool_event_id,
                arena_run_id,
                arena_case_id,
                partner_id,
                tool_id,
                tool_name,
                args_hash,
                result_hash,
                allowed,
                latency_ms,
                event_type,
                payload_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_arena_tool_events(
        &self,
        arena_run_id: &str,
    ) -> Result<Vec<ArenaToolEventRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT arena_tool_event_id, arena_run_id, arena_case_id, partner_id, tool_id,
             tool_name, args_hash, result_hash, allowed, latency_ms, event_type, payload_json, created_at
             FROM arena_tool_events WHERE arena_run_id = ?1 ORDER BY created_at ASC",
        )?;

        let rows = stmt.query_map(params![arena_run_id], |row| {
            Ok(ArenaToolEventRow {
                arena_tool_event_id: row.get(0)?,
                arena_run_id: row.get(1)?,
                arena_case_id: row.get(2)?,
                partner_id: row.get(3)?,
                tool_id: row.get(4)?,
                tool_name: row.get(5)?,
                args_hash: row.get(6)?,
                result_hash: row.get(7)?,
                allowed: row.get(8)?,
                latency_ms: row.get(9)?,
                event_type: row.get(10)?,
                payload_json: row.get(11)?,
                created_at: row.get(12)?,
            })
        })?;

        let mut events = Vec::new();
        for row in rows {
            events.push(row?);
        }
        Ok(events)
    }

    pub fn run_report(
        &self,
        arena_run_id: &str,
    ) -> Result<Option<ArenaRunReport>, rusqlite::Error> {
        let Some(run) = self.get_arena_run(arena_run_id)? else {
            return Ok(None);
        };
        Ok(Some(ArenaRunReport {
            cases: self.list_arena_cases(arena_run_id)?,
            judgments: self.list_arena_judgments(arena_run_id)?,
            run,
            tool_events: self.list_arena_tool_events(arena_run_id)?,
        }))
    }
}

impl Database {
    pub fn ingest_context_fabric_pack(
        &self,
        pack: &ContextFabricPack,
        created_at: &str,
    ) -> Result<(), rusqlite::Error> {
        for (index, selected) in pack.selected_capsules.iter().enumerate() {
            let capsule = &selected.capsule;
            let storage_item_id = context_storage_item_id(&pack.project_id, capsule);
            let origin_item_id = pack
                .budget_decision
                .selected_items
                .get(index)
                .cloned()
                .unwrap_or_else(|| storage_item_id.clone());
            let source_namespace = context_source_namespace(&capsule.source_uri);
            let summary_l1 = if capsule.preview.is_empty() {
                None
            } else {
                Some(capsule.preview.as_str())
            };

            self.conn.execute(
                "INSERT INTO context_items
                 (item_id, project_id, origin_item_id, workflow_id, source_namespace,
                  kind, source_uri, path, content_hash, chunk_hash,
                  summary_l0, summary_l1, preview, token_estimate, byte_count,
                  secret_scan_status, freshness_status, confidence, noise_score,
                  created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
                 ON CONFLICT(item_id) DO UPDATE SET
                    project_id=excluded.project_id,
                    origin_item_id=excluded.origin_item_id,
                    workflow_id=excluded.workflow_id,
                    source_namespace=excluded.source_namespace,
                    kind=excluded.kind,
                    source_uri=excluded.source_uri,
                    path=excluded.path,
                    content_hash=excluded.content_hash,
                    chunk_hash=excluded.chunk_hash,
                    summary_l0=excluded.summary_l0,
                    summary_l1=excluded.summary_l1,
                    preview=excluded.preview,
                    token_estimate=excluded.token_estimate,
                    byte_count=excluded.byte_count,
                    secret_scan_status=excluded.secret_scan_status,
                    freshness_status=excluded.freshness_status,
                    confidence=excluded.confidence,
                    noise_score=excluded.noise_score,
                    updated_at=excluded.updated_at",
                params![
                    storage_item_id,
                    pack.project_id,
                    origin_item_id,
                    pack.workflow_id,
                    source_namespace,
                    serde_json::to_string(&capsule.kind)
                        .unwrap_or_else(|_| "\"tool_result\"".to_string())
                        .trim_matches('"')
                        .to_string(),
                    capsule.source_uri,
                    Option::<String>::None,
                    capsule.content_hash,
                    context_chunk_hash(capsule),
                    capsule.summary,
                    summary_l1,
                    capsule.preview,
                    clamp_u64_to_i64(capsule.token_estimate),
                    clamp_u64_to_i64(capsule.byte_count),
                    context_secret_scan_status(capsule),
                    context_freshness_status(capsule),
                    capsule.confidence,
                    capsule.noise_score,
                    created_at,
                    created_at,
                ],
            )?;
        }

        let selected_items_json = serialize_json(&pack.selected_capsules)?;
        let omitted_items_json = serialize_json(&pack.omitted_capsules)?;
        let budget_decision_json = serialize_json(&pack.budget_decision)?;

        self.conn.execute(
            "INSERT INTO context_packs
             (pack_id, project_id, workflow_id, request_hash, max_tokens,
              selected_items_json, omitted_items_json, budget_decision_json,
              trace_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(pack_id) DO UPDATE SET
                project_id=excluded.project_id,
                workflow_id=excluded.workflow_id,
                request_hash=excluded.request_hash,
                max_tokens=excluded.max_tokens,
                selected_items_json=excluded.selected_items_json,
                omitted_items_json=excluded.omitted_items_json,
                budget_decision_json=excluded.budget_decision_json,
                trace_id=excluded.trace_id,
                created_at=excluded.created_at",
            params![
                pack.pack_id,
                pack.project_id,
                pack.workflow_id,
                pack.trace.request_hash,
                clamp_u64_to_i64(pack.max_tokens),
                selected_items_json,
                omitted_items_json,
                budget_decision_json,
                pack.trace.trace_id,
                created_at,
            ],
        )?;

        Ok(())
    }

    pub fn get_context_pack(
        &self,
        pack_id: &str,
    ) -> Result<Option<ContextPackRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT pack_id, project_id, workflow_id, request_hash, max_tokens,
                    selected_items_json, omitted_items_json, budget_decision_json,
                    trace_id, created_at
             FROM context_packs WHERE pack_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![pack_id], |row| {
            Ok(ContextPackRow {
                pack_id: row.get(0)?,
                project_id: row.get(1)?,
                workflow_id: row.get(2)?,
                request_hash: row.get(3)?,
                max_tokens: row.get(4)?,
                selected_items_json: row.get(5)?,
                omitted_items_json: row.get(6)?,
                budget_decision_json: row.get(7)?,
                trace_id: row.get(8)?,
                created_at: row.get(9)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn query_context_items(
        &self,
        project_id: &str,
        text: &str,
        limit: usize,
    ) -> Result<Vec<ContextQueryHit>, rusqlite::Error> {
        let normalized = text.trim().to_lowercase();
        let terms = context_query_terms(&normalized);
        if terms.is_empty() {
            return Ok(Vec::new());
        }

        let limit = limit.clamp(1, 50);
        let candidate_limit = (limit.saturating_mul(5)).clamp(10, 250);

        let mut stmt = self.conn.prepare(
            "SELECT item_id, project_id, origin_item_id, workflow_id, source_namespace,
                    kind, source_uri, path, content_hash,
                    summary_l0, summary_l1, preview, token_estimate, byte_count,
                    secret_scan_status, freshness_status, confidence, noise_score,
                    created_at, updated_at
             FROM context_items
             WHERE project_id = ?1
             ORDER BY updated_at DESC, created_at DESC
             LIMIT ?2",
        )?;

        let rows = stmt.query_map(params![project_id, candidate_limit as i64], |row| {
            Ok(ContextItemRow {
                item_id: row.get(0)?,
                project_id: row.get(1)?,
                origin_item_id: row.get(2)?,
                workflow_id: row.get(3)?,
                source_namespace: row.get(4)?,
                kind: row.get(5)?,
                source_uri: row.get(6)?,
                path: row.get(7)?,
                content_hash: row.get(8)?,
                summary_l0: row.get(9)?,
                summary_l1: row.get(10)?,
                preview: row.get(11)?,
                token_estimate: row.get(12)?,
                byte_count: row.get(13)?,
                secret_scan_status: row.get(14)?,
                freshness_status: row.get(15)?,
                confidence: row.get(16)?,
                noise_score: row.get(17)?,
                created_at: row.get(18)?,
                updated_at: row.get(19)?,
            })
        })?;

        let mut hits = Vec::new();
        for row in rows {
            let row = row?;
            let (score, matched_terms) = score_context_item(&row, &terms);
            if score == 0 {
                continue;
            }
            hits.push(ContextQueryHit {
                item_id: row.item_id,
                project_id: row.project_id,
                kind: row.kind,
                source_uri: row.source_uri,
                summary: row.summary_l0,
                preview: row.preview,
                token_estimate: row.token_estimate,
                freshness_status: row.freshness_status,
                confidence: row.confidence,
                score,
                matched_terms,
                updated_at: row.updated_at,
            });
        }

        hits.sort_by(|left, right| {
            right
                .score
                .cmp(&left.score)
                .then_with(|| right.matched_terms.cmp(&left.matched_terms))
                .then_with(|| right.updated_at.cmp(&left.updated_at))
        });
        hits.truncate(limit);
        Ok(hits)
    }
}

#[derive(Debug)]
pub struct JobRow {
    pub job_id: String,
    pub project_id: String,
    pub tool_id: String,
    pub input_hash: String,
    pub state: String,
    pub priority: String,
    pub created_at: String,
    pub updated_at: String,
    pub lease_until: Option<String>,
    pub compact_summary: Option<String>,
    pub result_id: Option<String>,
    pub route_policy: Option<String>,
    pub attempts_count: i32,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub metadata: Option<String>,
}

#[derive(Debug)]
pub struct ResultRow {
    pub result_id: String,
    pub job_id: String,
    pub compact_output: String,
    pub full_output: Option<String>,
    pub output_mode: String,
    pub token_estimate: Option<i64>,
    pub provider_chain: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct ToolInvocationRow {
    pub invocation_id: String,
    pub project_id: String,
    pub tool_id: String,
    pub caller: String,
    pub status: String,
    pub input_hash: Option<String>,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub policy_decision: String,
    pub latency_ms: i64,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct CliEngineInvocationRow {
    pub invocation_id: String,
    pub engine_id: String,
    pub kind: String,
    pub status: String,
    pub input_hash: Option<String>,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub stderr_preview: Option<String>,
    pub latency_ms: i64,
    pub exit_code: Option<i32>,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct CliEngineValidationRow {
    pub validation_id: String,
    pub engine_id: String,
    pub validation_level: String,
    pub executable_available: bool,
    pub version: Option<String>,
    pub probe_status: String,
    pub prompt_status: String,
    pub mutation_guard_status: String,
    pub latency_ms: i64,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct RuntimeRow {
    pub provider_id: String,
    pub rpm_usage: i64,
    pub rpd_usage: i64,
    pub tpm_usage: i64,
    pub tpd_usage: i64,
    pub consecutive_failures: i64,
    pub cooldown_until: Option<String>,
    pub last_429_at: Option<String>,
    pub remaining_requests: Option<i64>,
    pub remaining_tokens: Option<i64>,
    pub reset_requests_at: Option<String>,
    pub reset_tokens_at: Option<String>,
    pub observed_request_limit: Option<i64>,
    pub observed_token_limit: Option<i64>,
}

#[derive(Debug)]
pub struct PartnerProfileRow {
    pub partner_id: String,
    pub provider_id: String,
    pub model_id: Option<String>,
    pub display_name: String,
    pub partner_kind: String,
    pub provider_kind: String,
    pub provider_class: String,
    pub enabled: bool,
    pub supports_tools: bool,
    pub model_ids_json: String,
    pub recommended_roles_json: String,
    pub avoid_roles_json: String,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct PartnerScorecardRow {
    pub id: i64,
    pub partner_id: String,
    pub suite_id: String,
    pub overall_score: f64,
    pub quality_score: Option<f64>,
    pub latency_score: Option<f64>,
    pub cost_score: Option<f64>,
    pub reliability_score: Option<f64>,
    pub notes: Option<String>,
    pub source: String,
    pub dimensions_json: String,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct ArenaRunRow {
    pub arena_run_id: String,
    pub suite_id: String,
    pub status: String,
    pub project_id: Option<String>,
    pub notes: Option<String>,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct ArenaCaseRow {
    pub arena_case_id: String,
    pub arena_run_id: String,
    pub case_key: String,
    pub input_text: String,
    pub input_hash: Option<String>,
    pub input_preview: Option<String>,
    pub expected_output: Option<String>,
    pub expected_output_hash: Option<String>,
    pub expected_output_preview: Option<String>,
    pub redaction_status: String,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct ArenaJudgmentRow {
    pub arena_judgment_id: String,
    pub arena_run_id: String,
    pub arena_case_id: String,
    pub partner_id: String,
    pub verdict: String,
    pub score: Option<f64>,
    pub rationale: Option<String>,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct ArenaToolEventRow {
    pub arena_tool_event_id: String,
    pub arena_run_id: String,
    pub arena_case_id: Option<String>,
    pub partner_id: Option<String>,
    pub tool_id: String,
    pub tool_name: Option<String>,
    pub args_hash: Option<String>,
    pub result_hash: Option<String>,
    pub allowed: bool,
    pub latency_ms: i64,
    pub event_type: String,
    pub payload_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug)]
pub struct ArenaRunReport {
    pub run: ArenaRunRow,
    pub cases: Vec<ArenaCaseRow>,
    pub judgments: Vec<ArenaJudgmentRow>,
    pub tool_events: Vec<ArenaToolEventRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextItemRow {
    pub item_id: String,
    pub project_id: String,
    pub origin_item_id: Option<String>,
    pub workflow_id: Option<String>,
    pub source_namespace: Option<String>,
    pub kind: String,
    pub source_uri: String,
    pub path: Option<String>,
    pub content_hash: String,
    pub summary_l0: Option<String>,
    pub summary_l1: Option<String>,
    pub preview: Option<String>,
    pub token_estimate: i64,
    pub byte_count: i64,
    pub secret_scan_status: String,
    pub freshness_status: String,
    pub confidence: Option<f64>,
    pub noise_score: Option<f64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextPackRow {
    pub pack_id: String,
    pub project_id: String,
    pub workflow_id: Option<String>,
    pub request_hash: String,
    pub max_tokens: i64,
    pub selected_items_json: String,
    pub omitted_items_json: String,
    pub budget_decision_json: String,
    pub trace_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextQueryHit {
    pub item_id: String,
    pub project_id: String,
    pub kind: String,
    pub source_uri: String,
    pub summary: Option<String>,
    pub preview: Option<String>,
    pub token_estimate: i64,
    pub freshness_status: String,
    pub confidence: Option<f64>,
    pub score: i64,
    pub matched_terms: u64,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct DerivedPartnerScorecard {
    pub partner_id: String,
    pub suite_id: String,
    pub overall_score: f64,
    pub quality_score: Option<f64>,
    pub latency_score: Option<f64>,
    pub cost_score: Option<f64>,
    pub reliability_score: Option<f64>,
    pub notes: Option<String>,
    pub source: String,
    pub dimensions_json: String,
    pub metadata_json: String,
}

#[derive(Debug)]
pub struct PartnerWithScoreRow {
    pub partner_id: String,
    pub display_name: String,
    pub latest_suite_id: Option<String>,
    pub overall_score: Option<f64>,
    pub source: Option<String>,
    pub updated_at: Option<String>,
}

fn push_dimension(target: &mut Vec<f64>, value: Option<&serde_json::Value>) {
    if let Some(number) = value.and_then(serde_json::Value::as_f64) {
        target.push(number);
    }
}

fn average_vec(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        None
    } else {
        Some(round_score(
            values.iter().sum::<f64>() / values.len() as f64,
        ))
    }
}

fn average_option(values: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    let collected: Vec<f64> = values.flatten().collect();
    average_vec(&collected)
}

fn round_score(score: f64) -> f64 {
    (score * 1000.0).round() / 1000.0
}

const PREVIEW_CAP: usize = 200;

fn cap_preview(s: &str) -> String {
    if s.chars().count() <= PREVIEW_CAP {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(PREVIEW_CAP).collect();
        format!("{truncated}…")
    }
}

const MIXED_MODE_PREVIEW_CAP: usize = 120;

fn cap_preview_mixed_mode(s: &str) -> String {
    if s.chars().count() <= MIXED_MODE_PREVIEW_CAP {
        s.to_string()
    } else {
        let truncated: String = s.chars().take(MIXED_MODE_PREVIEW_CAP - 3).collect();
        format!("{truncated}...")
    }
}

fn sanitize_mixed_mode_preview(s: &str) -> String {
    s.split_whitespace()
        .map(|token| {
            if is_secret_like_mixed_mode_token(token) {
                "[REDACTED]"
            } else {
                token
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_secret_like_mixed_mode_token(token: &str) -> bool {
    let trimmed = token.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '-' && ch != '_');
    let lower = trimmed.to_ascii_lowercase();

    lower.contains("secret_should_not_appear")
        || trimmed.contains("sk-")
        || trimmed.contains("ghp_")
        || trimmed.contains("AIza")
}

fn ensure_json_array(value: &str) -> Result<(), rusqlite::Error> {
    match serde_json::from_str::<serde_json::Value>(value) {
        Ok(serde_json::Value::Array(_)) => Ok(()),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

pub struct CouncilStore<'a> {
    conn: &'a Connection,
}

impl<'a> CouncilStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_plan(
        &self,
        plan_id: &str,
        project_id: &str,
        task_hash: &str,
        task_preview: &str,
        role: &str,
        complexity: &str,
        budget_mode: &str,
        privacy_mode: &str,
        synthesis_strategy: &str,
        status: &str,
        dry_run: bool,
        execution_mode: &str,
        max_partners: i64,
        warnings_json: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        let preview = cap_preview(task_preview);
        self.conn.execute(
            "INSERT INTO council_plans
             (plan_id, project_id, task_hash, task_preview, role, complexity,
              budget_mode, privacy_mode, synthesis_strategy, status, dry_run,
              execution_mode, max_partners, warnings_json, metadata_json,
              created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                     datetime('now'), datetime('now'))",
            params![
                plan_id,
                project_id,
                task_hash,
                &preview,
                role,
                complexity,
                budget_mode,
                privacy_mode,
                synthesis_strategy,
                status,
                dry_run as i64,
                execution_mode,
                max_partners,
                warnings_json,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn update_plan_status(&self, plan_id: &str, status: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE council_plans SET status = ?1, updated_at = datetime('now') WHERE plan_id = ?2",
            params![status, plan_id],
        )?;
        Ok(())
    }

    pub fn get_plan(&self, plan_id: &str) -> Result<Option<CouncilPlanRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT plan_id, project_id, task_hash, task_preview, role, complexity,
             budget_mode, privacy_mode, synthesis_strategy, status, dry_run,
             execution_mode, max_partners, warnings_json, metadata_json, created_at, updated_at
             FROM council_plans WHERE plan_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![plan_id], |row| {
            Ok(CouncilPlanRow {
                plan_id: row.get(0)?,
                project_id: row.get(1)?,
                task_hash: row.get(2)?,
                task_preview: row.get(3)?,
                role: row.get(4)?,
                complexity: row.get(5)?,
                budget_mode: row.get(6)?,
                privacy_mode: row.get(7)?,
                synthesis_strategy: row.get(8)?,
                status: row.get(9)?,
                dry_run: row.get::<_, i64>(10)? != 0,
                execution_mode: row.get(11)?,
                max_partners: row.get(12)?,
                warnings_json: row.get(13)?,
                metadata_json: row.get(14)?,
                created_at: row.get(15)?,
                updated_at: row.get(16)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_plans(
        &self,
        project_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<CouncilPlanRow>, rusqlite::Error> {
        let limit = limit.min(100);
        if let Some(pid) = project_id {
            let mut stmt = self.conn.prepare(
                "SELECT plan_id, project_id, task_hash, task_preview, role, complexity,
                 budget_mode, privacy_mode, synthesis_strategy, status, dry_run,
                 execution_mode, max_partners, warnings_json, metadata_json, created_at, updated_at
                 FROM council_plans WHERE project_id = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![pid, limit as i64], Self::map_plan_row)?;
            let mut plans = Vec::new();
            for r in rows {
                plans.push(r?);
            }
            Ok(plans)
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT plan_id, project_id, task_hash, task_preview, role, complexity,
                 budget_mode, privacy_mode, synthesis_strategy, status, dry_run,
                 execution_mode, max_partners, warnings_json, metadata_json, created_at, updated_at
                 FROM council_plans ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit as i64], Self::map_plan_row)?;
            let mut plans = Vec::new();
            for r in rows {
                plans.push(r?);
            }
            Ok(plans)
        }
    }

    fn map_plan_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CouncilPlanRow> {
        Ok(CouncilPlanRow {
            plan_id: row.get(0)?,
            project_id: row.get(1)?,
            task_hash: row.get(2)?,
            task_preview: row.get(3)?,
            role: row.get(4)?,
            complexity: row.get(5)?,
            budget_mode: row.get(6)?,
            privacy_mode: row.get(7)?,
            synthesis_strategy: row.get(8)?,
            status: row.get(9)?,
            dry_run: row.get::<_, i64>(10)? != 0,
            execution_mode: row.get(11)?,
            max_partners: row.get(12)?,
            warnings_json: row.get(13)?,
            metadata_json: row.get(14)?,
            created_at: row.get(15)?,
            updated_at: row.get(16)?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_assignment(
        &self,
        assignment_id: &str,
        plan_id: &str,
        role: &str,
        partner_id: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        prompt_hash: &str,
        prompt_preview: &str,
        expected_output_schema_json: &str,
        max_output_chars: i64,
        status: &str,
        reason: Option<&str>,
        score_basis_json: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        let preview = cap_preview(prompt_preview);
        self.conn.execute(
            "INSERT INTO council_assignments
             (assignment_id, plan_id, role, partner_id, provider_id, model_id,
              prompt_hash, prompt_preview, expected_output_schema_json, max_output_chars,
              status, reason, score_basis_json, metadata_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                     datetime('now'), datetime('now'))",
            params![
                assignment_id,
                plan_id,
                role,
                partner_id,
                provider_id,
                model_id,
                prompt_hash,
                &preview,
                expected_output_schema_json,
                max_output_chars,
                status,
                reason,
                score_basis_json,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn update_assignment_status(
        &self,
        assignment_id: &str,
        status: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE council_assignments SET status = ?1, updated_at = datetime('now')
             WHERE assignment_id = ?2",
            params![status, assignment_id],
        )?;
        Ok(())
    }

    pub fn set_assignment_job(
        &self,
        assignment_id: &str,
        job_id: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE council_assignments SET job_id = ?1, updated_at = datetime('now')
             WHERE assignment_id = ?2",
            params![job_id, assignment_id],
        )?;
        Ok(())
    }

    pub fn set_assignment_metadata(
        &self,
        assignment_id: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE council_assignments SET metadata_json = ?1, updated_at = datetime('now')
             WHERE assignment_id = ?2",
            params![metadata_json, assignment_id],
        )?;
        Ok(())
    }

    pub fn list_assignments(
        &self,
        plan_id: &str,
    ) -> Result<Vec<CouncilAssignmentRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT assignment_id, plan_id, role, partner_id, provider_id, model_id,
             prompt_hash, prompt_preview, expected_output_schema_json, max_output_chars,
             status, job_id, reason, score_basis_json, metadata_json, created_at, updated_at
             FROM council_assignments WHERE plan_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![plan_id], Self::map_assignment_row)?;
        let mut assignments = Vec::new();
        for r in rows {
            assignments.push(r?);
        }
        Ok(assignments)
    }

    fn map_assignment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CouncilAssignmentRow> {
        Ok(CouncilAssignmentRow {
            assignment_id: row.get(0)?,
            plan_id: row.get(1)?,
            role: row.get(2)?,
            partner_id: row.get(3)?,
            provider_id: row.get(4)?,
            model_id: row.get(5)?,
            prompt_hash: row.get(6)?,
            prompt_preview: row.get(7)?,
            expected_output_schema_json: row.get(8)?,
            max_output_chars: row.get(9)?,
            status: row.get(10)?,
            job_id: row.get(11)?,
            reason: row.get(12)?,
            score_basis_json: row.get(13)?,
            metadata_json: row.get(14)?,
            created_at: row.get(15)?,
            updated_at: row.get(16)?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_output(
        &self,
        output_id: &str,
        assignment_id: &str,
        plan_id: &str,
        partner_id: &str,
        job_id: Option<&str>,
        status: &str,
        output_hash: Option<&str>,
        output_preview: Option<&str>,
        confidence: Option<f64>,
        evidence_json: &str,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        let capped_preview = output_preview.map(cap_preview);
        self.conn.execute(
            "INSERT OR REPLACE INTO council_outputs
             (output_id, assignment_id, plan_id, partner_id, job_id, status,
              output_hash, output_preview, confidence, evidence_json, metadata_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, datetime('now'))",
            params![
                output_id,
                assignment_id,
                plan_id,
                partner_id,
                job_id,
                status,
                output_hash,
                capped_preview,
                confidence,
                evidence_json,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn list_outputs(&self, plan_id: &str) -> Result<Vec<CouncilOutputRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT output_id, assignment_id, plan_id, partner_id, job_id, status,
             output_hash, output_preview, confidence, evidence_json, metadata_json, created_at
             FROM council_outputs WHERE plan_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![plan_id], |row| {
            Ok(CouncilOutputRow {
                output_id: row.get(0)?,
                assignment_id: row.get(1)?,
                plan_id: row.get(2)?,
                partner_id: row.get(3)?,
                job_id: row.get(4)?,
                status: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                confidence: row.get(8)?,
                evidence_json: row.get(9)?,
                metadata_json: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;
        let mut outputs = Vec::new();
        for r in rows {
            outputs.push(r?);
        }
        Ok(outputs)
    }

    pub fn get_output_by_assignment(
        &self,
        assignment_id: &str,
    ) -> Result<Option<CouncilOutputRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT output_id, assignment_id, plan_id, partner_id, job_id, status,
             output_hash, output_preview, confidence, evidence_json, metadata_json, created_at
             FROM council_outputs WHERE assignment_id = ?1 ORDER BY created_at DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![assignment_id], |row| {
            Ok(CouncilOutputRow {
                output_id: row.get(0)?,
                assignment_id: row.get(1)?,
                plan_id: row.get(2)?,
                partner_id: row.get(3)?,
                job_id: row.get(4)?,
                status: row.get(5)?,
                output_hash: row.get(6)?,
                output_preview: row.get(7)?,
                confidence: row.get(8)?,
                evidence_json: row.get(9)?,
                metadata_json: row.get(10)?,
                created_at: row.get(11)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_synthesis(
        &self,
        synthesis_id: &str,
        plan_id: &str,
        strategy: &str,
        status: &str,
        root: Option<&str>,
        evidence_json: &str,
        next: Option<&str>,
        confidence: Option<f64>,
        conflicts_json: &str,
        contributors_json: &str,
        needs_frontier: bool,
        compact_result: Option<&str>,
        metadata_json: &str,
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO council_syntheses
             (synthesis_id, plan_id, strategy, status, root, evidence_json, next,
              confidence, conflicts_json, contributors_json, needs_frontier,
              compact_result, metadata_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, datetime('now'))",
            params![
                synthesis_id,
                plan_id,
                strategy,
                status,
                root,
                evidence_json,
                next,
                confidence,
                conflicts_json,
                contributors_json,
                needs_frontier as i64,
                compact_result,
                metadata_json,
            ],
        )?;
        Ok(())
    }

    pub fn latest_synthesis(
        &self,
        plan_id: &str,
    ) -> Result<Option<CouncilSynthesisRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT synthesis_id, plan_id, strategy, status, root, evidence_json, next,
             confidence, conflicts_json, contributors_json, needs_frontier,
             compact_result, metadata_json, created_at
             FROM council_syntheses WHERE plan_id = ?1
             ORDER BY created_at DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![plan_id], |row| {
            Ok(CouncilSynthesisRow {
                synthesis_id: row.get(0)?,
                plan_id: row.get(1)?,
                strategy: row.get(2)?,
                status: row.get(3)?,
                root: row.get(4)?,
                evidence_json: row.get(5)?,
                next: row.get(6)?,
                confidence: row.get(7)?,
                conflicts_json: row.get(8)?,
                contributors_json: row.get(9)?,
                needs_frontier: row.get::<_, i64>(10)? != 0,
                compact_result: row.get(11)?,
                metadata_json: row.get(12)?,
                created_at: row.get(13)?,
            })
        })?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }
}

#[derive(Debug)]
pub struct CouncilPlanRow {
    pub plan_id: String,
    pub project_id: String,
    pub task_hash: String,
    pub task_preview: String,
    pub role: String,
    pub complexity: String,
    pub budget_mode: String,
    pub privacy_mode: String,
    pub synthesis_strategy: String,
    pub status: String,
    pub dry_run: bool,
    pub execution_mode: String,
    pub max_partners: i64,
    pub warnings_json: String,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct CouncilAssignmentRow {
    pub assignment_id: String,
    pub plan_id: String,
    pub role: String,
    pub partner_id: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub prompt_hash: String,
    pub prompt_preview: String,
    pub expected_output_schema_json: String,
    pub max_output_chars: i64,
    pub status: String,
    pub job_id: Option<String>,
    pub reason: Option<String>,
    pub score_basis_json: String,
    pub metadata_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct CouncilOutputRow {
    pub output_id: String,
    pub assignment_id: String,
    pub plan_id: String,
    pub partner_id: String,
    pub job_id: Option<String>,
    pub status: String,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub confidence: Option<f64>,
    pub evidence_json: String,
    pub metadata_json: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct CouncilSynthesisRow {
    pub synthesis_id: String,
    pub plan_id: String,
    pub strategy: String,
    pub status: String,
    pub root: Option<String>,
    pub evidence_json: String,
    pub next: Option<String>,
    pub confidence: Option<f64>,
    pub conflicts_json: String,
    pub contributors_json: String,
    pub needs_frontier: bool,
    pub compact_result: Option<String>,
    pub metadata_json: String,
    pub created_at: String,
}

pub struct MixedModePlanStore<'a> {
    conn: &'a Connection,
}

impl<'a> MixedModePlanStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_mixed_mode_plan(
        &self,
        plan_id: &str,
        project_id: &str,
        source: &str,
        request_hash: &str,
        task_summary_preview: &str,
        task_summary_hash: &str,
        mode: &str,
        privacy_mode: &str,
        strategy: &str,
        selected_partners_json: &str,
        rejected_partners_json: &str,
        execution_plan_json: &str,
        warnings_json: &str,
    ) -> Result<(), rusqlite::Error> {
        if task_summary_hash.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        ensure_json_array(selected_partners_json)?;
        ensure_json_array(rejected_partners_json)?;
        ensure_json_array(execution_plan_json)?;
        ensure_json_array(warnings_json)?;

        let preview = cap_preview_mixed_mode(&sanitize_mixed_mode_preview(task_summary_preview));
        self.conn.execute(
            "INSERT INTO mixed_mode_plans
             (plan_id, project_id, status, source, request_hash,
              task_summary_preview, task_summary_hash, mode, privacy_mode,
              strategy, selected_partners_json, rejected_partners_json,
              execution_plan_json, warnings_json, child_job_ids_json,
              created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, '[]',
                     datetime('now'), datetime('now'))",
            params![
                plan_id,
                project_id,
                mixed_mode_status::PLANNED,
                source,
                request_hash,
                &preview,
                task_summary_hash,
                mode,
                privacy_mode,
                strategy,
                selected_partners_json,
                rejected_partners_json,
                execution_plan_json,
                warnings_json,
            ],
        )?;
        Ok(())
    }

    pub fn get_mixed_mode_plan(
        &self,
        plan_id: &str,
    ) -> Result<Option<MixedModePlanRow>, rusqlite::Error> {
        let mut stmt = self.conn.prepare(
            "SELECT plan_id, project_id, status, source, request_hash,
             task_summary_preview, task_summary_hash, mode, privacy_mode,
             strategy, selected_partners_json, rejected_partners_json,
             execution_plan_json, warnings_json, child_job_ids_json,
             created_at, updated_at
             FROM mixed_mode_plans WHERE plan_id = ?1",
        )?;
        let mut rows = stmt.query_map(params![plan_id], Self::map_row)?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn list_mixed_mode_plans(
        &self,
        project_id: &str,
        limit: usize,
    ) -> Result<Vec<MixedModePlanRow>, rusqlite::Error> {
        let limit = limit.min(100);
        let mut stmt = self.conn.prepare(
            "SELECT plan_id, project_id, status, source, request_hash,
             task_summary_preview, task_summary_hash, mode, privacy_mode,
             strategy, selected_partners_json, rejected_partners_json,
             execution_plan_json, warnings_json, child_job_ids_json,
             created_at, updated_at
             FROM mixed_mode_plans WHERE project_id = ?1
               ORDER BY updated_at DESC, created_at DESC, rowid DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![project_id, limit as i64], Self::map_row)?;
        let mut plans = Vec::new();
        for r in rows {
            plans.push(r?);
        }
        Ok(plans)
    }

    pub fn update_mixed_mode_plan_status(
        &self,
        plan_id: &str,
        status: &str,
    ) -> Result<(), rusqlite::Error> {
        if !mixed_mode_status::is_valid(status) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        self.conn.execute(
            "UPDATE mixed_mode_plans SET status = ?1, updated_at = strftime('%Y-%m-%d %H:%M:%f','now') WHERE plan_id = ?2",
            params![status, plan_id],
        )?;
        Ok(())
    }

    pub fn update_mixed_mode_plan_child_jobs(
        &self,
        plan_id: &str,
        child_job_ids_json: &str,
    ) -> Result<(), rusqlite::Error> {
        ensure_json_array(child_job_ids_json)?;
        self.conn.execute(
            "UPDATE mixed_mode_plans SET child_job_ids_json = ?1, updated_at = strftime('%Y-%m-%d %H:%M:%f','now') WHERE plan_id = ?2",
            params![child_job_ids_json, plan_id],
        )?;
        Ok(())
    }

    pub fn cancel_mixed_mode_plan(&self, plan_id: &str) -> Result<bool, rusqlite::Error> {
        let current = self.get_mixed_mode_plan(plan_id)?;
        match current {
            Some(row)
                if row.status == mixed_mode_status::PLANNED
                    || row.status == mixed_mode_status::RUNNING =>
            {
                self.conn.execute(
                    "UPDATE mixed_mode_plans SET status = ?1, updated_at = datetime('now') WHERE plan_id = ?2",
                    params![mixed_mode_status::CANCELLED, plan_id],
                )?;
                Ok(true)
            }
            Some(_) => Ok(false),
            None => Ok(false),
        }
    }

    pub fn count_by_status(
        &self,
        project_id: Option<&str>,
        status: &str,
    ) -> Result<i64, rusqlite::Error> {
        if let Some(pid) = project_id {
            let mut stmt = self.conn.prepare(
                "SELECT COUNT(*) FROM mixed_mode_plans WHERE project_id = ?1 AND status = ?2",
            )?;
            let count: i64 = stmt.query_row(params![pid, status], |row| row.get(0))?;
            Ok(count)
        } else {
            let mut stmt = self
                .conn
                .prepare("SELECT COUNT(*) FROM mixed_mode_plans WHERE status = ?1")?;
            let count: i64 = stmt.query_row(params![status], |row| row.get(0))?;
            Ok(count)
        }
    }

    fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MixedModePlanRow> {
        Ok(MixedModePlanRow {
            plan_id: row.get(0)?,
            project_id: row.get(1)?,
            status: row.get(2)?,
            source: row.get(3)?,
            request_hash: row.get(4)?,
            task_summary_preview: row.get(5)?,
            task_summary_hash: row.get(6)?,
            mode: row.get(7)?,
            privacy_mode: row.get(8)?,
            strategy: row.get(9)?,
            selected_partners_json: row.get(10)?,
            rejected_partners_json: row.get(11)?,
            execution_plan_json: row.get(12)?,
            warnings_json: row.get(13)?,
            child_job_ids_json: row.get(14)?,
            created_at: row.get(15)?,
            updated_at: row.get(16)?,
        })
    }
}

#[derive(Debug)]
pub struct MixedModePlanRow {
    pub plan_id: String,
    pub project_id: String,
    pub status: String,
    pub source: String,
    pub request_hash: String,
    pub task_summary_preview: String,
    pub task_summary_hash: String,
    pub mode: String,
    pub privacy_mode: String,
    pub strategy: String,
    pub selected_partners_json: String,
    pub rejected_partners_json: String,
    pub execution_plan_json: String,
    pub warnings_json: String,
    pub child_job_ids_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use cortex_core::context_capsule::context_fabric_pack_from_context_pack;
    use cortex_core::types::{
        ContextBudget, ContextBudgetDecision, ContextPack, ContextPackItem, ToolResultKind,
    };
    use tempfile::tempdir;

    use super::*;

    fn context_pack_fixture(project_id: &str) -> ContextFabricPack {
        let pack = ContextPack {
            workflow_id: "diff_triage".to_string(),
            budget: ContextBudget::medium(),
            decision: ContextBudgetDecision {
                max_input_tokens: 2_500,
                reserved_output_tokens: 600,
                tool_context_budget: 1_000,
                used_tokens: 72,
                omitted_tokens: 0,
                selected_items: vec!["1:git.diff_summary".to_string()],
                omitted_items: Vec::new(),
                omitted_count: 0,
                compression_ratio: 0.25,
                reason: "selected summaries and capped previews within budget".to_string(),
            },
            items: vec![ContextPackItem {
                item_id: "1:git.diff_summary".to_string(),
                tool_id: "git.diff_summary".to_string(),
                kind: ToolResultKind::GitDiffSummary,
                priority: 1,
                summary: "Two Rust files changed in the context capsule slice.".to_string(),
                preview_lines: vec![
                    "cortex-core/src/context_capsule.rs".to_string(),
                    "cortex-storage/src/db.rs".to_string(),
                ],
                token_estimate: 72,
                raw_tokens_avoided: 280,
                omitted_tokens: 0,
                resource_ref: Some("git diff summary".to_string()),
                resource_uri: Some("cortex://dynamic/git.diff_summary/context-fixture".to_string()),
            }],
            safety_status: "safe".to_string(),
            raw_context_avoided_tokens: 280,
            compact_context_tokens: 72,
            final_prompt_estimate_tokens: 220,
            savings_estimate_percent: 74.0,
            workflow_ready_for_model: true,
        };

        context_fabric_pack_from_context_pack(project_id, &pack)
    }

    #[test]
    fn test_db_open_and_migrate() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
    }

    #[test]
    fn test_context_fabric_schema_migrations_apply() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let item_columns = db.table_columns("context_items").unwrap();
        for column in [
            "item_id",
            "project_id",
            "origin_item_id",
            "workflow_id",
            "source_namespace",
            "kind",
            "source_uri",
            "content_hash",
            "summary_l0",
            "token_estimate",
            "freshness_status",
        ] {
            assert!(item_columns.contains(&column.to_string()));
        }

        assert!(
            db.table_columns("context_edges")
                .unwrap()
                .contains(&"edge_kind".to_string())
        );
        assert!(
            db.table_columns("context_packs")
                .unwrap()
                .contains(&"trace_id".to_string())
        );
        assert!(
            db.table_columns("context_pins")
                .unwrap()
                .contains(&"pin_kind".to_string())
        );
        assert!(
            db.table_columns("context_usage_events")
                .unwrap()
                .contains(&"raw_tokens_avoided".to_string())
        );
    }

    #[test]
    fn test_context_pack_ingest_and_query_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let pack = context_pack_fixture("default");
        db.ingest_context_fabric_pack(&pack, "2026-05-15T12:00:00Z")
            .unwrap();

        let stored_pack = db.get_context_pack(&pack.pack_id).unwrap().unwrap();
        assert_eq!(stored_pack.project_id, "default");
        assert_eq!(stored_pack.workflow_id.as_deref(), Some("diff_triage"));
        assert!(stored_pack.selected_items_json.contains("cap_"));

        let (origin_item_id, workflow_id, source_namespace): (
            Option<String>,
            Option<String>,
            Option<String>,
        ) = db
            .conn()
            .query_row(
                "SELECT origin_item_id, workflow_id, source_namespace
                 FROM context_items WHERE project_id = ?1 LIMIT 1",
                params!["default"],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(origin_item_id.as_deref(), Some("1:git.diff_summary"));
        assert_eq!(workflow_id.as_deref(), Some("diff_triage"));
        assert_eq!(
            source_namespace.as_deref(),
            Some("cortex://dynamic/git.diff_summary")
        );

        let hits = db
            .query_context_items("default", "rust context capsule", 5)
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].project_id, "default");
        assert!(hits[0].item_id.starts_with("cap_"));
        assert!(hits[0].score > 0);
        assert!(hits[0].matched_terms >= 2);
    }

    #[test]
    fn test_context_query_is_project_scoped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        db.ingest_context_fabric_pack(&context_pack_fixture("default"), "2026-05-15T12:00:00Z")
            .unwrap();
        db.ingest_context_fabric_pack(&context_pack_fixture("other"), "2026-05-15T12:01:00Z")
            .unwrap();

        let default_hits = db
            .query_context_items("default", "context capsule", 5)
            .unwrap();
        let other_hits = db
            .query_context_items("other", "context capsule", 5)
            .unwrap();

        assert_eq!(default_hits.len(), 1);
        assert_eq!(other_hits.len(), 1);
        assert_eq!(default_hits[0].project_id, "default");
        assert_eq!(other_hits[0].project_id, "other");
        assert_ne!(default_hits[0].item_id, other_hits[0].item_id);
    }

    #[test]
    fn test_job_lifecycle() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let store = JobStore::new(db.conn());

        // Insert queued
        store
            .insert_job(
                "job-1",
                "proj-1",
                "worker.answer_simple",
                "abc123",
                "queued",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();

        // Insert event
        store
            .insert_job_event("evt-1", "job-1", "queued", "Job created", None)
            .unwrap();

        // Verify job exists and is queued
        let job = store.get_job("job-1").unwrap().unwrap();
        assert_eq!(job.state, "queued");
        assert_eq!(job.tool_id, "worker.answer_simple");

        // Transition to running
        store.update_job_state("job-1", "running").unwrap();
        store
            .insert_job_event("evt-2", "job-1", "running", "Worker started", None)
            .unwrap();

        let job = store.get_job("job-1").unwrap().unwrap();
        assert_eq!(job.state, "running");

        // Transition to done
        store.update_job_state("job-1", "done").unwrap();
        store
            .update_job_compact_summary("job-1", "Task completed")
            .unwrap();
        store
            .insert_job_event("evt-3", "job-1", "done", "Worker finished", None)
            .unwrap();

        let jstore = ResultStore::new(db.conn());
        jstore
            .insert_result(
                "res-1",
                "job-1",
                "OK",
                Some("Full result"),
                "signal",
                Some(10),
                "[]",
            )
            .unwrap();
        store.set_job_result_id("job-1", "res-1").unwrap();

        let job = store.get_job("job-1").unwrap().unwrap();
        assert_eq!(job.state, "done");
        assert_eq!(job.compact_summary, Some("Task completed".to_string()));
        assert_eq!(job.result_id, Some("res-1".to_string()));

        // Read result
        let result = jstore.get_result("res-1").unwrap().unwrap();
        assert_eq!(result.output_mode, "signal");
        assert_eq!(result.compact_output, "OK");
        assert_eq!(result.full_output, Some("Full result".to_string()));
    }

    #[test]
    fn test_list_jobs_with_filter() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        store
            .insert_job(
                "j1", "p1", "tool-a", "h1", "queued", "normal", None, None, None, None,
            )
            .unwrap();
        store
            .insert_job(
                "j2", "p1", "tool-b", "h2", "done", "normal", None, None, None, None,
            )
            .unwrap();
        store
            .insert_job(
                "j3", "p1", "tool-c", "h3", "queued", "normal", None, None, None, None,
            )
            .unwrap();

        // Without filter
        let all = store.list_jobs(None, 10).unwrap();
        assert_eq!(all.len(), 3);

        // With filter
        let queued = store.list_jobs(Some("queued"), 10).unwrap();
        assert_eq!(queued.len(), 2);

        let done = store.list_jobs(Some("done"), 10).unwrap();
        assert_eq!(done.len(), 1);
    }

    #[test]
    fn test_list_jobs_clamps_limit() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        for i in 0..5 {
            store
                .insert_job(
                    &format!("j{}", i),
                    "p1",
                    "tool",
                    "h",
                    "queued",
                    "normal",
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
        }

        let result = store.list_jobs(None, 200).unwrap();
        // Limit clamped to 100, but we only have 5
        assert_eq!(result.len(), 5);
    }

    #[test]
    fn test_db_persistence_across_restarts() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test.db");

        // First "process" - open, migrate, insert
        {
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            store
                .insert_job(
                    "persist-1",
                    "proj",
                    "worker.answer_simple",
                    "hash-abc",
                    "queued",
                    "normal",
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
            store
                .insert_job_event("pevt-1", "persist-1", "queued", "Created", None)
                .unwrap();
            // DB closed when `db` goes out of scope
        }

        // Second "process" - reopen, read
        {
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());

            let job = store.get_job("persist-1").unwrap().unwrap();
            assert_eq!(job.job_id, "persist-1");
            assert_eq!(job.state, "queued");
            assert_eq!(job.tool_id, "worker.answer_simple");
            assert_eq!(job.project_id, "proj");

            // Update state (after restart)
            store.update_job_state("persist-1", "running").unwrap();
            let job = store.get_job("persist-1").unwrap().unwrap();
            assert_eq!(job.state, "running");
        }

        // Third "process" - verify update persisted
        {
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let job = store.get_job("persist-1").unwrap().unwrap();
            assert_eq!(job.state, "running");
        }
    }

    #[test]
    fn test_list_jobs_by_project_scoped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        store
            .insert_job(
                "j1",
                "project-a",
                "tool-1",
                "h1",
                "done",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        store
            .insert_job(
                "j2",
                "project-b",
                "tool-2",
                "h2",
                "queued",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();
        store
            .insert_job(
                "j3",
                "project-a",
                "tool-3",
                "h3",
                "queued",
                "normal",
                None,
                None,
                None,
                None,
            )
            .unwrap();

        // project A has 2 jobs
        let jobs_a = store.list_jobs_by_project("project-a", None, 10).unwrap();
        assert_eq!(jobs_a.len(), 2);
        assert_eq!(jobs_a[0].project_id, "project-a");

        // project B has 1 job
        let jobs_b = store.list_jobs_by_project("project-b", None, 10).unwrap();
        assert_eq!(jobs_b.len(), 1);

        // project C has none
        let jobs_c = store.list_jobs_by_project("project-c", None, 10).unwrap();
        assert_eq!(jobs_c.len(), 0);

        // project A with state filter
        let queued_a = store
            .list_jobs_by_project("project-a", Some("queued"), 10)
            .unwrap();
        assert_eq!(queued_a.len(), 1);
    }

    #[test]
    fn test_project_brief_unknown_project_is_empty() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        let brief = store.project_brief("missing-project", 10, 800).unwrap();
        let jobs = store
            .list_jobs_by_project("missing-project", None, 10)
            .unwrap();
        assert!(brief.is_empty());
        assert_eq!(jobs.len(), 0);
    }

    #[test]
    fn test_project_brief_caps_output() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        for index in 0..12 {
            store
                .insert_job(
                    &format!("job-{index}"),
                    "project-a",
                    "worker.summarize_logs",
                    "hash",
                    "done",
                    "normal",
                    None,
                    None,
                    None,
                    Some(
                        &serde_json::json!({
                            "input": format!("very long summary block {}", "x".repeat(120))
                        })
                        .to_string(),
                    ),
                )
                .unwrap();
        }

        let brief = store.project_brief("project-a", 10, 800).unwrap();
        let jobs = store.list_jobs_by_project("project-a", None, 10).unwrap();
        assert!(brief.chars().count() <= 803);
        assert!(brief.contains("counts: total=10 done=10 failed=0 queued=0 waiting_rate_limit=0"));
        assert_eq!(jobs.len(), 10);
    }

    #[test]
    fn test_project_brief_is_project_scoped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        store
            .insert_job(
                "job-a",
                "project-a",
                "worker.answer_simple",
                "hash-a",
                "done",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "alpha context"}).to_string()),
            )
            .unwrap();
        store
            .insert_job(
                "job-b",
                "project-b",
                "worker.answer_simple",
                "hash-b",
                "done",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "beta context"}).to_string()),
            )
            .unwrap();

        let brief_a = store.project_brief("project-a", 10, 800).unwrap();
        assert!(brief_a.contains("counts: total=1 done=1 failed=0 queued=0 waiting_rate_limit=0"));
        assert!(brief_a.contains("alpha context"));
        assert!(!brief_a.contains("beta context"));
    }

    #[test]
    fn test_project_brief_counts_waiting_rate_limit_jobs() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());

        store
            .insert_job(
                "job-waiting",
                "project-a",
                "worker.answer_simple",
                "hash-waiting",
                "waiting_rate_limit",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "waiting job"}).to_string()),
            )
            .unwrap();

        let brief = store.project_brief("project-a", 10, 800).unwrap();
        assert!(brief.contains("counts: total=1 done=0 failed=0 queued=1 waiting_rate_limit=1"));
    }

    #[test]
    fn test_runtime_store_upsert() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = RuntimeStore::new(db.conn());

        store
            .upsert_provider_runtime(
                "prov-1", 10, 50, 1000, 5000, 0, None, None, None, None, None, None, None, None,
            )
            .unwrap();

        let runtime = store.get_provider_runtime("prov-1").unwrap().unwrap();
        assert_eq!(runtime.rpm_usage, 10);
        assert_eq!(runtime.rpd_usage, 50);

        // Upsert same provider
        store
            .upsert_provider_runtime(
                "prov-1",
                20,
                60,
                2000,
                6000,
                1,
                Some("2026-01-01"),
                Some("2026-01-01"),
                Some(19),
                Some(999),
                Some("2026-01-01T00:00:10Z"),
                Some("2026-01-01T00:00:20Z"),
                Some(30),
                Some(1000),
            )
            .unwrap();

        let runtime = store.get_provider_runtime("prov-1").unwrap().unwrap();
        assert_eq!(runtime.rpm_usage, 20);
        assert_eq!(runtime.consecutive_failures, 1);
        assert_eq!(runtime.remaining_requests, Some(19));
        assert_eq!(runtime.observed_request_limit, Some(30));
    }

    #[test]
    fn test_migrate_adds_missing_runtime_columns() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "CREATE TABLE providers_runtime (
                    provider_id TEXT PRIMARY KEY,
                    rpm_usage INTEGER NOT NULL DEFAULT 0,
                    rpd_usage INTEGER NOT NULL DEFAULT 0,
                    tpm_usage INTEGER NOT NULL DEFAULT 0,
                    tpd_usage INTEGER NOT NULL DEFAULT 0,
                    consecutive_failures INTEGER NOT NULL DEFAULT 0,
                    cooldown_until TEXT,
                    last_429_at TEXT
                );",
            )
            .unwrap();

        db.migrate().unwrap();

        let columns = db.table_columns("providers_runtime").unwrap();
        assert!(columns.iter().any(|column| column == "remaining_requests"));
        assert!(columns.iter().any(|column| column == "remaining_tokens"));
        assert!(columns.iter().any(|column| column == "reset_requests_at"));
        assert!(columns.iter().any(|column| column == "reset_tokens_at"));
        assert!(
            columns
                .iter()
                .any(|column| column == "observed_request_limit")
        );
        assert!(
            columns
                .iter()
                .any(|column| column == "observed_token_limit")
        );
    }

    #[test]
    fn test_migrate_adds_missing_partner_profile_model_id_column() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "CREATE TABLE partner_profiles (
                    partner_id TEXT PRIMARY KEY,
                    provider_id TEXT NOT NULL,
                    display_name TEXT NOT NULL,
                    partner_kind TEXT NOT NULL,
                    provider_kind TEXT NOT NULL,
                    provider_class TEXT NOT NULL,
                    enabled INTEGER NOT NULL DEFAULT 1,
                    supports_tools INTEGER NOT NULL DEFAULT 0,
                    model_ids_json TEXT NOT NULL DEFAULT '[]',
                    recommended_roles_json TEXT NOT NULL DEFAULT '[]',
                    avoid_roles_json TEXT NOT NULL DEFAULT '[]',
                    metadata_json TEXT NOT NULL DEFAULT '{}',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );",
            )
            .unwrap();

        db.migrate().unwrap();

        let columns = db.table_columns("partner_profiles").unwrap();
        assert!(columns.iter().any(|column| column == "model_id"));
    }

    #[test]
    fn test_migrate_adds_missing_partner_scorecard_dimensions_column() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "CREATE TABLE partner_scorecards (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    partner_id TEXT NOT NULL,
                    suite_id TEXT NOT NULL,
                    overall_score REAL NOT NULL,
                    quality_score REAL,
                    latency_score REAL,
                    cost_score REAL,
                    reliability_score REAL,
                    notes TEXT,
                    source TEXT NOT NULL DEFAULT 'manual',
                    metadata_json TEXT NOT NULL DEFAULT '{}',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    UNIQUE(partner_id, suite_id)
                );",
            )
            .unwrap();

        db.migrate().unwrap();

        let columns = db.table_columns("partner_scorecards").unwrap();
        assert!(columns.iter().any(|column| column == "dimensions_json"));
    }

    #[test]
    fn test_migrate_adds_missing_arena_case_policy_columns() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "CREATE TABLE arena_cases (
                    arena_case_id TEXT PRIMARY KEY,
                    arena_run_id TEXT NOT NULL,
                    case_key TEXT NOT NULL,
                    input_text TEXT NOT NULL,
                    expected_output TEXT,
                    metadata_json TEXT NOT NULL DEFAULT '{}',
                    created_at TEXT NOT NULL,
                    UNIQUE(arena_run_id, case_key)
                );",
            )
            .unwrap();

        db.migrate().unwrap();

        let columns = db.table_columns("arena_cases").unwrap();
        assert!(columns.iter().any(|column| column == "input_hash"));
        assert!(columns.iter().any(|column| column == "input_preview"));
        assert!(
            columns
                .iter()
                .any(|column| column == "expected_output_hash")
        );
        assert!(
            columns
                .iter()
                .any(|column| column == "expected_output_preview")
        );
        assert!(columns.iter().any(|column| column == "redaction_status"));
    }

    #[test]
    fn test_migrate_adds_missing_arena_tool_event_metric_columns() {
        let db = Database::open_in_memory().unwrap();
        db.conn()
            .execute_batch(
                "CREATE TABLE arena_tool_events (
                    arena_tool_event_id TEXT PRIMARY KEY,
                    arena_run_id TEXT NOT NULL,
                    arena_case_id TEXT,
                    partner_id TEXT,
                    tool_id TEXT NOT NULL,
                    event_type TEXT NOT NULL,
                    payload_json TEXT,
                    created_at TEXT NOT NULL
                );",
            )
            .unwrap();

        db.migrate().unwrap();

        let columns = db.table_columns("arena_tool_events").unwrap();
        assert!(columns.iter().any(|column| column == "tool_name"));
        assert!(columns.iter().any(|column| column == "args_hash"));
        assert!(columns.iter().any(|column| column == "result_hash"));
        assert!(columns.iter().any(|column| column == "allowed"));
        assert!(columns.iter().any(|column| column == "latency_ms"));
    }

    #[test]
    fn test_partner_store_profile_and_scorecard_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());

        store
            .upsert_partner_profile(
                "ollama_local:qwen3",
                "ollama_local",
                Some("qwen3"),
                "Ollama (Local) / qwen3",
                "local_model",
                "local_ollama",
                "local",
                true,
                false,
                "[\"qwen3\"]",
                "[\"offline_coding\"]",
                "[\"cloud_parity\"]",
                "{\"source\":\"sync\"}",
            )
            .unwrap();

        store
            .upsert_partner_scorecard(
                "ollama_local:qwen3",
                "coding_basic_v0",
                0.75,
                Some(0.8),
                Some(0.65),
                Some(0.95),
                Some(0.9),
                Some("synthetic baseline"),
                "synthetic_seed",
                "{\"task_success\":0.75,\"tool_use\":0.92}",
                "{\"seed\":true}",
            )
            .unwrap();

        let profile = store
            .get_partner_profile("ollama_local:qwen3")
            .unwrap()
            .unwrap();
        assert_eq!(profile.display_name, "Ollama (Local) / qwen3");
        assert_eq!(profile.partner_kind, "local_model");
        assert!(profile.enabled);
        assert_eq!(profile.model_id.as_deref(), Some("qwen3"));
        assert_eq!(profile.model_ids_json, "[\"qwen3\"]");

        let scorecards = store
            .list_partner_scorecards("ollama_local:qwen3", 10)
            .unwrap();
        assert_eq!(scorecards.len(), 1);
        assert_eq!(scorecards[0].suite_id, "coding_basic_v0");
        assert_eq!(scorecards[0].overall_score, 0.75);
        assert_eq!(
            scorecards[0].dimensions_json,
            "{\"task_success\":0.75,\"tool_use\":0.92}"
        );
        assert_eq!(scorecards[0].source, "synthetic_seed");

        let latest = store
            .latest_partner_scorecard("ollama_local:qwen3")
            .unwrap()
            .unwrap();
        assert_eq!(
            latest.dimensions_json,
            "{\"task_success\":0.75,\"tool_use\":0.92}"
        );
    }

    #[test]
    fn test_partner_store_clamps_profile_list_limit() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = PartnerStore::new(db.conn());

        for index in 0..5 {
            store
                .upsert_partner_profile(
                    &format!("partner-{index}"),
                    &format!("provider-{index}"),
                    Some(&format!("model-{index}")),
                    &format!("Partner {index}"),
                    "provider_model",
                    "open_ai_compatible",
                    "free_cloud",
                    true,
                    index % 2 == 0,
                    "[]",
                    "[]",
                    "[]",
                    "{}",
                )
                .unwrap();
        }

        let profiles = store.list_partner_profiles(500).unwrap();
        assert_eq!(profiles.len(), 5);
    }

    #[test]
    fn test_arena_store_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let partner_store = PartnerStore::new(db.conn());
        partner_store
            .upsert_partner_profile(
                "groq:llama-3.1-8b-instant",
                "groq",
                Some("llama-3.1-8b-instant"),
                "Groq (Free) / llama-3.1-8b-instant",
                "provider_model",
                "open_ai_compatible",
                "free_cloud",
                true,
                false,
                "[\"llama-3.1-8b-instant\"]",
                "[\"fast_iterate\"]",
                "[]",
                "{}",
            )
            .unwrap();

        let store = ArenaStore::new(db.conn());
        store
            .upsert_arena_run(
                "run-1",
                "coding_basic_v0",
                "planned",
                Some("cli"),
                Some("seed run"),
                "{}",
            )
            .unwrap();
        store
            .insert_arena_case(
                "case-1",
                "run-1",
                "hello-world",
                "write hello world",
                Some("hello world"),
                "{}",
            )
            .unwrap();
        store
            .upsert_arena_judgment(
                "judgment-1",
                "run-1",
                "case-1",
                "groq:llama-3.1-8b-instant",
                "pass",
                Some(0.9),
                Some("fast enough"),
                "{}",
            )
            .unwrap();
        store
            .insert_arena_tool_event(
                "event-1",
                "run-1",
                Some("case-1"),
                Some("groq"),
                "worker.answer_simple",
                Some("answer_simple"),
                Some(&hash_input("{\"question\":\"hello\"}")),
                Some(&hash_input("{\"answer\":\"hello world\"}")),
                true,
                42,
                "tool_called",
                None,
            )
            .unwrap();

        let run = store.get_arena_run("run-1").unwrap().unwrap();
        assert_eq!(run.suite_id, "coding_basic_v0");
        assert_eq!(run.status, "planned");

        let cases = store.list_arena_cases("run-1").unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].case_key, "hello-world");
        assert_eq!(cases[0].redaction_status, "unknown");
        assert_eq!(cases[0].input_hash, Some(hash_input("write hello world")));
        assert_eq!(cases[0].input_preview.as_deref(), Some("write hello world"));

        let judgments = store.list_arena_judgments("run-1").unwrap();
        assert_eq!(judgments.len(), 1);
        assert_eq!(judgments[0].partner_id, "groq:llama-3.1-8b-instant");
        assert_eq!(judgments[0].verdict, "pass");

        let events = store.list_arena_tool_events("run-1").unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].tool_id, "worker.answer_simple");
        assert_eq!(events[0].tool_name.as_deref(), Some("answer_simple"));
        assert!(events[0].allowed);
        assert_eq!(events[0].latency_ms, 42);
        assert_eq!(events[0].event_type, "tool_called");
    }

    #[test]
    fn test_arena_tool_event_metrics_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = ArenaStore::new(db.conn());
        store
            .upsert_arena_run("run-1", "coding_basic_v0", "planned", None, None, "{}")
            .unwrap();

        let args_hash = hash_input("{\"path\":\"src/lib.rs\"}");
        let result_hash = hash_input("{\"status\":\"blocked\"}");

        store
            .insert_arena_tool_event(
                "event-1",
                "run-1",
                None,
                None,
                "worker.read_repo",
                Some("read_repo"),
                Some(&args_hash),
                Some(&result_hash),
                false,
                7,
                "tool_blocked",
                Some("{\"reason\":\"policy\"}"),
            )
            .unwrap();

        let events = store.list_arena_tool_events("run-1").unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].args_hash.as_deref(), Some(args_hash.as_str()));
        assert_eq!(events[0].result_hash.as_deref(), Some(result_hash.as_str()));
        assert!(!events[0].allowed);
        assert_eq!(events[0].latency_ms, 7);
    }

    #[test]
    fn test_arena_case_preview_is_capped_and_redaction_persists() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = ArenaStore::new(db.conn());
        store
            .upsert_arena_run("run-1", "coding_basic_v0", "planned", None, None, "{}")
            .unwrap();

        let long_input = "x".repeat(1400);
        store
            .insert_arena_case_with_redaction(
                "case-1",
                "run-1",
                "large-input",
                &long_input,
                Some("expected"),
                "{}",
                Some("redacted"),
            )
            .unwrap();

        let cases = store.list_arena_cases("run-1").unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].input_hash, Some(hash_input(&long_input)));
        assert!(cases[0].input_preview.as_ref().unwrap().chars().count() <= 1003);
        assert_eq!(cases[0].redaction_status, "redacted");
        assert_eq!(cases[0].expected_output_hash, Some(hash_input("expected")));
    }

    #[test]
    fn test_council_schema_migrations_apply() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());
        assert!(store.list_plans(None, 10).unwrap().is_empty());
    }

    #[test]
    fn test_council_plan_insert_get_list() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-1",
                "proj-1",
                &hash_input("debug ci log"),
                "debug ci log",
                "debugger",
                "routine",
                "low",
                "standard",
                "consensus",
                "planned",
                true,
                "dry_run",
                3,
                "[]",
                "{}",
            )
            .unwrap();

        let plan = store.get_plan("plan-1").unwrap().unwrap();
        assert_eq!(plan.plan_id, "plan-1");
        assert_eq!(plan.project_id, "proj-1");
        assert_eq!(plan.status, "planned");
        assert!(plan.dry_run);
        assert_eq!(plan.max_partners, 3);

        let plans = store.list_plans(Some("proj-1"), 10).unwrap();
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].plan_id, "plan-1");

        let all = store.list_plans(None, 10).unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn test_council_plan_status_update() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-2",
                "proj-2",
                "hash",
                "preview",
                "coder",
                "complex",
                "balanced",
                "standard",
                "consensus",
                "planned",
                true,
                "dry_run",
                2,
                "[]",
                "{}",
            )
            .unwrap();

        store.update_plan_status("plan-2", "running").unwrap();
        let plan = store.get_plan("plan-2").unwrap().unwrap();
        assert_eq!(plan.status, "running");
    }

    #[test]
    fn test_council_assignments_insert_list() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-3",
                "proj-3",
                "hash",
                "debug this",
                "debugger",
                "routine",
                "low",
                "standard",
                "consensus",
                "planned",
                true,
                "dry_run",
                2,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_assignment(
                "asgn-1",
                "plan-3",
                "debugger",
                "mock:mock-model",
                Some("mock"),
                Some("mock-model"),
                &hash_input("debug this"),
                "debug this",
                "{}",
                800,
                "planned",
                Some("best score"),
                "{}",
                "{}",
            )
            .unwrap();

        let assignments = store.list_assignments("plan-3").unwrap();
        assert_eq!(assignments.len(), 1);
        assert_eq!(assignments[0].assignment_id, "asgn-1");
        assert_eq!(assignments[0].status, "planned");
        assert!(assignments[0].job_id.is_none());
    }

    #[test]
    fn test_council_assignment_set_job_and_status() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-4",
                "proj-4",
                "hash",
                "preview",
                "coder",
                "routine",
                "low",
                "standard",
                "consensus",
                "planned",
                true,
                "dry_run",
                1,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_assignment(
                "asgn-2",
                "plan-4",
                "coder",
                "mock:mock-model",
                None,
                None,
                "hash",
                "preview",
                "{}",
                800,
                "planned",
                None,
                "{}",
                "{}",
            )
            .unwrap();

        store.set_assignment_job("asgn-2", "job-99").unwrap();
        store.update_assignment_status("asgn-2", "running").unwrap();

        let assignments = store.list_assignments("plan-4").unwrap();
        assert_eq!(assignments[0].job_id.as_deref(), Some("job-99"));
        assert_eq!(assignments[0].status, "running");
    }

    #[test]
    fn test_council_outputs_insert_list() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-5",
                "proj-5",
                "hash",
                "preview",
                "coder",
                "routine",
                "low",
                "standard",
                "consensus",
                "running",
                false,
                "execute",
                1,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_assignment(
                "asgn-5",
                "plan-5",
                "coder",
                "mock:mock-model",
                None,
                None,
                "hash",
                "preview",
                "{}",
                800,
                "done",
                None,
                "{}",
                "{}",
            )
            .unwrap();
        store
            .insert_output(
                "out-1",
                "asgn-5",
                "plan-5",
                "mock:mock-model",
                Some("job-5"),
                "done",
                Some(&hash_input("answer")),
                Some("answer preview"),
                Some(0.9),
                "[]",
                "{}",
            )
            .unwrap();

        let outputs = store.list_outputs("plan-5").unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].output_id, "out-1");
        assert_eq!(outputs[0].status, "done");
        assert!(outputs[0].confidence.is_some());

        let by_asgn = store.get_output_by_assignment("asgn-5").unwrap();
        assert!(by_asgn.is_some());
    }

    #[test]
    fn test_tool_invocation_store_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = ToolInvocationStore::new(db.conn());

        store
            .insert_invocation(
                "inv-1",
                "proj-1",
                "project.read_file_excerpt",
                "cli.tools.run",
                "done",
                Some("hash-1"),
                Some("out-hash"),
                Some("ok"),
                "allowed",
                12,
                "{}",
            )
            .unwrap();

        let rows = store.list_recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].invocation_id, "inv-1");
        assert_eq!(rows[0].project_id, "proj-1");
        assert_eq!(rows[0].caller, "cli.tools.run");
        assert_eq!(rows[0].policy_decision, "allowed");
        assert_eq!(rows[0].status, "done");
        assert_eq!(rows[0].tool_id, "project.read_file_excerpt");
    }

    #[test]
    fn test_tool_invocation_store_plan_filter() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let invocations = ToolInvocationStore::new(db.conn());

        invocations
            .insert_invocation(
                "inv-a",
                "proj-a",
                "git.diff_summary",
                "council",
                "done",
                None,
                None,
                None,
                "allowed",
                1,
                "{}",
            )
            .unwrap();
        invocations
            .insert_invocation(
                "inv-b",
                "proj-b",
                "project.list_files",
                "council",
                "done",
                None,
                None,
                None,
                "allowed",
                1,
                "{}",
            )
            .unwrap();

        let rows_a = invocations.list_by_project("proj-a", 10).unwrap();
        assert_eq!(rows_a.len(), 1);
        assert_eq!(rows_a[0].invocation_id, "inv-a");
    }

    #[test]
    fn test_cli_engine_invocation_store_insert_list_get() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineInvocationStore::new(db.conn());

        store
            .insert_cli_engine_invocation(
                "cli-inv-1",
                "gemini_cli",
                "gemini_cli",
                "ok",
                Some("in-hash"),
                Some("out-hash"),
                Some("ok output"),
                Some(""),
                10,
                Some(0),
                "{}",
            )
            .unwrap();

        let list = store.list_cli_engine_invocations(None, 10).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].engine_id, "gemini_cli");
        assert_eq!(list[0].status, "ok");

        let one = store
            .get_cli_engine_invocation("cli-inv-1")
            .unwrap()
            .unwrap();
        assert_eq!(one.invocation_id, "cli-inv-1");
        assert_eq!(one.exit_code, Some(0));
    }

    #[test]
    fn test_cli_engine_invocation_store_timeout_and_error_rows() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineInvocationStore::new(db.conn());

        store
            .insert_cli_engine_invocation(
                "cli-inv-timeout",
                "opencode_cli",
                "opencode_cli",
                "timeout",
                Some("in-1"),
                None,
                None,
                Some("timed out"),
                2000,
                None,
                "{}",
            )
            .unwrap();
        store
            .insert_cli_engine_invocation(
                "cli-inv-error",
                "opencode_cli",
                "opencode_cli",
                "error",
                Some("in-2"),
                None,
                Some("partial"),
                Some("stderr data"),
                100,
                Some(2),
                "{}",
            )
            .unwrap();

        let rows = store
            .list_cli_engine_invocations(Some("opencode_cli"), 10)
            .unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|row| row.status == "timeout"));
        assert!(rows.iter().any(|row| row.status == "error"));
    }

    #[test]
    fn test_cli_engine_invocation_previews_are_capped_and_no_prompt_stored() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineInvocationStore::new(db.conn());

        let long_preview = "x".repeat(500);
        store
            .insert_cli_engine_invocation(
                "cli-inv-cap",
                "aider_cli",
                "aider_cli",
                "error",
                Some("prompt-hash-only"),
                Some("output-hash"),
                Some(&long_preview),
                Some(&long_preview),
                55,
                Some(1),
                "{}",
            )
            .unwrap();

        let row = store
            .get_cli_engine_invocation("cli-inv-cap")
            .unwrap()
            .unwrap();
        assert_eq!(row.output_preview.as_deref().unwrap_or_default().len(), 256);
        assert_eq!(row.stderr_preview.as_deref().unwrap_or_default().len(), 256);
        assert_eq!(row.input_hash.as_deref(), Some("prompt-hash-only"));
        assert!(!row.metadata_json.contains("prompt"));
    }

    #[test]
    fn test_cli_engine_validation_store_insert_latest_and_list() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineValidationStore::new(db.conn());

        store
            .insert_cli_engine_validation(
                "val-1",
                "gemini_cli",
                "probe_only",
                true,
                Some("1.2.3"),
                "ok",
                "not_run",
                "not_run",
                12,
                "{}",
            )
            .unwrap();
        store
            .insert_cli_engine_validation(
                "val-2",
                "gemini_cli",
                "prompt_validated",
                true,
                Some("1.2.4"),
                "ok",
                "ok",
                "not_run",
                20,
                "{}",
            )
            .unwrap();

        let latest = store
            .latest_cli_engine_validation("gemini_cli")
            .unwrap()
            .unwrap();
        assert_eq!(latest.validation_id, "val-2");
        assert_eq!(latest.validation_level, "prompt_validated");

        let rows = store.list_cli_engine_validations(10).unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn test_cli_engine_validation_store_limit_is_clamped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineValidationStore::new(db.conn());

        for idx in 0..3 {
            store
                .insert_cli_engine_validation(
                    &format!("val-{}", idx),
                    "opencode_cli",
                    "probe_only",
                    true,
                    None,
                    "ok",
                    "not_run",
                    "not_run",
                    idx,
                    "{}",
                )
                .unwrap();
        }

        let one = store.list_cli_engine_validations(0).unwrap();
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn test_cli_engine_validation_store_does_not_persist_raw_prompt_or_output() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CliEngineValidationStore::new(db.conn());
        let secret_literal = "SECRET_PROMPT_LITERAL";

        store
            .insert_cli_engine_validation(
                "val-safe",
                "aider_cli",
                "failed",
                true,
                Some("0.1.0"),
                "ok",
                "failed",
                "not_run",
                99,
                "{}",
            )
            .unwrap();

        let row = store
            .latest_cli_engine_validation("aider_cli")
            .unwrap()
            .unwrap();
        assert!(!row.metadata_json.contains(secret_literal));
        assert!(!row.validation_level.contains(secret_literal));
        assert!(!row.probe_status.contains(secret_literal));
        assert!(!row.prompt_status.contains(secret_literal));
        assert!(!row.mutation_guard_status.contains(secret_literal));
    }

    #[test]
    fn test_council_output_idempotent_upsert() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-6",
                "proj-6",
                "hash",
                "preview",
                "coder",
                "routine",
                "low",
                "standard",
                "consensus",
                "running",
                false,
                "execute",
                1,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_assignment(
                "asgn-6",
                "plan-6",
                "coder",
                "mock:mock-model",
                None,
                None,
                "hash",
                "preview",
                "{}",
                800,
                "done",
                None,
                "{}",
                "{}",
            )
            .unwrap();

        store
            .insert_output(
                "out-2",
                "asgn-6",
                "plan-6",
                "mock:mock-model",
                None,
                "done",
                None,
                None,
                None,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_output(
                "out-2",
                "asgn-6",
                "plan-6",
                "mock:mock-model",
                None,
                "done",
                None,
                Some("updated"),
                None,
                "[]",
                "{}",
            )
            .unwrap();

        let outputs = store.list_outputs("plan-6").unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(outputs[0].output_preview.as_deref(), Some("updated"));
    }

    #[test]
    fn test_council_synthesis_insert_latest() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        store
            .insert_plan(
                "plan-7",
                "proj-7",
                "hash",
                "preview",
                "coder",
                "complex",
                "balanced",
                "standard",
                "consensus",
                "done",
                false,
                "execute",
                2,
                "[]",
                "{}",
            )
            .unwrap();
        store
            .insert_synthesis(
                "syn-1",
                "plan-7",
                "consensus",
                "done",
                Some("The answer is 42"),
                "[]",
                None,
                Some(0.95),
                "[]",
                "[\"mock:mock-model\"]",
                false,
                Some("compact output"),
                "{}",
            )
            .unwrap();

        let syn = store.latest_synthesis("plan-7").unwrap().unwrap();
        assert_eq!(syn.synthesis_id, "syn-1");
        assert_eq!(syn.status, "done");
        assert!(!syn.needs_frontier);
        assert_eq!(syn.confidence, Some(0.95));

        assert!(store.latest_synthesis("nonexistent").unwrap().is_none());
    }

    #[test]
    fn test_council_preview_capped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        let long_task = "x".repeat(500);
        store
            .insert_plan(
                "plan-8",
                "proj-8",
                "hash",
                &long_task,
                "coder",
                "routine",
                "low",
                "standard",
                "consensus",
                "planned",
                true,
                "dry_run",
                1,
                "[]",
                "{}",
            )
            .unwrap();

        let plan = store.get_plan("plan-8").unwrap().unwrap();
        assert!(plan.task_preview.chars().count() <= 201);
    }

    #[test]
    fn test_council_list_limit_clamped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = CouncilStore::new(db.conn());

        for i in 0..5 {
            store
                .insert_plan(
                    &format!("plan-lim-{i}"),
                    "proj-lim",
                    "hash",
                    "preview",
                    "coder",
                    "routine",
                    "low",
                    "standard",
                    "consensus",
                    "planned",
                    true,
                    "dry_run",
                    1,
                    "[]",
                    "{}",
                )
                .unwrap();
        }

        let plans = store.list_plans(Some("proj-lim"), 200).unwrap();
        assert_eq!(plans.len(), 5);
    }

    #[test]
    fn test_mixed_mode_plan_insert_get() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-1",
                "proj-a",
                "matchmaker_preview",
                "req-hash-1",
                "short preview",
                "task-hash-1",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let row = store.get_mixed_mode_plan("mmp-1").unwrap().unwrap();
        assert_eq!(row.plan_id, "mmp-1");
        assert_eq!(row.project_id, "proj-a");
        assert_eq!(row.status, mixed_mode_status::PLANNED);
        assert_eq!(row.source, "matchmaker_preview");
        assert_eq!(row.task_summary_preview, "short preview");
        assert_eq!(row.task_summary_hash, "task-hash-1");
    }

    #[test]
    fn test_mixed_mode_plan_list() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        for i in 0..3 {
            store
                .insert_mixed_mode_plan(
                    &format!("mmp-list-{i}"),
                    "proj-list",
                    "matchmaker_preview",
                    &format!("hash-{i}"),
                    "preview",
                    &format!("thash-{i}"),
                    "mixed",
                    "standard",
                    "specialist_split",
                    "[]",
                    "[]",
                    "[]",
                    "[]",
                )
                .unwrap();
        }

        let plans = store.list_mixed_mode_plans("proj-list", 10).unwrap();
        assert_eq!(plans.len(), 3);

        let other = store.list_mixed_mode_plans("other-proj", 10).unwrap();
        assert!(other.is_empty());
    }

    #[test]
    fn test_mixed_mode_plan_status_update() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-status",
                "proj-s",
                "matchmaker_preview",
                "rh",
                "preview",
                "th",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        store
            .update_mixed_mode_plan_status("mmp-status", mixed_mode_status::RUNNING)
            .unwrap();
        let row = store.get_mixed_mode_plan("mmp-status").unwrap().unwrap();
        assert_eq!(row.status, mixed_mode_status::RUNNING);
    }

    #[test]
    fn test_mixed_mode_plan_cancel() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-cancel",
                "proj-c",
                "matchmaker_preview",
                "rh",
                "preview",
                "th",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let cancelled = store.cancel_mixed_mode_plan("mmp-cancel").unwrap();
        assert!(cancelled);

        let row = store.get_mixed_mode_plan("mmp-cancel").unwrap().unwrap();
        assert_eq!(row.status, mixed_mode_status::CANCELLED);

        let again = store.cancel_mixed_mode_plan("mmp-cancel").unwrap();
        assert!(!again);
    }

    #[test]
    fn test_mixed_mode_plan_no_raw_secret_in_row() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        let secret = "SECRET_SHOULD_NOT_APPEAR";
        let preview = "task involves refactoring";

        store
            .insert_mixed_mode_plan(
                "mmp-sec",
                "proj-sec",
                "matchmaker_preview",
                "rh",
                preview,
                "safe-hash",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let row = store.get_mixed_mode_plan("mmp-sec").unwrap().unwrap();
        assert!(!row.task_summary_preview.contains(secret));
        assert!(!row.task_summary_hash.contains(secret));
    }

    #[test]
    fn test_mixed_mode_plan_list_limit_clamped() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        for i in 0..5 {
            store
                .insert_mixed_mode_plan(
                    &format!("mmp-lim-{i}"),
                    "proj-lim2",
                    "matchmaker_preview",
                    &format!("h{i}"),
                    "preview",
                    &format!("th{i}"),
                    "mixed",
                    "standard",
                    "specialist_split",
                    "[]",
                    "[]",
                    "[]",
                    "[]",
                )
                .unwrap();
        }

        let plans = store.list_mixed_mode_plans("proj-lim2", 200).unwrap();
        assert_eq!(plans.len(), 5);
    }

    #[test]
    fn test_mixed_mode_plan_preview_capped_and_redacted() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        let preview = format!(
            "SECRET_SHOULD_NOT_APPEAR sk-test ghp_test AIzaTest {}",
            "x".repeat(200)
        );

        store
            .insert_mixed_mode_plan(
                "mmp-cap",
                "proj-cap",
                "matchmaker_preview",
                "rh",
                &preview,
                "task-hash-cap",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let row = store.get_mixed_mode_plan("mmp-cap").unwrap().unwrap();
        assert!(row.task_summary_preview.len() <= 120);
        assert!(
            !row.task_summary_preview
                .contains("SECRET_SHOULD_NOT_APPEAR")
        );
        assert!(!row.task_summary_preview.contains("sk-test"));
        assert!(!row.task_summary_preview.contains("ghp_test"));
        assert!(!row.task_summary_preview.contains("AIzaTest"));
    }

    #[test]
    fn test_mixed_mode_plan_hash_required_and_no_raw_task_column() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-hash",
                "proj-hash",
                "matchmaker_preview",
                "rh",
                "preview",
                "task-hash-value",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let row = store.get_mixed_mode_plan("mmp-hash").unwrap().unwrap();
        assert!(!row.task_summary_hash.is_empty());

        let columns = db.table_columns("mixed_mode_plans").unwrap();
        assert!(!columns.iter().any(|name| name == "task_summary"));
    }

    #[test]
    fn test_mixed_mode_plan_json_fields_are_valid_arrays() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-json",
                "proj-json",
                "matchmaker_preview",
                "rh",
                "preview",
                "hash-json",
                "mixed",
                "standard",
                "specialist_split",
                r#"[{"partner_id":"p1"}]"#,
                r#"[{"partner_id":"p2"}]"#,
                r#"[{"step":1,"description":"do work"}]"#,
                r#"["warning"]"#,
            )
            .unwrap();

        store
            .update_mixed_mode_plan_child_jobs("mmp-json", r#"["job-1"]"#)
            .unwrap();

        let row = store.get_mixed_mode_plan("mmp-json").unwrap().unwrap();
        assert!(serde_json::from_str::<serde_json::Value>(&row.selected_partners_json).is_ok());
        assert!(serde_json::from_str::<serde_json::Value>(&row.rejected_partners_json).is_ok());
        assert!(serde_json::from_str::<serde_json::Value>(&row.execution_plan_json).is_ok());
        assert!(serde_json::from_str::<serde_json::Value>(&row.warnings_json).is_ok());
        assert!(serde_json::from_str::<serde_json::Value>(&row.child_job_ids_json).is_ok());
    }

    #[test]
    fn test_mixed_mode_plan_invalid_json_rejected() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        let result = store.insert_mixed_mode_plan(
            "mmp-bad-json",
            "proj-bad-json",
            "matchmaker_preview",
            "rh",
            "preview",
            "hash-bad-json",
            "mixed",
            "standard",
            "specialist_split",
            "not-json",
            "[]",
            "[]",
            "[]",
        );

        assert!(matches!(result, Err(rusqlite::Error::InvalidQuery)));
    }

    #[test]
    fn test_mixed_mode_plan_invalid_status_rejected() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = MixedModePlanStore::new(db.conn());

        store
            .insert_mixed_mode_plan(
                "mmp-inv",
                "proj-inv",
                "matchmaker_preview",
                "rh",
                "preview",
                "hash-inv",
                "mixed",
                "standard",
                "specialist_split",
                "[]",
                "[]",
                "[]",
                "[]",
            )
            .unwrap();

        let result = store.update_mixed_mode_plan_status("mmp-inv", "invalid_status");
        assert!(matches!(result, Err(rusqlite::Error::InvalidQuery)));

        let row = store.get_mixed_mode_plan("mmp-inv").unwrap().unwrap();
        assert_eq!(row.status, mixed_mode_status::PLANNED);
    }

    #[test]
    fn test_count_dynamic_tool_snapshots_empty() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let count = db.count_dynamic_tool_snapshots().unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_count_dynamic_tool_snapshots_after_insert() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        db.insert_dynamic_tool_invocation(
            "inv-1",
            "tool-1",
            "success",
            "mcp",
            Some("hash1"),
            Some("preview1"),
            Some("hash1"),
            Some("summary1"),
            Some(100),
            Some(50),
            Some(100),
            false,
            None,
            Some("{\"compact\":true}"),
            Some(1000),
            Some(500),
            Some("snapshot"),
            Some("stable"),
            None,
            Some("cortex://compact/tool-result/inv-1"),
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        let count = db.count_dynamic_tool_snapshots().unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_prune_dynamic_tool_snapshots_keeps_retention() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        // Insert 5 snapshots
        for i in 0..5 {
            db.insert_dynamic_tool_invocation(
                &format!("inv-{}", i),
                "tool-1",
                "success",
                "mcp",
                Some(&format!("hash{}", i)),
                Some(&format!("preview{}", i)),
                Some(&format!("hash{}", i)),
                Some(&format!("summary{}", i)),
                Some(100),
                Some(50),
                Some(100),
                false,
                None,
                Some("{\"compact\":true}"),
                Some(1000),
                Some(500),
                Some("snapshot"),
                Some("stable"),
                None,
                Some(&format!("cortex://compact/tool-result/inv-{}", i)),
                &chrono::Utc::now().to_rfc3339(),
            )
            .unwrap();
        }

        let initial_count = db.count_dynamic_tool_snapshots().unwrap();
        assert_eq!(initial_count, 5);

        // Prune to keep only 3
        db.prune_dynamic_tool_snapshots(3).unwrap();

        let final_count = db.count_dynamic_tool_snapshots().unwrap();
        assert_eq!(final_count, 3);
    }

    #[test]
    fn test_dynamic_tool_snapshot_storage_summary() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        db.insert_dynamic_tool_invocation(
            "inv-1",
            "tool-1",
            "success",
            "mcp",
            Some("hash1"),
            Some("preview1"),
            Some("hash1"),
            Some("summary1"),
            Some(100),
            Some(50),
            Some(100),
            false,
            None,
            Some("{\"compact\":true}"),
            Some(2000),
            Some(1500),
            Some("snapshot"),
            Some("stable"),
            None,
            Some("cortex://compact/tool-result/inv-1"),
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        let summary = db.dynamic_tool_snapshot_storage_summary().unwrap();
        assert_eq!(summary.total_snapshots, 1);
        assert_eq!(summary.retained_limit, 150); // default
        assert_eq!(summary.total_source_bytes, 2000);
        assert_eq!(summary.total_response_bytes, 1500);
        assert!(summary.total_compact_json_bytes > 0);
        assert!(summary.oldest_created_at.is_some());
        assert!(summary.newest_created_at.is_some());
    }

    #[test]
    fn test_prune_zero_retention_no_op() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        db.insert_dynamic_tool_invocation(
            "inv-1",
            "tool-1",
            "success",
            "mcp",
            Some("hash1"),
            Some("preview1"),
            Some("hash1"),
            Some("summary1"),
            Some(100),
            Some(50),
            Some(100),
            false,
            None,
            Some("{\"compact\":true}"),
            Some(1000),
            Some(500),
            Some("snapshot"),
            Some("stable"),
            None,
            Some("cortex://compact/tool-result/inv-1"),
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        // Prune with 0 should be no-op
        let deleted = db.prune_dynamic_tool_snapshots(0).unwrap();
        assert_eq!(deleted, 0);

        let count = db.count_dynamic_tool_snapshots().unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn test_prune_does_not_delete_non_snapshot_rows() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        // Insert a row without compact_result_json (non-snapshot)
        db.insert_dynamic_tool_invocation(
            "inv-1",
            "tool-1",
            "success",
            "mcp",
            Some("hash1"),
            Some("preview1"),
            Some("hash1"),
            Some("summary1"),
            Some(100),
            Some(50),
            Some(100),
            false,
            None,
            None, // no compact_result_json
            None,
            None,
            None,
            None,
            None,
            None,
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        // Prune all snapshots
        db.prune_dynamic_tool_snapshots(0).unwrap();

        // The non-snapshot row should still be there
        let invocation = db.get_dynamic_tool_invocation("inv-1").unwrap();
        assert!(invocation.is_some());
    }

    #[test]
    fn test_list_dynamic_tool_snapshots_empty() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let rows = db.list_dynamic_tool_snapshots(20).unwrap();
        assert!(rows.is_empty());
    }

    #[test]
    fn test_list_dynamic_tool_snapshots_filters_non_compact() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        // Insert one snapshot and one non-snapshot invocation
        db.insert_dynamic_tool_invocation(
            "snap-1",
            "tool-a",
            "success",
            "mcp",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
            Some("{\"compact\":true}"),
            Some(1000),
            Some(500),
            Some("snapshot"),
            None,
            None,
            Some("cortex://compact/tool-result/snap-1"),
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        db.insert_dynamic_tool_invocation(
            "live-1",
            "tool-b",
            "success",
            "mcp",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
            None, // no compact_result_json
            None,
            None,
            None,
            None,
            None,
            None,
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        let rows = db.list_dynamic_tool_snapshots(20).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].invocation_id, "snap-1");
    }

    #[test]
    fn test_list_dynamic_tool_snapshots_limit_cap() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        for i in 0..5 {
            db.insert_dynamic_tool_invocation(
                &format!("snap-{}", i),
                "tool-a",
                "success",
                "mcp",
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                false,
                None,
                Some("{\"compact\":true}"),
                Some(1000),
                Some(500),
                Some("snapshot"),
                None,
                None,
                Some(&format!("cortex://compact/tool-result/snap-{}", i)),
                &chrono::Utc::now().to_rfc3339(),
            )
            .unwrap();
        }

        let rows = db.list_dynamic_tool_snapshots(2).unwrap();
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn test_get_dynamic_tool_snapshot_known_id() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        db.insert_dynamic_tool_invocation(
            "snap-known",
            "tool-a",
            "success",
            "mcp",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
            Some("{\"compact\":true}"),
            Some(1000),
            Some(500),
            Some("snapshot"),
            None,
            None,
            Some("cortex://compact/tool-result/snap-known"),
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        let row = db.get_dynamic_tool_snapshot("snap-known").unwrap();
        assert!(row.is_some());
        let row = row.unwrap();
        assert_eq!(row.invocation_id, "snap-known");
        assert!(row.compact_result_json.is_some());
        assert_eq!(row.resource_mode.as_deref(), Some("snapshot"));
    }

    #[test]
    fn test_get_dynamic_tool_snapshot_unknown_id() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let row = db.get_dynamic_tool_snapshot("does-not-exist").unwrap();
        assert!(row.is_none());
    }

    #[test]
    fn test_get_dynamic_tool_snapshot_excludes_non_compact() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        // Insert invocation without compact_result_json
        db.insert_dynamic_tool_invocation(
            "live-only",
            "tool-a",
            "success",
            "mcp",
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            None,
            None, // no compact_result_json
            None,
            None,
            None,
            None,
            None,
            None,
            &chrono::Utc::now().to_rfc3339(),
        )
        .unwrap();

        let row = db.get_dynamic_tool_snapshot("live-only").unwrap();
        assert!(row.is_none());
    }

    #[test]
    fn test_write_audit_insert_list_and_get_event() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let record = WriteAuditEventRecord {
            event_id: "audit-1".to_string(),
            plan_id: "plan-1".to_string(),
            execution_id: Some("execution-1".to_string()),
            approval_token_id: None,
            event_kind: "fixture_decision_preview".to_string(),
            event_scope: "preview".to_string(),
            redacted_summary: "fixture-only executor decision preview recorded".to_string(),
            detail_hash: hash_input("audit-1"),
            repo_context_hash: Some(hash_input("repo-context-1")),
            production_allowed: false,
            fixture_only: true,
            created_at: chrono::Utc::now().to_rfc3339(),
        };

        db.insert_write_audit_event(&record).unwrap();

        let rows = db.list_write_audit_events(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].event_id, "audit-1");
        assert_eq!(rows[0].event_scope, "preview");
        assert!(!rows[0].redacted_summary.contains("sk-"));

        let row = db.get_write_audit_event("audit-1").unwrap().unwrap();
        assert_eq!(row.event_kind, "fixture_decision_preview");
        assert!(!row.production_allowed);
        assert!(row.fixture_only);
    }

    #[test]
    fn test_write_audit_summary_reports_scope_counts_and_retention() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        for (event_id, event_kind, event_scope) in [
            ("audit-preview", "fixture_decision_preview", "preview"),
            ("audit-fixture", "fixture_apply", "fixture"),
        ] {
            db.insert_write_audit_event(&WriteAuditEventRecord {
                event_id: event_id.to_string(),
                plan_id: "plan-1".to_string(),
                execution_id: Some("execution-1".to_string()),
                approval_token_id: None,
                event_kind: event_kind.to_string(),
                event_scope: event_scope.to_string(),
                redacted_summary: format!("{event_kind} recorded"),
                detail_hash: hash_input(event_id),
                repo_context_hash: Some(hash_input("repo-context-1")),
                production_allowed: false,
                fixture_only: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
        }

        let summary = db.write_audit_summary().unwrap();
        assert_eq!(summary.total_events, 2);
        assert_eq!(summary.preview_event_count, 1);
        assert_eq!(summary.fixture_event_count, 1);
        assert_eq!(summary.retained_limit, 500);
        assert!(!summary.production_event_insert_available);
    }

    #[test]
    fn test_write_audit_prune_respects_retention() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        for index in 0..5 {
            db.insert_write_audit_event(&WriteAuditEventRecord {
                event_id: format!("audit-{index}"),
                plan_id: "plan-1".to_string(),
                execution_id: Some(format!("execution-{index}")),
                approval_token_id: None,
                event_kind: "fixture_apply".to_string(),
                event_scope: "fixture".to_string(),
                redacted_summary: "fixture apply recorded".to_string(),
                detail_hash: hash_input(&format!("audit-{index}")),
                repo_context_hash: Some(hash_input("repo-context-1")),
                production_allowed: false,
                fixture_only: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
        }

        db.prune_write_audit_events(3).unwrap();
        let rows = db.list_write_audit_events(10).unwrap();
        assert_eq!(rows.len(), 3);
    }
}
