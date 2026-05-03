use cortex_core::{
    registry::ProviderRegistry,
    types::{ProviderId, ProviderRuntime, RuntimeObservedLimits},
    valve::{ContextFitter, hash_input},
};

use crate::db::{Database, JobStore, ResultStore, RuntimeStore};

#[derive(Debug, Default)]
pub struct WorkerRuntimeReport {
    pub recovered: usize,
    pub completed: usize,
    pub skipped: usize,
    pub failed: usize,
}

pub struct WorkerRuntime;

impl WorkerRuntime {
    pub fn process_pending(db: &Database) -> WorkerRuntimeReport {
        let mut report = WorkerRuntimeReport::default();
        let store = JobStore::new(db.conn());

        // Process running jobs first (from crashed session)
        if let Ok(running) = store.list_jobs(Some("running"), 100) {
            for job in &running {
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Running job recovered from previous session",
                    None,
                );
                if Self::complete_mock(db, &job.job_id, &job.tool_id, &job.metadata) {
                    report.completed += 1;
                } else {
                    report.skipped += 1;
                }
                report.recovered += 1;
            }
        }

        // Process queued jobs (recover -> running -> done)
        if let Ok(queued) = store.list_jobs(Some("queued"), 100) {
            for job in &queued {
                let _ = store.update_job_state(&job.job_id, "running");
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Queued job recovered from previous session",
                    None,
                );
                if Self::complete_mock(db, &job.job_id, &job.tool_id, &job.metadata) {
                    report.completed += 1;
                } else {
                    report.skipped += 1;
                }
                report.recovered += 1;
            }
        }

        report
    }

    pub fn complete_single(
        db: &Database,
        job_id: &str,
        tool_id: &str,
        metadata: &Option<String>,
    ) -> bool {
        Self::complete_mock(db, job_id, tool_id, metadata)
    }

    fn complete_mock(
        db: &Database,
        job_id: &str,
        tool_id: &str,
        metadata: &Option<String>,
    ) -> bool {
        let store = JobStore::new(db.conn());

        // Check if job is already terminal
        if let Ok(Some(job)) = store.get_job(job_id) {
            if job.state == "done" || job.state == "failed" || job.state == "cancelled" {
                return false;
            }
            // Check if already has a result
            if job.result_id.is_some() {
                return false;
            }
        }

        let input_preview = metadata
            .as_deref()
            .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
            .and_then(|v| v.get("input").cloned())
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_else(|| "(no input)".to_string());

        let compact_input = ContextFitter::compact_result(&input_preview, 80);
        let input_hash = hash_input(&input_preview);

        let mock_text = format!(
            "Mock response for tool '{}' with input '{}' (hash: {})",
            tool_id, compact_input, input_hash,
        );

        let summary = ContextFitter::compact_result(&mock_text, 250);

        let _ = store.update_job_state(job_id, "done");
        let _ = store.update_job_compact_summary(job_id, &summary);
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            "done",
            &mock_text,
            None,
        );

        let result_id = uuid::Uuid::new_v4();
        let rstore = ResultStore::new(db.conn());
        let _ = rstore.insert_result(
            &result_id.to_string(),
            job_id,
            "OK",
            Some(&mock_text),
            "signal",
            Some(ContextFitter::estimate_tokens(&mock_text) as i64),
            "[]",
        );
        let _ = store.set_job_result_id(job_id, &result_id.to_string());

        true
    }
}

pub fn load_runtime_into_registry(db: &Database, registry: &mut ProviderRegistry) {
    let store = RuntimeStore::new(db.conn());
    if let Ok(rows) = store.get_provider_runtime_all() {
        for row in rows {
            let rt = ProviderRuntime {
                provider_id: ProviderId::new(&row.provider_id),
                observed: RuntimeObservedLimits {
                    rpm_usage: row.rpm_usage as u64,
                    rpd_usage: row.rpd_usage as u64,
                    tpm_usage: row.tpm_usage as u64,
                    tpd_usage: row.tpd_usage as u64,
                    consecutive_failures: row.consecutive_failures as u32,
                    cooldown_until: row.cooldown_until.and_then(|s| {
                        chrono::DateTime::parse_from_rfc3339(&s)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    last_429_at: row.last_429_at.and_then(|s| {
                        chrono::DateTime::parse_from_rfc3339(&s)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    last_reset: None,
                },
                user_override: None,
            };
            registry.load_runtime(vec![rt]);
        }
    }
}

pub fn persist_runtime_from_registry(db: &Database, registry: &ProviderRegistry) {
    let store = RuntimeStore::new(db.conn());
    for provider_id in registry.enabled_providers() {
        let pid = &provider_id.provider_id;
        if let Some(rt) = registry.get_runtime(pid) {
            let _ = store.upsert_provider_runtime(
                &pid.to_string(),
                rt.observed.rpm_usage as i64,
                rt.observed.rpd_usage as i64,
                rt.observed.tpm_usage as i64,
                rt.observed.tpd_usage as i64,
                rt.observed.consecutive_failures as i64,
                rt.observed
                    .cooldown_until
                    .map(|dt| dt.to_rfc3339())
                    .as_deref(),
                rt.observed.last_429_at.map(|dt| dt.to_rfc3339()).as_deref(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_process_pending_completes_queued_job() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        store
            .insert_job(
                "j1",
                "proj",
                "tool",
                "hash",
                "queued",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "test input"}).to_string()),
            )
            .unwrap();

        let report = WorkerRuntime::process_pending(&db);
        assert_eq!(report.recovered, 1, "should recover 1 queued job");
        assert_eq!(report.completed, 1, "should complete 1 job");
        assert_eq!(report.skipped, 0);

        let job = store.get_job("j1").unwrap().unwrap();
        assert_eq!(job.state, "done");
    }

    #[test]
    fn test_complete_mock_skips_done_job() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        store
            .insert_job(
                "j1", "proj", "tool", "hash", "done", "normal", None, None, None, None,
            )
            .unwrap();
        store.set_job_result_id("j1", "res-1").unwrap();

        let completed = WorkerRuntime::complete_single(&db, "j1", "tool", &None);
        assert!(!completed, "should not complete already-done job");
    }

    #[test]
    fn test_complete_mock_no_duplicate_result() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        store
            .insert_job(
                "j1",
                "proj",
                "tool",
                "hash",
                "queued",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "test"}).to_string()),
            )
            .unwrap();

        let first = WorkerRuntime::process_pending(&db);
        assert_eq!(first.completed, 1);

        // Second call should skip (already done with result)
        let second = WorkerRuntime::process_pending(&db);
        assert_eq!(second.completed, 0);
        assert_eq!(second.skipped, 0);
    }

    #[test]
    fn test_done_job_skipped_in_recovery() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        store
            .insert_job(
                "j1", "proj", "tool", "hash", "done", "normal", None, None, None, None,
            )
            .unwrap();
        store.set_job_result_id("j1", "res-1").unwrap();
        store
            .insert_job(
                "j2",
                "proj",
                "tool",
                "hash2",
                "queued",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "x"}).to_string()),
            )
            .unwrap();

        let report = WorkerRuntime::process_pending(&db);
        assert_eq!(report.recovered, 1); // only queued job
        assert_eq!(report.completed, 1);
        assert_eq!(report.skipped, 0);
    }
}
