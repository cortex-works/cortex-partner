use std::sync::Arc;

use cortex_adapters::{
    factory::AdapterFactoryError,
    mock::MockAdapter,
    registry::{AdapterRegistry, RegisteredAdapter},
    traits::{AdapterError, ModelAdapter},
};
use cortex_core::{
    execution::ProviderExecutionPolicy,
    limits::LimitOracle,
    registry::ProviderRegistry,
    routing::RouteBrain,
    types::{
        ModelId, ModelRequest, ModelResponse, ProviderId, ProviderRuntime, RoutePolicy,
        RuntimeObservedLimits,
    },
    valve::ContextFitter,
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

enum CompletionOutcome {
    Completed,
    Skipped,
    Failed,
}

struct SelectedAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    adapter: RegisteredAdapter,
}

impl WorkerRuntime {
    pub fn process_pending(db: &Database) -> WorkerRuntimeReport {
        let registry = ProviderRegistry::new();
        let policy = ProviderExecutionPolicy::default();
        Self::process_pending_with_limit_and_registry(db, 100, &registry, &policy)
            .unwrap_or_default()
    }

    pub fn process_pending_with_limit(db: &Database, limit: usize) -> WorkerRuntimeReport {
        let registry = ProviderRegistry::new();
        let policy = ProviderExecutionPolicy::default();
        Self::process_pending_with_limit_and_registry(db, limit, &registry, &policy)
            .unwrap_or_default()
    }

    pub fn process_pending_with_registry(
        db: &Database,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> Result<WorkerRuntimeReport, AdapterFactoryError> {
        Self::process_pending_with_limit_and_registry(db, 100, provider_registry, policy)
    }

    pub fn process_pending_with_limit_and_registry(
        db: &Database,
        limit: usize,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> Result<WorkerRuntimeReport, AdapterFactoryError> {
        let adapter_registry = AdapterRegistry::from_provider_registry(provider_registry, policy)?;
        Ok(Self::process_pending_with_limit_internal(
            db,
            limit,
            provider_registry,
            &adapter_registry,
            policy,
        ))
    }

    fn process_pending_with_limit_internal(
        db: &Database,
        limit: usize,
        provider_registry: &ProviderRegistry,
        adapter_registry: &AdapterRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> WorkerRuntimeReport {
        let mut report = WorkerRuntimeReport::default();
        let store = JobStore::new(db.conn());
        let mut remaining = limit.min(100);

        if remaining == 0 {
            return report;
        }

        if let Ok(running) = store.list_jobs(Some("running"), remaining) {
            for job in &running {
                if remaining == 0 {
                    break;
                }
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Running job recovered from previous session",
                    None,
                );
                match Self::complete_with_routing(
                    db,
                    &job.job_id,
                    provider_registry,
                    adapter_registry,
                    policy,
                    ModelRequest::default(),
                ) {
                    CompletionOutcome::Completed => report.completed += 1,
                    CompletionOutcome::Skipped => report.skipped += 1,
                    CompletionOutcome::Failed => report.failed += 1,
                }
                report.recovered += 1;
                remaining -= 1;
            }
        }

        if remaining == 0 {
            return report;
        }

        if let Ok(queued) = store.list_jobs(Some("queued"), remaining) {
            for job in &queued {
                if remaining == 0 {
                    break;
                }
                let _ = store.update_job_state(&job.job_id, "running");
                let _ = store.insert_job_event(
                    &uuid::Uuid::new_v4().to_string(),
                    &job.job_id,
                    "recovered",
                    "Queued job recovered from previous session",
                    None,
                );
                match Self::complete_with_routing(
                    db,
                    &job.job_id,
                    provider_registry,
                    adapter_registry,
                    policy,
                    ModelRequest::default(),
                ) {
                    CompletionOutcome::Completed => report.completed += 1,
                    CompletionOutcome::Skipped => report.skipped += 1,
                    CompletionOutcome::Failed => report.failed += 1,
                }
                report.recovered += 1;
                remaining -= 1;
            }
        }

        report
    }

    pub fn complete_single(
        db: &Database,
        job_id: &str,
        _tool_id: &str,
        _metadata: &Option<String>,
    ) -> bool {
        let registry = ProviderRegistry::new();
        let policy = ProviderExecutionPolicy::default();
        Self::complete_single_with_registry(db, job_id, &registry, &policy).unwrap_or(false)
    }

    pub fn complete_single_with_registry(
        db: &Database,
        job_id: &str,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> Result<bool, AdapterFactoryError> {
        let adapter_registry = AdapterRegistry::from_provider_registry(provider_registry, policy)?;
        Ok(matches!(
            Self::complete_with_routing(
                db,
                job_id,
                provider_registry,
                &adapter_registry,
                policy,
                ModelRequest::default(),
            ),
            CompletionOutcome::Completed
        ))
    }

    pub fn complete_with_adapter<A: ModelAdapter + ?Sized>(
        db: &Database,
        job_id: &str,
        adapter: &A,
        request: ModelRequest,
    ) -> Result<bool, AdapterError> {
        match Self::complete_with_adapter_internal(db, job_id, adapter, request)? {
            CompletionOutcome::Completed => Ok(true),
            CompletionOutcome::Skipped => Ok(false),
            CompletionOutcome::Failed => Ok(false),
        }
    }

    fn complete_with_adapter_internal<A: ModelAdapter + ?Sized>(
        db: &Database,
        job_id: &str,
        adapter: &A,
        mut request: ModelRequest,
    ) -> Result<CompletionOutcome, AdapterError> {
        let store = JobStore::new(db.conn());
        let rstore = ResultStore::new(db.conn());

        let job = store
            .get_job(job_id)
            .map_err(|err| AdapterError::ProviderError(err.to_string()))?
            .ok_or_else(|| AdapterError::ProviderError(format!("job not found: {}", job_id)))?;

        if Self::is_terminal_state(&job.state) {
            return Ok(CompletionOutcome::Skipped);
        }

        if let Some(existing) = rstore
            .get_result_by_job_id(job_id)
            .map_err(|err| AdapterError::ProviderError(err.to_string()))?
        {
            if job.result_id.as_deref() != Some(existing.result_id.as_str()) {
                let _ = store.set_job_result_id(job_id, &existing.result_id);
            }
            return Ok(CompletionOutcome::Skipped);
        }

        request.user = Self::job_input_text(job.metadata.as_deref());
        request.metadata = Some(Self::request_metadata(request.metadata, &job));
        request.system = Some(Self::request_system_prompt(request.system, &job.tool_id));

        let response = match Self::run_completion(adapter, request) {
            Ok(response) => response,
            Err(err) => {
                Self::mark_job_failed(&store, job_id, &err.to_string());
                return Err(err);
            }
        };

        let response_text = if response.text.trim().is_empty() {
            "OK".to_string()
        } else {
            response.text
        };
        let compact_output = ContextFitter::compact_result(&response_text, 800);
        let summary = ContextFitter::compact_result(&response_text, 250);
        let provider_chain = serde_json::json!([adapter.provider_id().to_string()]).to_string();
        let token_estimate = response
            .usage
            .as_ref()
            .and_then(|usage| usage.total_tokens)
            .unwrap_or_else(|| ContextFitter::estimate_tokens(&response_text));

        let _ = store.update_job_state(job_id, "done");
        let _ = store.update_job_compact_summary(job_id, &summary);
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            "done",
            &summary,
            None,
        );

        let result_id = uuid::Uuid::new_v4();
        let _ = rstore.insert_result(
            &result_id.to_string(),
            job_id,
            &compact_output,
            Some(&response_text),
            Self::output_mode(&response_text),
            Some(token_estimate as i64),
            &provider_chain,
        );
        let _ = store.set_job_result_id(job_id, &result_id.to_string());

        Ok(CompletionOutcome::Completed)
    }

    fn is_terminal_state(state: &str) -> bool {
        matches!(state, "done" | "failed" | "cancelled" | "expired")
    }

    fn complete_with_routing(
        db: &Database,
        job_id: &str,
        provider_registry: &ProviderRegistry,
        adapter_registry: &AdapterRegistry,
        policy: &ProviderExecutionPolicy,
        request: ModelRequest,
    ) -> CompletionOutcome {
        let Some(selected) = Self::select_adapter_for_job(
            db,
            job_id,
            provider_registry,
            adapter_registry,
            policy,
            &request,
        ) else {
            let store = JobStore::new(db.conn());
            Self::mark_job_failed(&store, job_id, "no usable adapter available");
            return CompletionOutcome::Failed;
        };

        let store = JobStore::new(db.conn());
        let _ = store.set_job_provider_model(
            job_id,
            selected.provider_id.0.as_str(),
            selected.model_id.0.as_str(),
        );

        match Self::complete_with_adapter_internal(db, job_id, selected.adapter.as_ref(), request) {
            Ok(outcome) => outcome,
            Err(_) => CompletionOutcome::Failed,
        }
    }

    fn select_adapter_for_job(
        db: &Database,
        job_id: &str,
        provider_registry: &ProviderRegistry,
        adapter_registry: &AdapterRegistry,
        policy: &ProviderExecutionPolicy,
        request: &ModelRequest,
    ) -> Option<SelectedAdapter> {
        let store = JobStore::new(db.conn());
        let job = store.get_job(job_id).ok().flatten()?;
        let input_text = Self::job_input_text(job.metadata.as_deref());
        let estimated_input_tokens = ContextFitter::estimate_tokens(&input_text);
        let estimated_output_tokens = request.max_output_tokens.unwrap_or(512);
        let route_policy = Self::route_policy_for_job(job.route_policy.as_deref());
        let oracle = LimitOracle::new();

        for candidate in RouteBrain::select_candidates(
            provider_registry,
            &oracle,
            estimated_input_tokens,
            estimated_output_tokens,
            &route_policy,
        ) {
            if let Ok(adapter) = adapter_registry.get(
                candidate.provider_id.0.as_str(),
                candidate.model_id.0.as_str(),
            ) {
                return Some(SelectedAdapter {
                    provider_id: candidate.provider_id,
                    model_id: candidate.model_id,
                    adapter,
                });
            }
        }

        if policy.allows_mock() {
            return Some(SelectedAdapter {
                provider_id: ProviderId::new("mock"),
                model_id: ModelId::new("mock-model"),
                adapter: Arc::new(MockAdapter::new("mock", "mock-model")),
            });
        }

        None
    }

    fn job_input_text(metadata: Option<&str>) -> String {
        metadata
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .and_then(|json| {
                json.get("input")
                    .and_then(|value| value.as_str())
                    .map(str::to_string)
            })
            .unwrap_or_else(|| "(no input)".to_string())
    }

    fn request_metadata(
        existing: Option<serde_json::Value>,
        job: &crate::db::JobRow,
    ) -> serde_json::Value {
        let mut metadata = existing
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        metadata.insert("job_id".to_string(), serde_json::json!(job.job_id));
        metadata.insert("project_id".to_string(), serde_json::json!(job.project_id));
        metadata.insert("tool_id".to_string(), serde_json::json!(job.tool_id));
        serde_json::Value::Object(metadata)
    }

    fn request_system_prompt(existing: Option<String>, tool_id: &str) -> String {
        let tool_line = format!("Worker tool: {tool_id}");
        match existing {
            Some(system) if system.trim().is_empty() => tool_line,
            Some(system) => format!("{system}\n\n{tool_line}"),
            None => tool_line,
        }
    }

    fn route_policy_for_job(route_policy: Option<&str>) -> RoutePolicy {
        match route_policy
            .unwrap_or("auto")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "free_first" => RoutePolicy::FreeFirst,
            "local_first" => RoutePolicy::LocalFirst,
            "privacy_first" => RoutePolicy::PrivacyFirst,
            "fastest" => RoutePolicy::Fastest,
            "manual_order" => RoutePolicy::ManualOrder,
            _ => RoutePolicy::Auto,
        }
    }

    fn mark_job_failed(store: &JobStore, job_id: &str, message: &str) {
        let summary = ContextFitter::compact_result(message, 250);
        let _ = store.update_job_state(job_id, "failed");
        let _ = store.update_job_compact_summary(job_id, &summary);
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            "failed",
            &summary,
            None,
        );
    }

    fn run_completion<A: ModelAdapter + ?Sized>(
        adapter: &A,
        request: ModelRequest,
    ) -> Result<ModelResponse, AdapterError> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| AdapterError::ProviderError(err.to_string()))?
            .block_on(adapter.complete(request))
    }

    fn output_mode(text: &str) -> &'static str {
        let upper = text.trim().to_uppercase();
        if matches!(upper.as_str(), "OK" | "NO_ISSUE" | "NEED_FRONTIER")
            || upper.starts_with("ERR:")
        {
            "signal"
        } else {
            "packet"
        }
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
    use std::collections::HashMap;

    use super::*;
    use cortex_adapters::mock::MockAdapter;
    use cortex_core::{
        execution::ProviderExecutionPolicy,
        types::{LimitConfig, ModelConfig, ModelId, ProviderClass, ProviderConfig, ProviderKind},
    };

    fn route_model(model_id: &str, kind: ProviderKind, class: ProviderClass) -> ModelConfig {
        ModelConfig {
            model_id: ModelId::new(model_id),
            kind,
            class,
            limits: LimitConfig {
                context_window: Some(65_536),
                max_output_tokens: Some(2_048),
                max_parallel: Some(1),
                ..Default::default()
            },
            supports_tools: false,
            tags: vec![],
            metadata: HashMap::new(),
        }
    }

    fn route_provider(
        provider_id: &str,
        model_id: &str,
        kind: ProviderKind,
        class: ProviderClass,
        base_url: Option<&str>,
        api_key_env: Option<&str>,
    ) -> ProviderConfig {
        ProviderConfig {
            provider_id: ProviderId::new(provider_id),
            kind: kind.clone(),
            class,
            display_name: provider_id.to_string(),
            base_url: base_url.map(str::to_string),
            api_key_env: api_key_env.map(str::to_string),
            models: vec![route_model(model_id, kind, class)],
            limits: LimitConfig {
                context_window: Some(65_536),
                max_output_tokens: Some(2_048),
                max_parallel: Some(1),
                ..Default::default()
            },
            privacy_tags: vec![],
            enabled: true,
            user_configurable: true,
            metadata: HashMap::new(),
        }
    }

    fn route_registry(providers: Vec<ProviderConfig>) -> ProviderRegistry {
        let mut registry = ProviderRegistry::new();
        registry.load_configs(providers);
        registry
    }

    fn insert_route_job(store: &JobStore, job_id: &str, route_policy: Option<&str>) {
        store
            .insert_job(
                job_id,
                "proj",
                "worker.answer_simple",
                "hash",
                "queued",
                "normal",
                None,
                None,
                route_policy,
                Some(&serde_json::json!({"input": "route test input"}).to_string()),
            )
            .unwrap();
    }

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
    fn test_complete_with_adapter_stores_response_text() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        store
            .insert_job(
                "j1",
                "proj",
                "worker.answer_simple",
                "hash",
                "queued",
                "normal",
                None,
                None,
                None,
                Some(&serde_json::json!({"input": "what changed?"}).to_string()),
            )
            .unwrap();

        let adapter =
            MockAdapter::new("mock-provider", "mock-model").with_response("adapter says hello");
        let completed =
            WorkerRuntime::complete_with_adapter(&db, "j1", &adapter, ModelRequest::default())
                .unwrap();
        assert!(completed);

        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        assert_eq!(result.compact_output, "adapter says hello");
        assert_eq!(result.full_output.as_deref(), Some("adapter says hello"));
        assert_eq!(result.token_estimate, Some(30));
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
        assert_eq!(report.recovered, 1);
        assert_eq!(report.completed, 1);
        assert_eq!(report.skipped, 0);
    }

    #[test]
    fn test_provider_chain_in_result() {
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

        let report = WorkerRuntime::process_pending(&db);
        assert_eq!(report.completed, 1);

        let rstore = ResultStore::new(db.conn());
        let result = rstore.get_result_by_job_id("j1").unwrap().unwrap();
        assert!(result.provider_chain.contains("mock"));
    }

    #[test]
    fn test_process_pending_with_limit_still_works() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        for job_id in ["j1", "j2"] {
            store
                .insert_job(
                    job_id,
                    "proj",
                    "tool",
                    "hash",
                    "queued",
                    "normal",
                    None,
                    None,
                    None,
                    Some(&serde_json::json!({"input": job_id}).to_string()),
                )
                .unwrap();
        }

        let report = WorkerRuntime::process_pending_with_limit(&db, 1);
        assert_eq!(report.recovered, 1);
        assert_eq!(report.completed, 1);

        let remaining = store.list_jobs(Some("queued"), 10).unwrap();
        assert_eq!(remaining.len(), 1);
    }

    #[test]
    fn test_route_selects_mock_in_mock_only_mode() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "j1", Some("auto"));

        let registry = route_registry(vec![route_provider(
            "local-only",
            "llama3",
            ProviderKind::LocalOllama,
            ProviderClass::Local,
            Some("http://127.0.0.1:11434"),
            None,
        )]);

        let completed = WorkerRuntime::complete_single_with_registry(
            &db,
            "j1",
            &registry,
            &ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        assert_eq!(result.provider_chain, "[\"mock\"]");
    }

    #[test]
    fn test_route_skips_missing_adapter() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "j1", Some("local_first"));

        let registry = route_registry(vec![
            route_provider(
                "local-missing",
                "llama3",
                ProviderKind::LocalOllama,
                ProviderClass::Local,
                Some("http://127.0.0.1:11434"),
                None,
            ),
            route_provider(
                "backup-free",
                "backup-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
                None,
                None,
            ),
        ]);

        let completed = WorkerRuntime::complete_single_with_registry(
            &db,
            "j1",
            &registry,
            &ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        assert_eq!(result.provider_chain, "[\"backup-free\"]");
    }

    #[test]
    fn test_route_chooses_configured_adapter_when_present() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "j1", Some("auto"));

        let registry = route_registry(vec![route_provider(
            "configured-mock",
            "configured-model",
            ProviderKind::Mock,
            ProviderClass::FreeCloud,
            None,
            None,
        )]);

        let completed = WorkerRuntime::complete_single_with_registry(
            &db,
            "j1",
            &registry,
            &ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        assert_eq!(result.provider_chain, "[\"configured-mock\"]");
    }

    #[test]
    fn test_route_respects_local_first_and_free_first() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "j-local", Some("local_first"));
        insert_route_job(&store, "j-free", Some("free_first"));

        let registry = route_registry(vec![
            route_provider(
                "local-mock",
                "local-model",
                ProviderKind::Mock,
                ProviderClass::Local,
                None,
                None,
            ),
            route_provider(
                "free-mock",
                "free-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
                None,
                None,
            ),
        ]);
        let policy = ProviderExecutionPolicy::default();

        let local_completed =
            WorkerRuntime::complete_single_with_registry(&db, "j-local", &registry, &policy)
                .unwrap();
        let free_completed =
            WorkerRuntime::complete_single_with_registry(&db, "j-free", &registry, &policy)
                .unwrap();

        assert!(local_completed);
        assert!(free_completed);

        let rstore = ResultStore::new(db.conn());
        let local_result = rstore.get_result_by_job_id("j-local").unwrap().unwrap();
        let free_result = rstore.get_result_by_job_id("j-free").unwrap().unwrap();

        assert_eq!(local_result.provider_chain, "[\"local-mock\"]");
        assert_eq!(free_result.provider_chain, "[\"free-mock\"]");
    }
}
