use cortex_core::valve::{hash_input, ContextFitter};

use crate::db::{Database, JobStore, ResultStore};

pub struct WorkerRuntime;

impl WorkerRuntime {
    pub fn recover_pending(db: &Database) -> usize {
        let store = JobStore::new(db.conn());
        let mut recovered = 0usize;

        if let Ok(queued) = store.list_jobs(Some("queued"), 100) {
            for job in &queued {
                let _ = store.update_job_state(&job.job_id, "running");
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Job recovered from previous session",
                    None,
                );
                recovered += 1;
            }
        }

        if let Ok(running) = store.list_jobs(Some("running"), 100) {
            for job in &running {
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Running job recovered from previous session",
                    None,
                );
                recovered += 1;
            }
        }

        recovered
    }

    pub fn process_pending(db: &Database) {
        let store = JobStore::new(db.conn());

        if let Ok(running) = store.list_jobs(Some("running"), 100) {
            for job in &running {
                Self::complete_mock(db, &job.job_id, &job.tool_id, &job.metadata);
            }
        }

        if let Ok(queued) = store.list_jobs(Some("queued"), 100) {
            for job in &queued {
                let _ = store.update_job_state(&job.job_id, "running");
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Recovered queued job",
                    None,
                );
                Self::complete_mock(db, &job.job_id, &job.tool_id, &job.metadata);
            }
        }
    }

    pub fn complete_single(db: &Database, job_id: &str, tool_id: &str, metadata: &Option<String>) {
        Self::complete_mock(db, job_id, tool_id, metadata);
    }

    fn complete_mock(db: &Database, job_id: &str, tool_id: &str, metadata: &Option<String>) {
        let store = JobStore::new(db.conn());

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
    }
}
