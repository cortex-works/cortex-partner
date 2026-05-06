use std::sync::Arc;

use cortex_adapters::{
    mock::MockAdapter,
    rate_limits::{RateLimitHeaders, parse_model_response_rate_limits},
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
    valve::{ContextFitter, hash_input},
};

use crate::db::{CliEngineInvocationStore, Database, JobStore, ResultStore, RuntimeStore};

#[derive(Debug, Default)]
pub struct WorkerRuntimeReport {
    pub recovered: usize,
    pub completed: usize,
    pub skipped: usize,
    pub failed: usize,
}

pub struct WorkerRuntime;

enum CompletionOutcome {
    Completed(serde_json::Value),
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
    }

    pub fn process_pending_with_limit(db: &Database, limit: usize) -> WorkerRuntimeReport {
        let registry = ProviderRegistry::new();
        let policy = ProviderExecutionPolicy::default();
        Self::process_pending_with_limit_and_registry(db, limit, &registry, &policy)
    }

    pub fn process_pending_with_registry(
        db: &Database,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> WorkerRuntimeReport {
        Self::process_pending_with_limit_and_registry(db, 100, provider_registry, policy)
    }

    pub fn process_pending_with_limit_and_registry(
        db: &Database,
        limit: usize,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> WorkerRuntimeReport {
        let adapter_registry = AdapterRegistry::from_provider_registry(provider_registry, policy)
            .unwrap_or_else(|_| AdapterRegistry::new());
        Self::process_pending_with_limit_internal(
            db,
            limit,
            provider_registry,
            &adapter_registry,
            policy,
        )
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
                    CompletionOutcome::Completed(_) => report.completed += 1,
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
                    CompletionOutcome::Completed(_) => report.completed += 1,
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
        Self::complete_single_with_registry(db, job_id, &registry, &policy)
    }

    pub fn complete_single_with_registry(
        db: &Database,
        job_id: &str,
        provider_registry: &ProviderRegistry,
        policy: &ProviderExecutionPolicy,
    ) -> bool {
        let adapter_registry = AdapterRegistry::from_provider_registry(provider_registry, policy)
            .unwrap_or_else(|_| AdapterRegistry::new());
        matches!(
            Self::complete_with_routing(
                db,
                job_id,
                provider_registry,
                &adapter_registry,
                policy,
                ModelRequest::default(),
            ),
            CompletionOutcome::Completed(_)
        )
    }

    pub fn complete_with_adapter<A: ModelAdapter + ?Sized>(
        db: &Database,
        job_id: &str,
        adapter: &A,
        request: ModelRequest,
    ) -> Result<bool, AdapterError> {
        match Self::complete_with_adapter_internal(db, job_id, adapter, request)? {
            CompletionOutcome::Completed(_) => Ok(true),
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
        let request_input_text = request.user.clone();
        let estimated_input_tokens = Self::estimate_request_tokens(&request);
        let provider_id = adapter.provider_id();
        let model_id = adapter.model_id();

        let response = match Self::run_completion(adapter, request) {
            Ok(response) => response,
            Err(err) => {
                Self::audit_scheduler_cli_engine_attempt(
                    db,
                    &provider_id,
                    &model_id,
                    &request_input_text,
                    None,
                    Some(&err.to_string()),
                    None,
                    Self::cli_engine_status_from_error(&err),
                );
                if let AdapterError::RateLimited {
                    retry_after_secs,
                    rate_limits,
                } = &err
                {
                    Self::observe_rate_limited_response(
                        db,
                        &provider_id,
                        *retry_after_secs,
                        rate_limits.as_deref(),
                    );
                } else {
                    Self::observe_provider_failure(db, &provider_id);
                }
                Self::record_adapter_failure_event(&store, job_id, &provider_id, &model_id, &err);
                return Err(err);
            }
        };

        let response_text = if response.text.trim().is_empty() {
            "OK".to_string()
        } else {
            response.text.clone()
        };
        Self::audit_scheduler_cli_engine_attempt(
            db,
            &provider_id,
            &model_id,
            &request_input_text,
            Some(&response_text),
            None,
            Some(response.latency_ms as i64),
            "ok",
        );
        let compact_output = ContextFitter::compact_result(&response_text, 800);
        let summary = ContextFitter::compact_result(&response_text, 250);
        let provider_chain_entry = Self::provider_chain_entry(
            &provider_id,
            &model_id,
            "done",
            Some(response.latency_ms),
            None,
        );
        let provider_chain =
            Self::serialize_provider_chain(std::slice::from_ref(&provider_chain_entry));
        let token_estimate = response
            .usage
            .as_ref()
            .and_then(|usage| usage.total_tokens)
            .unwrap_or_else(|| ContextFitter::estimate_tokens(&response_text));
        let input_tokens = response
            .usage
            .as_ref()
            .and_then(|usage| usage.prompt_tokens)
            .unwrap_or(estimated_input_tokens);
        let output_tokens = response
            .usage
            .as_ref()
            .and_then(|usage| usage.completion_tokens)
            .unwrap_or_else(|| ContextFitter::estimate_tokens(&response_text));

        Self::observe_successful_response(db, &provider_id, input_tokens, output_tokens, &response);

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

        Ok(CompletionOutcome::Completed(provider_chain_entry))
    }

    fn cli_engine_status_from_error(err: &AdapterError) -> &'static str {
        match err {
            AdapterError::NotConnected => "unavailable",
            AdapterError::Timeout => "timeout",
            _ => "error",
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn audit_scheduler_cli_engine_attempt(
        db: &Database,
        provider_id: &ProviderId,
        model_id: &ModelId,
        input_text: &str,
        output_text: Option<&str>,
        stderr_preview: Option<&str>,
        latency_ms: Option<i64>,
        status: &str,
    ) {
        let Some(engine_id) = provider_id.0.strip_prefix("cli:") else {
            return;
        };

        let output_hash = output_text.map(hash_input);
        let output_preview = output_text.map(|text| ContextFitter::compact_result(text, 256));
        let metadata_json = serde_json::json!({
            "scheduler_path": true,
            "provider_id": provider_id.0,
            "model_id": model_id.0,
        })
        .to_string();

        let store = CliEngineInvocationStore::new(db.conn());
        let _ = store.insert_cli_engine_invocation(
            &uuid::Uuid::new_v4().to_string(),
            engine_id,
            "Scheduler",
            status,
            Some(&hash_input(input_text)),
            output_hash.as_deref(),
            output_preview.as_deref(),
            stderr_preview,
            latency_ms.unwrap_or(0),
            None,
            &metadata_json,
        );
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
        let attempts = Self::route_attempts_for_job(
            db,
            job_id,
            provider_registry,
            adapter_registry,
            policy,
            &request,
        );

        if attempts.is_empty() {
            let store = JobStore::new(db.conn());
            Self::mark_job_failed(&store, job_id, "no usable adapter available");
            return CompletionOutcome::Failed;
        }

        let store = JobStore::new(db.conn());
        let mut provider_chain = Vec::new();
        let mut provider_error_fallback_used = false;
        let mut last_error_message = None;

        for attempt in attempts {
            let _ = store.set_job_provider_model(
                job_id,
                attempt.provider_id.0.as_str(),
                attempt.model_id.0.as_str(),
            );

            match Self::complete_with_adapter_internal(
                db,
                job_id,
                attempt.adapter.as_ref(),
                request.clone(),
            ) {
                Ok(CompletionOutcome::Completed(provider_entry)) => {
                    provider_chain.push(provider_entry);
                    Self::update_result_provider_chain(db, job_id, &provider_chain);
                    return CompletionOutcome::Completed(serde_json::Value::Null);
                }
                Ok(CompletionOutcome::Skipped) => return CompletionOutcome::Skipped,
                Ok(CompletionOutcome::Failed) => {}
                Err(err) => {
                    let status = Self::adapter_error_status(&err);
                    let compact_error = Self::compact_adapter_error(&err);
                    provider_chain.push(Self::provider_chain_entry(
                        &attempt.provider_id,
                        &attempt.model_id,
                        status,
                        None,
                        Some(compact_error.as_str()),
                    ));
                    Self::record_provider_attempt(
                        &store,
                        job_id,
                        &attempt.provider_id,
                        &attempt.model_id,
                        status,
                        Some(compact_error.as_str()),
                    );
                    last_error_message = Some(err.to_string());

                    let should_continue = match err {
                        AdapterError::RateLimited { .. } | AdapterError::AuthError => true,
                        AdapterError::ProviderError(_) if !provider_error_fallback_used => {
                            provider_error_fallback_used = true;
                            true
                        }
                        _ => false,
                    };

                    if should_continue {
                        continue;
                    }
                    break;
                }
            }
        }

        Self::mark_job_failed(
            &store,
            job_id,
            &last_error_message.unwrap_or_else(|| "no usable adapter available".to_string()),
        );
        CompletionOutcome::Failed
    }

    fn route_attempts_for_job(
        db: &Database,
        job_id: &str,
        provider_registry: &ProviderRegistry,
        adapter_registry: &AdapterRegistry,
        policy: &ProviderExecutionPolicy,
        request: &ModelRequest,
    ) -> Vec<SelectedAdapter> {
        let store = JobStore::new(db.conn());
        let Some(job) = store.get_job(job_id).ok().flatten() else {
            return vec![];
        };
        let input_text = Self::job_input_text(job.metadata.as_deref());
        let estimated_input_tokens = ContextFitter::estimate_tokens(&input_text);
        let estimated_output_tokens = request.max_output_tokens.unwrap_or(512);
        let route_policy = Self::route_policy_for_job(job.route_policy.as_deref());
        let oracle = LimitOracle::new();
        let mut attempts = Vec::new();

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
                attempts.push(SelectedAdapter {
                    provider_id: candidate.provider_id,
                    model_id: candidate.model_id,
                    adapter,
                });
            }
        }

        if policy.allows_mock() {
            attempts.push(SelectedAdapter {
                provider_id: ProviderId::new("mock"),
                model_id: ModelId::new("mock-model"),
                adapter: Arc::new(MockAdapter::new("mock", "mock-model")),
            });
        }

        attempts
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

    fn estimate_request_tokens(request: &ModelRequest) -> u64 {
        let mut tokens = ContextFitter::estimate_tokens(&request.user);
        if let Some(system) = request.system.as_deref() {
            tokens += ContextFitter::estimate_tokens(system);
        }
        tokens
    }

    fn observe_successful_response(
        db: &Database,
        provider_id: &ProviderId,
        input_tokens: u64,
        output_tokens: u64,
        response: &ModelResponse,
    ) {
        let rate_limit_headers = parse_model_response_rate_limits(response);
        let observed_at = chrono::Utc::now();

        let mut registry = ProviderRegistry::new();
        load_runtime_into_registry(db, &mut registry);

        let mut oracle = LimitOracle::new();
        oracle.observe_success(&mut registry, provider_id, input_tokens, output_tokens);

        let runtime = registry.get_runtime_entry_or_default(provider_id);
        Self::apply_rate_limit_headers(&mut runtime.observed, &rate_limit_headers, observed_at);

        persist_runtime_from_registry(db, &registry);
    }

    fn observe_rate_limited_response(
        db: &Database,
        provider_id: &ProviderId,
        retry_after_secs: Option<u64>,
        rate_limit_headers: Option<&RateLimitHeaders>,
    ) {
        let observed_at = chrono::Utc::now();
        let mut registry = ProviderRegistry::new();
        load_runtime_into_registry(db, &mut registry);

        let mut oracle = LimitOracle::new();
        let effective_retry_after = retry_after_secs
            .or_else(|| rate_limit_headers.and_then(|headers| headers.retry_after_secs));
        oracle.observe_rate_limit(&mut registry, provider_id, effective_retry_after);

        if let Some(headers) = rate_limit_headers {
            let runtime = registry.get_runtime_entry_or_default(provider_id);
            Self::apply_rate_limit_headers(&mut runtime.observed, headers, observed_at);
        }

        persist_runtime_from_registry(db, &registry);
    }

    fn observe_provider_failure(db: &Database, provider_id: &ProviderId) {
        let mut registry = ProviderRegistry::new();
        load_runtime_into_registry(db, &mut registry);

        let runtime = registry.get_runtime_entry_or_default(provider_id);
        runtime.observed.consecutive_failures += 1;

        persist_runtime_from_registry(db, &registry);
    }

    fn apply_rate_limit_headers(
        observed: &mut RuntimeObservedLimits,
        headers: &RateLimitHeaders,
        observed_at: chrono::DateTime<chrono::Utc>,
    ) {
        if let Some(value) = headers.remaining_requests {
            observed.remaining_requests = Some(value);
        }
        if let Some(value) = headers.remaining_tokens {
            observed.remaining_tokens = Some(value);
        }
        if let Some(value) = headers.limit_requests {
            observed.observed_request_limit = Some(value);
        }
        if let Some(value) = headers.limit_tokens {
            observed.observed_token_limit = Some(value);
        }
        if let Some(secs) = headers.reset_requests_secs {
            observed.reset_requests_at =
                Some(observed_at + chrono::Duration::seconds(secs.try_into().unwrap_or(i64::MAX)));
        }
        if let Some(secs) = headers.reset_tokens_secs {
            observed.reset_tokens_at =
                Some(observed_at + chrono::Duration::seconds(secs.try_into().unwrap_or(i64::MAX)));
        }
    }

    fn record_adapter_failure_event(
        store: &JobStore,
        job_id: &str,
        provider_id: &ProviderId,
        model_id: &ModelId,
        err: &AdapterError,
    ) {
        let status = Self::adapter_error_status(err);
        let retry_after_secs = Self::adapter_error_retry_after(err);
        let error = Self::compact_adapter_error(err);
        let raw_message = match retry_after_secs {
            Some(secs) => format!("{provider_id}/{model_id}: {status} retry_after={secs}s"),
            None => format!("{provider_id}/{model_id}: {status}"),
        };
        let compact_message = ContextFitter::compact_result(&raw_message, 250);
        let metadata = serde_json::json!({
            "provider": provider_id.to_string(),
            "model": model_id.to_string(),
            "status": status,
            "retry_after_secs": retry_after_secs,
            "error": error,
        })
        .to_string();
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            status,
            &compact_message,
            Some(&metadata),
        );
    }

    fn adapter_error_status(err: &AdapterError) -> &'static str {
        match err {
            AdapterError::RateLimited { .. } => "rate_limited",
            AdapterError::AuthError => "auth_error",
            AdapterError::Timeout => "timeout",
            AdapterError::NotConnected => "unreachable",
            AdapterError::Http(message) | AdapterError::ProviderError(message)
                if Self::looks_like_invalid_json(message) =>
            {
                "invalid_json"
            }
            AdapterError::Http(message) | AdapterError::ProviderError(message)
                if Self::looks_like_unreachable(message) =>
            {
                "unreachable"
            }
            AdapterError::Http(_)
            | AdapterError::ProviderError(_)
            | AdapterError::ModelError(_)
            | AdapterError::Serialization(_) => "provider_error",
        }
    }

    fn adapter_error_retry_after(err: &AdapterError) -> Option<u64> {
        match err {
            AdapterError::RateLimited {
                retry_after_secs,
                rate_limits,
            } => retry_after_secs.or_else(|| {
                rate_limits
                    .as_deref()
                    .and_then(|headers| headers.retry_after_secs)
            }),
            _ => None,
        }
    }

    fn looks_like_invalid_json(message: &str) -> bool {
        let message = message.to_ascii_lowercase();
        message.contains("invalid json") || message.contains("response missing choices")
    }

    fn looks_like_unreachable(message: &str) -> bool {
        let message = message.to_ascii_lowercase();
        message.contains("connection refused")
            || message.contains("dns error")
            || message.contains("not connected")
            || message.contains("error trying to connect")
            || message.contains("tcp connect error")
            || message.contains("network is unreachable")
    }

    fn provider_chain_entry(
        provider_id: &ProviderId,
        model_id: &ModelId,
        status: &str,
        latency_ms: Option<u64>,
        error: Option<&str>,
    ) -> serde_json::Value {
        let mut entry = serde_json::json!({
            "provider": provider_id.to_string(),
            "model": model_id.to_string(),
            "status": status,
            "latency_ms": latency_ms,
        })
        .as_object()
        .cloned()
        .unwrap_or_default();

        if let Some(error) = error {
            entry.insert("error".to_string(), serde_json::json!(error));
        }

        serde_json::Value::Object(entry)
    }

    fn update_result_provider_chain(
        db: &Database,
        job_id: &str,
        provider_chain: &[serde_json::Value],
    ) {
        let _ = ResultStore::new(db.conn()).update_provider_chain_by_job_id(
            job_id,
            &Self::serialize_provider_chain(provider_chain),
        );
    }

    fn serialize_provider_chain(provider_chain: &[serde_json::Value]) -> String {
        serde_json::Value::Array(provider_chain.to_vec()).to_string()
    }

    fn compact_adapter_error(err: &AdapterError) -> String {
        ContextFitter::compact_result(&err.to_string(), 120)
    }

    fn record_provider_attempt(
        store: &JobStore,
        job_id: &str,
        provider_id: &ProviderId,
        model_id: &ModelId,
        status: &str,
        error: Option<&str>,
    ) {
        let message = format!("{provider_id}/{model_id}: {status}");
        let metadata =
            Self::provider_chain_entry(provider_id, model_id, status, None, error).to_string();
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            "provider_attempt",
            &message,
            Some(&metadata),
        );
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
                    remaining_requests: row.remaining_requests.map(|value| value as u64),
                    remaining_tokens: row.remaining_tokens.map(|value| value as u64),
                    reset_requests_at: row.reset_requests_at.and_then(|s| {
                        chrono::DateTime::parse_from_rfc3339(&s)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    reset_tokens_at: row.reset_tokens_at.and_then(|s| {
                        chrono::DateTime::parse_from_rfc3339(&s)
                            .ok()
                            .map(|dt| dt.with_timezone(&chrono::Utc))
                    }),
                    observed_request_limit: row.observed_request_limit.map(|value| value as u64),
                    observed_token_limit: row.observed_token_limit.map(|value| value as u64),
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
    for runtime in registry.runtime_entries() {
        let _ = store.upsert_provider_runtime(
            &runtime.provider_id.to_string(),
            runtime.observed.rpm_usage as i64,
            runtime.observed.rpd_usage as i64,
            runtime.observed.tpm_usage as i64,
            runtime.observed.tpd_usage as i64,
            runtime.observed.consecutive_failures as i64,
            runtime
                .observed
                .cooldown_until
                .map(|dt| dt.to_rfc3339())
                .as_deref(),
            runtime
                .observed
                .last_429_at
                .map(|dt| dt.to_rfc3339())
                .as_deref(),
            runtime
                .observed
                .remaining_requests
                .map(|value| value as i64),
            runtime.observed.remaining_tokens.map(|value| value as i64),
            runtime
                .observed
                .reset_requests_at
                .map(|dt| dt.to_rfc3339())
                .as_deref(),
            runtime
                .observed
                .reset_tokens_at
                .map(|dt| dt.to_rfc3339())
                .as_deref(),
            runtime
                .observed
                .observed_request_limit
                .map(|value| value as i64),
            runtime
                .observed
                .observed_token_limit
                .map(|value| value as i64),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use async_trait::async_trait;
    use cortex_adapters::{
        mock::MockAdapter,
        rate_limits::RateLimitHeaders,
        traits::{AdapterError, ModelAdapter},
    };
    use cortex_core::{
        execution::{ProviderExecutionMode, ProviderExecutionPolicy},
        types::{
            AdapterHealth, LimitConfig, ModelConfig, ModelId, ModelUsage, ProviderClass,
            ProviderConfig, ProviderKind,
        },
    };
    use tempfile::tempdir;

    struct SuccessAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
        response: ModelResponse,
    }

    #[async_trait]
    impl ModelAdapter for SuccessAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: true,
                message: "ok".to_string(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Ok(self.response.clone())
        }
    }

    struct RateLimitedAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
        retry_after_secs: Option<u64>,
        rate_limits: Option<Box<RateLimitHeaders>>,
    }

    #[async_trait]
    impl ModelAdapter for RateLimitedAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: "rate limited".to_string(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Err(AdapterError::RateLimited {
                retry_after_secs: self.retry_after_secs,
                rate_limits: self.rate_limits.clone().or_else(|| {
                    Some(Box::new(RateLimitHeaders {
                        retry_after_secs: self.retry_after_secs,
                        ..Default::default()
                    }))
                }),
            })
        }
    }

    struct ProviderErrorAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
        message: String,
    }

    #[async_trait]
    impl ModelAdapter for ProviderErrorAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: self.message.clone(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Err(AdapterError::ProviderError(self.message.clone()))
        }
    }

    struct AuthErrorAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
    }

    #[async_trait]
    impl ModelAdapter for AuthErrorAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: "Authentication failed".to_string(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Err(AdapterError::AuthError)
        }
    }

    struct TimeoutAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
    }

    #[async_trait]
    impl ModelAdapter for TimeoutAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: "Timeout".to_string(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Err(AdapterError::Timeout)
        }
    }

    struct NotConnectedAdapter {
        provider_id: ProviderId,
        model_id: ModelId,
    }

    #[async_trait]
    impl ModelAdapter for NotConnectedAdapter {
        fn provider_id(&self) -> ProviderId {
            self.provider_id.clone()
        }

        fn model_id(&self) -> ModelId {
            self.model_id.clone()
        }

        async fn health_check(&self) -> AdapterHealth {
            AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: "Not connected".to_string(),
                latency_ms: 1,
            }
        }

        async fn complete(&self, _request: ModelRequest) -> Result<ModelResponse, AdapterError> {
            Err(AdapterError::NotConnected)
        }
    }

    fn parse_provider_chain(provider_chain: &str) -> Vec<serde_json::Value> {
        serde_json::from_str(provider_chain).unwrap()
    }

    fn provider_attempt_event_count(db: &Database, job_id: &str) -> i64 {
        db.conn()
            .query_row(
                "SELECT COUNT(*) FROM job_events WHERE job_id = ?1 AND event_type = 'provider_attempt'",
                [job_id],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn job_event_count_by_type(db: &Database, job_id: &str, event_type: &str) -> i64 {
        db.conn()
            .query_row(
                "SELECT COUNT(*) FROM job_events WHERE job_id = ?1 AND event_type = ?2",
                rusqlite::params![job_id, event_type],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn job_event_metadata_by_type(
        db: &Database,
        job_id: &str,
        event_type: &str,
    ) -> serde_json::Value {
        let event = JobStore::new(db.conn())
            .list_job_events(job_id, 100)
            .unwrap()
            .into_iter()
            .find(|event| event.event_type == event_type)
            .unwrap();
        serde_json::from_str(event.metadata_json.as_deref().unwrap()).unwrap()
    }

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
                free_first: false,
                requires_api_key: true,
                safe_for_alpha_probe: false,
                probe_model: None,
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
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "mock-provider");
        assert_eq!(provider_chain[0]["model"], "mock-model");
        assert_eq!(provider_chain[0]["status"], "done");
        assert!(provider_chain[0]["latency_ms"].as_u64().unwrap() >= 10);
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
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "mock");
        assert_eq!(provider_chain[0]["model"], "mock-model");
        assert_eq!(provider_chain[0]["status"], "done");
        assert!(provider_chain[0].get("latency_ms").is_some());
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
    fn test_simulated_response_headers_update_runtime() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-success", Some("auto"));

        let adapter = SuccessAdapter {
            provider_id: ProviderId::new("observed-provider"),
            model_id: ModelId::new("observed-model"),
            response: ModelResponse {
                text: "runtime observed".to_string(),
                tool_calls: None,
                usage: Some(ModelUsage {
                    prompt_tokens: Some(11),
                    completion_tokens: Some(7),
                    total_tokens: Some(18),
                }),
                raw_headers: Some(HashMap::from([
                    (
                        "X-RateLimit-Remaining-Requests".to_string(),
                        "9".to_string(),
                    ),
                    (
                        "x-ratelimit-remaining-tokens".to_string(),
                        "1234".to_string(),
                    ),
                    ("X-RateLimit-Reset-Requests".to_string(), "60".to_string()),
                    ("x-ratelimit-reset-tokens".to_string(), "120".to_string()),
                    ("x-ratelimit-limit-requests".to_string(), "30".to_string()),
                    ("X-RateLimit-Limit-Tokens".to_string(), "6000".to_string()),
                ])),
                finish_reason: Some("stop".to_string()),
                latency_ms: 25,
            },
        };

        let completed = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-success",
            &adapter,
            ModelRequest::default(),
        )
        .unwrap();

        assert!(completed);

        let runtime = RuntimeStore::new(db.conn())
            .get_provider_runtime("observed-provider")
            .unwrap()
            .unwrap();
        assert_eq!(runtime.rpm_usage, 1);
        assert_eq!(runtime.rpd_usage, 1);
        assert_eq!(runtime.tpm_usage, 18);
        assert_eq!(runtime.tpd_usage, 18);
        assert_eq!(runtime.consecutive_failures, 0);
        assert_eq!(runtime.remaining_requests, Some(9));
        assert_eq!(runtime.remaining_tokens, Some(1234));
        assert!(runtime.reset_requests_at.is_some());
        assert!(runtime.reset_tokens_at.is_some());
        assert_eq!(runtime.observed_request_limit, Some(30));
        assert_eq!(runtime.observed_token_limit, Some(6000));
    }

    #[test]
    fn test_rate_limit_retry_after_sets_cooldown() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-429", Some("auto"));

        let adapter = RateLimitedAdapter {
            provider_id: ProviderId::new("rate-limited-provider"),
            model_id: ModelId::new("rate-limited-model"),
            retry_after_secs: Some(30),
            rate_limits: Some(Box::new(RateLimitHeaders {
                retry_after_secs: Some(30),
                remaining_requests: Some(0),
                limit_requests: Some(30),
                ..Default::default()
            })),
        };

        let err = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-429",
            &adapter,
            ModelRequest::default(),
        )
        .unwrap_err();

        assert!(matches!(err, AdapterError::RateLimited { .. }));

        let runtime = RuntimeStore::new(db.conn())
            .get_provider_runtime("rate-limited-provider")
            .unwrap()
            .unwrap();
        assert_eq!(runtime.consecutive_failures, 1);
        assert!(runtime.last_429_at.is_some());
        assert!(runtime.cooldown_until.is_some());
        assert_eq!(runtime.remaining_requests, Some(0));
        assert_eq!(runtime.observed_request_limit, Some(30));
        assert_eq!(
            job_event_count_by_type(&db, "runtime-429", "rate_limited"),
            1
        );
        let metadata = job_event_metadata_by_type(&db, "runtime-429", "rate_limited");
        assert_eq!(metadata["provider"], "rate-limited-provider");
        assert_eq!(metadata["model"], "rate-limited-model");
        assert_eq!(metadata["status"], "rate_limited");
        assert_eq!(metadata["retry_after_secs"], 30);
        assert!(metadata["error"].as_str().unwrap().contains("Rate limited"));
    }

    #[test]
    fn test_auth_error_records_sanitized_job_event() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-auth", Some("auto"));

        let adapter = AuthErrorAdapter {
            provider_id: ProviderId::new("auth-provider"),
            model_id: ModelId::new("auth-model"),
        };

        let err = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-auth",
            &adapter,
            ModelRequest::default(),
        )
        .unwrap_err();

        assert!(matches!(err, AdapterError::AuthError));
        assert_eq!(
            job_event_count_by_type(&db, "runtime-auth", "auth_error"),
            1
        );
        let metadata = job_event_metadata_by_type(&db, "runtime-auth", "auth_error");
        assert_eq!(metadata["provider"], "auth-provider");
        assert_eq!(metadata["model"], "auth-model");
        assert_eq!(metadata["status"], "auth_error");
        assert!(
            metadata["error"]
                .as_str()
                .unwrap()
                .contains("Authentication failed")
        );
    }

    #[test]
    fn test_invalid_json_provider_error_records_typed_job_event() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-invalid-json", Some("auto"));

        let adapter = ProviderErrorAdapter {
            provider_id: ProviderId::new("json-provider"),
            model_id: ModelId::new("json-model"),
            message: "invalid JSON response: expected value at line 1 column 1".to_string(),
        };

        let err = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-invalid-json",
            &adapter,
            ModelRequest::default(),
        )
        .unwrap_err();

        assert!(matches!(err, AdapterError::ProviderError(_)));
        assert_eq!(
            job_event_count_by_type(&db, "runtime-invalid-json", "invalid_json"),
            1
        );
        let metadata = job_event_metadata_by_type(&db, "runtime-invalid-json", "invalid_json");
        assert_eq!(metadata["status"], "invalid_json");
        assert!(
            metadata["error"]
                .as_str()
                .unwrap()
                .contains("invalid JSON response")
        );
    }

    #[test]
    fn test_timeout_and_unreachable_errors_record_typed_job_events() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-timeout", Some("auto"));
        insert_route_job(&store, "runtime-unreachable", Some("auto"));

        let timeout = TimeoutAdapter {
            provider_id: ProviderId::new("timeout-provider"),
            model_id: ModelId::new("timeout-model"),
        };
        let unreachable = NotConnectedAdapter {
            provider_id: ProviderId::new("offline-provider"),
            model_id: ModelId::new("offline-model"),
        };

        let timeout_err = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-timeout",
            &timeout,
            ModelRequest::default(),
        )
        .unwrap_err();
        let unreachable_err = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-unreachable",
            &unreachable,
            ModelRequest::default(),
        )
        .unwrap_err();

        assert!(matches!(timeout_err, AdapterError::Timeout));
        assert!(matches!(unreachable_err, AdapterError::NotConnected));
        assert_eq!(
            job_event_count_by_type(&db, "runtime-timeout", "timeout"),
            1
        );
        assert_eq!(
            job_event_count_by_type(&db, "runtime-unreachable", "unreachable"),
            1
        );
        assert_eq!(
            job_event_metadata_by_type(&db, "runtime-timeout", "timeout")["status"],
            "timeout"
        );
        assert_eq!(
            job_event_metadata_by_type(&db, "runtime-unreachable", "unreachable")["status"],
            "unreachable"
        );
    }

    #[test]
    fn test_persisted_runtime_survives_db_reopen() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("runtime.db");

        {
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            insert_route_job(&store, "runtime-persist", Some("auto"));

            let adapter = SuccessAdapter {
                provider_id: ProviderId::new("persisted-provider"),
                model_id: ModelId::new("persisted-model"),
                response: ModelResponse {
                    text: "persist runtime".to_string(),
                    tool_calls: None,
                    usage: Some(ModelUsage {
                        prompt_tokens: Some(9),
                        completion_tokens: Some(6),
                        total_tokens: Some(15),
                    }),
                    raw_headers: Some(HashMap::from([(
                        "x-ratelimit-remaining-requests".to_string(),
                        "7".to_string(),
                    )])),
                    finish_reason: Some("stop".to_string()),
                    latency_ms: 10,
                },
            };

            let completed = WorkerRuntime::complete_with_adapter(
                &db,
                "runtime-persist",
                &adapter,
                ModelRequest::default(),
            )
            .unwrap();
            assert!(completed);
        }

        let reopened = Database::open(&db_path).unwrap();
        reopened.migrate().unwrap();
        let runtime = RuntimeStore::new(reopened.conn())
            .get_provider_runtime("persisted-provider")
            .unwrap()
            .unwrap();

        assert_eq!(runtime.rpm_usage, 1);
        assert_eq!(runtime.tpm_usage, 15);
        assert_eq!(runtime.consecutive_failures, 0);
        assert_eq!(runtime.remaining_requests, Some(7));
    }

    #[test]
    fn test_invalid_headers_do_not_crash_runtime_observation() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "runtime-invalid-headers", Some("auto"));

        let adapter = SuccessAdapter {
            provider_id: ProviderId::new("invalid-header-provider"),
            model_id: ModelId::new("invalid-header-model"),
            response: ModelResponse {
                text: "header parse should not panic".to_string(),
                tool_calls: None,
                usage: Some(ModelUsage {
                    prompt_tokens: Some(4),
                    completion_tokens: Some(3),
                    total_tokens: Some(7),
                }),
                raw_headers: Some(HashMap::from([
                    ("Retry-After".to_string(), "later".to_string()),
                    (
                        "X-RateLimit-Remaining-Requests".to_string(),
                        "many".to_string(),
                    ),
                ])),
                finish_reason: Some("stop".to_string()),
                latency_ms: 5,
            },
        };

        let completed = WorkerRuntime::complete_with_adapter(
            &db,
            "runtime-invalid-headers",
            &adapter,
            ModelRequest::default(),
        )
        .unwrap();

        assert!(completed);

        let runtime = RuntimeStore::new(db.conn())
            .get_provider_runtime("invalid-header-provider")
            .unwrap()
            .unwrap();
        assert_eq!(runtime.tpm_usage, 7);
        assert_eq!(runtime.remaining_requests, None);
        assert_eq!(runtime.remaining_tokens, None);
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
        );

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "mock");
        assert_eq!(provider_chain[0]["status"], "done");
    }

    #[test]
    fn test_auto_mode_without_mock_fallback_does_not_use_mock() {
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

        let policy = ProviderExecutionPolicy::default().with_mode(ProviderExecutionMode::Auto);
        let completed = WorkerRuntime::complete_single_with_registry(&db, "j1", &registry, &policy);

        assert!(!completed);
        let job = store.get_job("j1").unwrap().unwrap();
        assert_eq!(job.state, "failed");
        assert!(
            ResultStore::new(db.conn())
                .get_result_by_job_id("j1")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn test_auto_mode_uses_mock_only_when_fallback_enabled() {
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

        let policy = ProviderExecutionPolicy::default()
            .with_mode(ProviderExecutionMode::Auto)
            .with_mock_fallback(true);
        let completed = WorkerRuntime::complete_single_with_registry(&db, "j1", &registry, &policy);

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "mock");
        assert_eq!(provider_chain[0]["status"], "done");
    }

    #[test]
    fn test_provider_mode_mock_fallback_matrix() {
        let cases = [
            (ProviderExecutionMode::MockOnly, false, true),
            (ProviderExecutionMode::MockOnly, true, true),
            (ProviderExecutionMode::Auto, false, false),
            (ProviderExecutionMode::Auto, true, true),
            (ProviderExecutionMode::RealOnly, false, false),
            (ProviderExecutionMode::RealOnly, true, false),
        ];

        for (index, (mode, allow_mock_fallback, should_complete)) in cases.into_iter().enumerate() {
            let db = Database::open_in_memory().unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let job_id = format!("matrix-{index}");
            insert_route_job(&store, &job_id, Some("auto"));

            let registry = route_registry(vec![route_provider(
                "local-only",
                "llama3",
                ProviderKind::LocalOllama,
                ProviderClass::Local,
                Some("http://127.0.0.1:11434"),
                None,
            )]);

            let policy = ProviderExecutionPolicy::default()
                .with_mode(mode)
                .with_mock_fallback(allow_mock_fallback);
            let completed =
                WorkerRuntime::complete_single_with_registry(&db, &job_id, &registry, &policy);

            assert_eq!(
                completed, should_complete,
                "mode={mode:?} allow_mock_fallback={allow_mock_fallback}"
            );

            let result = ResultStore::new(db.conn())
                .get_result_by_job_id(&job_id)
                .unwrap();
            let job = store.get_job(&job_id).unwrap().unwrap();

            if should_complete {
                let result = result.unwrap();
                let provider_chain = parse_provider_chain(&result.provider_chain);
                assert_eq!(job.state, "done");
                assert_eq!(provider_chain.len(), 1);
                assert_eq!(provider_chain[0]["provider"], "mock");
                assert_eq!(provider_chain[0]["status"], "done");
            } else {
                assert_eq!(job.state, "failed");
                assert!(result.is_none());
            }
        }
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
        );

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "backup-free");
        assert_eq!(provider_chain[0]["status"], "done");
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
        );

        assert!(completed);
        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("j1")
            .unwrap()
            .unwrap();
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 1);
        assert_eq!(provider_chain[0]["provider"], "configured-mock");
        assert_eq!(provider_chain[0]["status"], "done");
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
            WorkerRuntime::complete_single_with_registry(&db, "j-local", &registry, &policy);
        let free_completed =
            WorkerRuntime::complete_single_with_registry(&db, "j-free", &registry, &policy);

        assert!(local_completed);
        assert!(free_completed);

        let rstore = ResultStore::new(db.conn());
        let local_result = rstore.get_result_by_job_id("j-local").unwrap().unwrap();
        let free_result = rstore.get_result_by_job_id("j-free").unwrap().unwrap();

        let local_chain = parse_provider_chain(&local_result.provider_chain);
        let free_chain = parse_provider_chain(&free_result.provider_chain);

        assert_eq!(local_chain[0]["provider"], "local-mock");
        assert_eq!(local_chain[0]["status"], "done");
        assert_eq!(free_chain[0]["provider"], "free-mock");
        assert_eq!(free_chain[0]["status"], "done");
    }

    #[test]
    fn test_fallback_after_rate_limit_uses_next_adapter_and_records_chain() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "fallback-success", Some("local_first"));

        let provider_registry = route_registry(vec![
            route_provider(
                "primary-free",
                "primary-model",
                ProviderKind::LocalOllama,
                ProviderClass::Local,
                Some("http://127.0.0.1:11434"),
                None,
            ),
            route_provider(
                "backup-mock",
                "backup-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
                None,
                None,
            ),
        ]);
        let mut adapter_registry = AdapterRegistry::new();
        adapter_registry.register_arc(Arc::new(RateLimitedAdapter {
            provider_id: ProviderId::new("primary-free"),
            model_id: ModelId::new("primary-model"),
            retry_after_secs: Some(15),
            rate_limits: None,
        }));
        adapter_registry.register_arc(Arc::new(SuccessAdapter {
            provider_id: ProviderId::new("backup-mock"),
            model_id: ModelId::new("backup-model"),
            response: ModelResponse {
                text: "fallback worked".to_string(),
                tool_calls: None,
                usage: Some(ModelUsage {
                    prompt_tokens: Some(8),
                    completion_tokens: Some(4),
                    total_tokens: Some(12),
                }),
                raw_headers: Some(HashMap::new()),
                finish_reason: Some("stop".to_string()),
                latency_ms: 12,
            },
        }));

        let outcome = WorkerRuntime::complete_with_routing(
            &db,
            "fallback-success",
            &provider_registry,
            &adapter_registry,
            &ProviderExecutionPolicy::default(),
            ModelRequest::default(),
        );

        assert!(matches!(outcome, CompletionOutcome::Completed(_)));

        let result = ResultStore::new(db.conn())
            .get_result_by_job_id("fallback-success")
            .unwrap()
            .unwrap();
        let provider_chain = parse_provider_chain(&result.provider_chain);
        assert_eq!(provider_chain.len(), 2);
        assert_eq!(provider_chain[0]["provider"], "primary-free");
        assert_eq!(provider_chain[0]["status"], "rate_limited");
        assert!(provider_chain[0]["error"].as_str().is_some());
        assert_eq!(provider_chain[1]["provider"], "backup-mock");
        assert_eq!(provider_chain[1]["status"], "done");
        assert_eq!(provider_chain[1]["latency_ms"], 12);
        assert_eq!(provider_attempt_event_count(&db, "fallback-success"), 1);
    }

    #[test]
    fn test_all_adapters_fail_marks_job_failed() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "fallback-failed", Some("local_first"));

        let provider_registry = route_registry(vec![
            route_provider(
                "primary-real",
                "primary-model",
                ProviderKind::LocalOllama,
                ProviderClass::Local,
                Some("http://127.0.0.1:11434"),
                None,
            ),
            route_provider(
                "secondary-real",
                "secondary-model",
                ProviderKind::OpenAiCompatible,
                ProviderClass::Premium,
                Some("https://example.invalid"),
                Some("SECONDARY_API_KEY"),
            ),
        ]);
        let mut adapter_registry = AdapterRegistry::new();
        adapter_registry.register_arc(Arc::new(RateLimitedAdapter {
            provider_id: ProviderId::new("primary-real"),
            model_id: ModelId::new("primary-model"),
            retry_after_secs: Some(5),
            rate_limits: None,
        }));
        adapter_registry.register_arc(Arc::new(ProviderErrorAdapter {
            provider_id: ProviderId::new("secondary-real"),
            model_id: ModelId::new("secondary-model"),
            message: "provider unavailable".to_string(),
        }));

        let policy = ProviderExecutionPolicy::default().with_mode(ProviderExecutionMode::RealOnly);
        let outcome = WorkerRuntime::complete_with_routing(
            &db,
            "fallback-failed",
            &provider_registry,
            &adapter_registry,
            &policy,
            ModelRequest::default(),
        );

        assert!(matches!(outcome, CompletionOutcome::Failed));
        let job = store.get_job("fallback-failed").unwrap().unwrap();
        assert_eq!(job.state, "failed");
        assert!(!job.compact_summary.unwrap_or_default().is_empty());
        assert!(
            ResultStore::new(db.conn())
                .get_result_by_job_id("fallback-failed")
                .unwrap()
                .is_none()
        );
        assert!(provider_attempt_event_count(&db, "fallback-failed") >= 1);
    }
}
