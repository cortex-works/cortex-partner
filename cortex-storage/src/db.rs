use std::path::Path;

use cortex_core::{
    types::PartnerScoreDimensions,
    valve::{ContextFitter, hash_input},
};
use rusqlite::{Connection, params};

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
        self.ensure_arena_tool_event_columns()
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

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn test_db_open_and_migrate() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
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
                "groq_free:llama-3.1-8b-instant",
                "groq_free",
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
                "groq_free:llama-3.1-8b-instant",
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
                Some("groq_free"),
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
        assert_eq!(judgments[0].partner_id, "groq_free:llama-3.1-8b-instant");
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
}
