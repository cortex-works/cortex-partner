use std::path::Path;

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
        self.conn.execute_batch(crate::schema::MIGRATIONS)
    }
}

pub struct JobStore<'a> {
    conn: &'a Connection,
}

impl<'a> JobStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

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

    pub fn set_job_result_id(&self, job_id: &str, result_id: &str) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "UPDATE jobs SET result_id = ?1, updated_at = datetime('now') WHERE job_id = ?2",
            params![result_id, job_id],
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
}

pub struct ResultStore<'a> {
    conn: &'a Connection,
}

impl<'a> ResultStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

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
}

pub struct RuntimeStore<'a> {
    conn: &'a Connection,
}

impl<'a> RuntimeStore<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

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
    ) -> Result<(), rusqlite::Error> {
        self.conn.execute(
            "INSERT INTO providers_runtime (provider_id, rpm_usage, rpd_usage, tpm_usage, tpd_usage,
             consecutive_failures, cooldown_until, last_429_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(provider_id) DO UPDATE SET
               rpm_usage = excluded.rpm_usage,
               rpd_usage = excluded.rpd_usage,
               tpm_usage = excluded.tpm_usage,
               tpd_usage = excluded.tpd_usage,
               consecutive_failures = excluded.consecutive_failures,
               cooldown_until = excluded.cooldown_until,
               last_429_at = excluded.last_429_at",
            params![
                provider_id,
                rpm_usage,
                rpd_usage,
                tpm_usage,
                tpd_usage,
                consecutive_failures,
                cooldown_until,
                last_429_at,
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
             consecutive_failures, cooldown_until, last_429_at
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
            })
        })?;

        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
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
}
