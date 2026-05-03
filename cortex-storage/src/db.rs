use std::path::Path;

use cortex_core::valve::ContextFitter;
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
        self.ensure_provider_runtime_columns()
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
}
