use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
use cortex_adapters::traits::AdapterError;
use cortex_core::{
    execution::ProviderExecutionPolicy,
    limits::LimitOracle,
    registry::ProviderRegistry,
    routing::RouteBrain,
    types::{DenyReason, JobId, ModelId, ProviderId, RoutePolicy},
    valve::ContextFitter,
};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::db::JobRow;
use crate::db::{Database, JobStore};
use crate::worker::WorkerRuntime;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerJob {
    pub job_id: String,
    pub project_id: String,
    pub tool_id: String,
    pub state: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub route_policy: Option<String>,
    pub priority: String,
    pub metadata: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<&JobRow> for WorkerJob {
    type Error = chrono::ParseError;

    fn try_from(value: &JobRow) -> Result<Self, Self::Error> {
        Ok(Self {
            job_id: value.job_id.clone(),
            project_id: value.project_id.clone(),
            tool_id: value.tool_id.clone(),
            state: value.state.clone(),
            provider_id: value.provider_id.clone(),
            model_id: value.model_id.clone(),
            route_policy: value.route_policy.clone(),
            priority: value.priority.clone(),
            metadata: value.metadata.clone(),
            created_at: parse_sqlite_timestamp(&value.created_at)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerConfig {
    pub queue_capacity: usize,
    pub max_active_jobs: usize,
    pub max_jobs_per_project: usize,
    pub default_poll_after_ms: u64,
    pub max_attempts: u32,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            queue_capacity: 64,
            max_active_jobs: 4,
            max_jobs_per_project: 2,
            default_poll_after_ms: 100,
            max_attempts: 5,
        }
    }
}

impl SchedulerConfig {
    pub fn validate(&self) -> Result<(), SchedulerConfigError> {
        if self.queue_capacity == 0 {
            return Err(SchedulerConfigError::ZeroQueueCapacity);
        }
        if self.max_active_jobs == 0 {
            return Err(SchedulerConfigError::ZeroMaxActiveJobs);
        }
        if self.max_jobs_per_project == 0 {
            return Err(SchedulerConfigError::ZeroMaxJobsPerProject);
        }
        if self.max_attempts == 0 {
            return Err(SchedulerConfigError::ZeroMaxAttempts);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SchedulerReport {
    pub recovered: usize,
    pub queued: usize,
    pub started: usize,
    pub completed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub rate_limited: usize,
    pub waiting_rate_limit: usize,
}

impl SchedulerReport {
    pub fn record_outcome(&mut self, outcome: &WorkerOutcome) {
        match outcome {
            WorkerOutcome::Done => self.completed += 1,
            WorkerOutcome::Failed => self.failed += 1,
            WorkerOutcome::RateLimited => self.rate_limited += 1,
            WorkerOutcome::Cancelled => self.failed += 1,
            WorkerOutcome::Skipped => self.skipped += 1,
        }
    }

    pub fn absorb(&mut self, other: &Self) {
        self.recovered += other.recovered;
        self.queued += other.queued;
        self.started += other.started;
        self.completed += other.completed;
        self.failed += other.failed;
        self.skipped += other.skipped;
        self.rate_limited += other.rate_limited;
        self.waiting_rate_limit += other.waiting_rate_limit;
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "recovered": self.recovered,
            "queued": self.queued,
            "started": self.started,
            "completed": self.completed,
            "failed": self.failed,
            "skipped": self.skipped,
            "rate_limited": self.rate_limited,
            "waiting_rate_limit": self.waiting_rate_limit,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderReservation {
    pub provider_id: String,
    pub model_id: String,
    pub estimated_input_tokens: u64,
    pub estimated_output_tokens: u64,
    pub acquired_at: DateTime<Utc>,
}

pub type DispatchPermit = ProviderReservation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerOutcome {
    Done,
    Failed,
    RateLimited,
    Cancelled,
    Skipped,
}

pub struct WorkerScheduler {
    config: SchedulerConfig,
    db: Database,
    provider_registry: ProviderRegistry,
    policy: ProviderExecutionPolicy,
    sender: mpsc::Sender<WorkerJob>,
    receiver: Mutex<mpsc::Receiver<WorkerJob>>,
    oracle: Mutex<LimitOracle>,
    backoff_until: Mutex<HashMap<String, DateTime<Utc>>>,
    is_shutdown: AtomicBool,
}

#[derive(Debug)]
pub enum RoutedDispatchError<E> {
    Dispatch(AdapterError),
    Execute(E),
}

impl WorkerScheduler {
    pub fn new(
        config: SchedulerConfig,
        db: Database,
        provider_registry: ProviderRegistry,
        policy: ProviderExecutionPolicy,
    ) -> Result<Self, SchedulerConfigError> {
        config.validate()?;
        let (sender, receiver) = mpsc::channel(config.queue_capacity);
        Ok(Self {
            config,
            db,
            provider_registry,
            policy,
            sender,
            receiver: Mutex::new(receiver),
            oracle: Mutex::new(LimitOracle::new()),
            backoff_until: Mutex::new(HashMap::new()),
            is_shutdown: AtomicBool::new(false),
        })
    }

    pub fn enqueue(&self, job_id: &str) -> Result<(), SchedulerError> {
        if self.is_shutdown.load(Ordering::SeqCst) {
            return Err(SchedulerError::Shutdown);
        }

        let store = JobStore::new(self.db.conn());
        let job = store
            .get_job(job_id)?
            .ok_or_else(|| SchedulerError::JobNotFound(job_id.to_string()))?;
        let job = WorkerJob::try_from(&job)?;

        self.sender.try_send(job).map_err(|err| match err {
            mpsc::error::TrySendError::Full(job) => SchedulerError::QueueFull(job.job_id),
            mpsc::error::TrySendError::Closed(job) => SchedulerError::QueueClosed(job.job_id),
        })
    }

    pub fn enqueue_pending(&self, limit: usize) -> Result<usize, SchedulerError> {
        let store = JobStore::new(self.db.conn());
        let mut remaining = limit.min(self.config.queue_capacity.max(1));
        let mut enqueued = 0;
        let mut project_counts: HashMap<String, usize> = HashMap::new();

        if remaining == 0 {
            return Ok(0);
        }

        for state in ["running", "queued"] {
            if remaining == 0 {
                break;
            }

            let jobs = store.list_jobs(Some(state), remaining)?;
            for job in jobs {
                let project_count = project_counts.entry(job.project_id.clone()).or_default();
                if *project_count >= self.config.max_jobs_per_project {
                    continue;
                }
                if self.is_backing_off(&job.job_id) {
                    continue;
                }
                self.enqueue(&job.job_id)?;
                *project_count += 1;
                enqueued += 1;
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }

        Ok(enqueued)
    }

    pub fn run_once(&self) -> SchedulerReport {
        let maybe_job = {
            let mut receiver = self.receiver.lock().expect("scheduler receiver poisoned");
            receiver.try_recv().ok()
        };

        let Some(job) = maybe_job else {
            return SchedulerReport::default();
        };

        let reservation = match self.reserve_dispatch_target(
            &job_input_text(job.metadata.as_deref()),
            job.provider_id.as_deref(),
            job.model_id.as_deref(),
            job.route_policy.as_deref(),
            512,
            Some(&job.job_id),
        ) {
            Ok(reservation) => reservation,
            Err(backoff) => {
                if let Some(retry_after_ms) = backoff.retry_after_ms {
                    self.defer_job(&job.job_id, retry_after_ms);
                    self.record_waiting_rate_limit_event(&job.job_id, retry_after_ms);
                }
                let mut report = SchedulerReport::default();
                report.record_outcome(&backoff.outcome);
                if backoff.retry_after_ms.is_some() {
                    report.waiting_rate_limit += 1;
                }
                return report;
            }
        };

        let mut report = SchedulerReport {
            recovered: 1,
            queued: 1,
            started: 1,
            ..SchedulerReport::default()
        };

        let store = JobStore::new(self.db.conn());
        let recovered_message = if job.state == "running" {
            "Running job recovered from previous scheduler tick"
        } else {
            let _ = store.update_job_state(&job.job_id, "running");
            "Queued job recovered from previous scheduler tick"
        };
        let _ = store.insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            &job.job_id,
            "recovered",
            recovered_message,
            None,
        );

        if WorkerRuntime::complete_single_with_registry(
            &self.db,
            &job.job_id,
            &self.provider_registry,
            &self.policy,
        ) {
            report.record_outcome(&WorkerOutcome::Done);
        } else {
            let state = store
                .get_job(&job.job_id)
                .ok()
                .flatten()
                .map(|row| row.state)
                .unwrap_or_else(|| "unknown".to_string());
            if state == "failed" {
                report.record_outcome(&WorkerOutcome::Failed);
            } else {
                report.record_outcome(&WorkerOutcome::Skipped);
            }
        }

        if let Some(reservation) = reservation {
            self.release_reservation(&reservation);
        }

        report
    }

    pub fn run_until_idle(&self, max_iterations: usize) -> SchedulerReport {
        let mut aggregate = SchedulerReport::default();

        for _ in 0..max_iterations {
            let report = self.run_once();
            let idle = report.started == 0
                && report.completed == 0
                && report.failed == 0
                && report.skipped == 0
                && report.rate_limited == 0
                && report.waiting_rate_limit == 0;
            aggregate.absorb(&report);
            if report.started == 0 {
                if idle {
                    break;
                }
                continue;
            }
        }

        aggregate
    }

    pub fn shutdown(&self) {
        self.is_shutdown.store(true, Ordering::SeqCst);
        let mut receiver = self.receiver.lock().expect("scheduler receiver poisoned");
        receiver.close();
    }

    pub fn run_with_route<T, E, F>(
        &self,
        input_text: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        route_policy: Option<&str>,
        estimated_output_tokens: u64,
        run: F,
    ) -> Result<T, RoutedDispatchError<E>>
    where
        F: FnOnce(&ProviderId, &ModelId) -> Result<T, E>,
    {
        let reserved = self
            .reserve_dispatch_target(
                input_text,
                provider_id,
                model_id,
                route_policy,
                estimated_output_tokens,
                None,
            )
            .map_err(|backoff| {
                RoutedDispatchError::Dispatch(adapter_error_from_backoff(backoff))
            })?;

        let Some(reserved) = reserved else {
            return Err(RoutedDispatchError::Dispatch(AdapterError::ProviderError(
                "no usable provider route".to_string(),
            )));
        };

        let result =
            run(&reserved.provider_id, &reserved.model_id).map_err(RoutedDispatchError::Execute);
        self.release_reservation(&reserved);
        result
    }
}

#[derive(Debug, Clone)]
struct ReservedDispatch {
    reservation_id: uuid::Uuid,
    provider_id: ProviderId,
    model_id: ModelId,
}

#[derive(Debug, Clone, Copy)]
struct BackoffDecision {
    outcome: WorkerOutcome,
    retry_after_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SchedulerConfigError {
    #[error("queue_capacity must be greater than zero")]
    ZeroQueueCapacity,
    #[error("max_active_jobs must be greater than zero")]
    ZeroMaxActiveJobs,
    #[error("max_jobs_per_project must be greater than zero")]
    ZeroMaxJobsPerProject,
    #[error("max_attempts must be greater than zero")]
    ZeroMaxAttempts,
}

#[derive(Debug, thiserror::Error)]
pub enum SchedulerError {
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
    #[error(transparent)]
    Timestamp(#[from] chrono::ParseError),
    #[error("job not found: {0}")]
    JobNotFound(String),
    #[error("scheduler queue is full for job {0}")]
    QueueFull(String),
    #[error("scheduler queue is closed for job {0}")]
    QueueClosed(String),
    #[error("scheduler is shut down")]
    Shutdown,
}

fn parse_sqlite_timestamp(value: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
    let with_timezone = format!("{}Z", value.replace(' ', "T"));
    DateTime::parse_from_rfc3339(&with_timezone).map(|ts| ts.with_timezone(&Utc))
}

impl WorkerScheduler {
    fn reserve_dispatch_target(
        &self,
        input_text: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
        route_policy: Option<&str>,
        estimated_output_tokens: u64,
        job_id: Option<&str>,
    ) -> Result<Option<ReservedDispatch>, BackoffDecision> {
        let estimated_input_tokens = ContextFitter::estimate_tokens(input_text);
        let mut oracle = self.oracle.lock().expect("scheduler oracle poisoned");

        let selected = if let (Some(provider_id), Some(model_id)) = (provider_id, model_id) {
            let provider_id = ProviderId::new(provider_id.to_string());
            let decision = oracle.can_dispatch(
                &self.provider_registry,
                &provider_id,
                estimated_input_tokens,
                estimated_output_tokens,
            );
            if !decision.allowed {
                return Err(backoff_for_decision(decision));
            }
            Some((provider_id, ModelId::new(model_id.to_string())))
        } else {
            let route_policy = route_policy_for_job(route_policy);
            RouteBrain::select_candidates(
                &self.provider_registry,
                &oracle,
                estimated_input_tokens,
                estimated_output_tokens,
                &route_policy,
            )
            .into_iter()
            .next()
            .map(|candidate| (candidate.provider_id, candidate.model_id))
        };

        let Some((provider_id, model_id)) = selected else {
            return Ok(None);
        };

        let reservation = oracle.reserve_capacity(
            job_id.map(parse_job_id).unwrap_or_default(),
            provider_id.clone(),
            estimated_input_tokens,
            estimated_output_tokens,
        );

        Ok(Some(ReservedDispatch {
            reservation_id: reservation.reservation_id,
            provider_id,
            model_id,
        }))
    }

    fn release_reservation(&self, reserved: &ReservedDispatch) {
        self.oracle
            .lock()
            .expect("scheduler oracle poisoned")
            .release_reservation(reserved.reservation_id);
    }

    fn is_backing_off(&self, job_id: &str) -> bool {
        self.backoff_until
            .lock()
            .expect("scheduler backoff poisoned")
            .get(job_id)
            .map(|until| *until > Utc::now())
            .unwrap_or(false)
    }

    fn defer_job(&self, job_id: &str, retry_after_ms: u64) {
        self.backoff_until
            .lock()
            .expect("scheduler backoff poisoned")
            .insert(
                job_id.to_string(),
                Utc::now() + chrono::Duration::milliseconds(retry_after_ms as i64),
            );
    }

    fn record_waiting_rate_limit_event(&self, job_id: &str, retry_after_ms: u64) {
        let message = format!("waiting for provider capacity retry_after_ms={retry_after_ms}");
        let metadata = serde_json::json!({ "retry_after_ms": retry_after_ms }).to_string();
        let _ = JobStore::new(self.db.conn()).insert_job_event(
            &uuid::Uuid::new_v4().to_string(),
            job_id,
            "waiting_rate_limit",
            &message,
            Some(&metadata),
        );
    }
}

fn parse_job_id(job_id: &str) -> JobId {
    uuid::Uuid::parse_str(job_id)
        .map(JobId::from)
        .unwrap_or_default()
}

fn adapter_error_from_backoff(backoff: BackoffDecision) -> AdapterError {
    match backoff.outcome {
        WorkerOutcome::RateLimited => AdapterError::RateLimited {
            retry_after_secs: backoff.retry_after_ms.map(|ms| ms.div_ceil(1000)),
            rate_limits: None,
        },
        WorkerOutcome::Skipped => {
            AdapterError::ProviderError("scheduler route skipped".to_string())
        }
        WorkerOutcome::Cancelled => {
            AdapterError::ProviderError("scheduler route cancelled".to_string())
        }
        WorkerOutcome::Failed | WorkerOutcome::Done => {
            AdapterError::ProviderError("scheduler route unavailable".to_string())
        }
    }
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

fn backoff_for_decision(decision: cortex_core::types::DispatchDecision) -> BackoffDecision {
    match decision.deny_reason {
        Some(
            DenyReason::Cooldown
            | DenyReason::MaxParallelExhausted
            | DenyReason::RpmExhausted
            | DenyReason::RpdExhausted
            | DenyReason::TpmExhausted
            | DenyReason::TpdExhausted,
        ) => BackoffDecision {
            outcome: WorkerOutcome::RateLimited,
            retry_after_ms: decision.recommended_retry_after_ms.or(Some(5_000)),
        },
        _ => BackoffDecision {
            outcome: WorkerOutcome::Skipped,
            retry_after_ms: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use cortex_core::types::{
        LimitConfig, ModelConfig, ModelId, ProviderClass, ProviderConfig, ProviderId, ProviderKind,
    };

    use super::*;

    #[test]
    fn test_scheduler_config_default_is_sane() {
        let config = SchedulerConfig::default();

        assert_eq!(config.queue_capacity, 64);
        assert_eq!(config.max_active_jobs, 4);
        assert_eq!(config.max_jobs_per_project, 2);
        assert_eq!(config.default_poll_after_ms, 100);
        assert_eq!(config.max_attempts, 5);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_scheduler_config_rejects_zero_queue_capacity() {
        let config = SchedulerConfig {
            queue_capacity: 0,
            ..SchedulerConfig::default()
        };

        assert_eq!(
            config.validate().unwrap_err(),
            SchedulerConfigError::ZeroQueueCapacity
        );
    }

    #[test]
    fn test_scheduler_report_aggregation_works() {
        let mut left = SchedulerReport {
            queued: 1,
            started: 1,
            ..SchedulerReport::default()
        };
        left.record_outcome(&WorkerOutcome::Done);
        left.record_outcome(&WorkerOutcome::RateLimited);

        let mut right = SchedulerReport {
            queued: 2,
            started: 2,
            ..SchedulerReport::default()
        };
        right.record_outcome(&WorkerOutcome::Failed);
        right.record_outcome(&WorkerOutcome::Skipped);

        left.absorb(&right);

        assert_eq!(left.queued, 3);
        assert_eq!(left.started, 3);
        assert_eq!(left.completed, 1);
        assert_eq!(left.failed, 1);
        assert_eq!(left.recovered, 0);
        assert_eq!(left.skipped, 1);
        assert_eq!(left.rate_limited, 1);
        assert_eq!(left.waiting_rate_limit, 0);
        assert_eq!(
            left.to_json()["rate_limited"],
            serde_json::json!(left.rate_limited)
        );
    }

    #[test]
    fn test_scheduler_enqueue_respects_bounded_capacity() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "job-1");
        insert_route_job(&store, "job-2");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig {
                queue_capacity: 1,
                ..SchedulerConfig::default()
            },
            db,
            ProviderRegistry::new(),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        scheduler.enqueue("job-1").unwrap();

        let err = scheduler.enqueue("job-2").unwrap_err();
        assert!(matches!(err, SchedulerError::QueueFull(job_id) if job_id == "job-2"));
    }

    #[test]
    fn test_scheduler_run_until_idle_completes_mock_job() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "job-1");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        scheduler.enqueue("job-1").unwrap();
        let report = scheduler.run_until_idle(4);

        assert_eq!(report.recovered, 1);
        assert_eq!(report.started, 1);
        assert_eq!(report.completed, 1);
        assert_eq!(report.failed, 0);
        assert_eq!(report.skipped, 0);
    }

    #[test]
    fn test_scheduler_enqueue_pending_prioritizes_running_before_queued() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_job(&store, "job-running", "running");
        insert_job(&store, "job-queued", "queued");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig {
                queue_capacity: 2,
                ..SchedulerConfig::default()
            },
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert_eq!(scheduler.enqueue_pending(2).unwrap(), 2);

        let first = scheduler.run_once();
        let second = scheduler.run_once();

        assert_eq!(first.completed, 1);
        assert_eq!(second.completed, 1);
    }

    #[test]
    fn test_scheduler_enqueue_pending_respects_project_fairness_cap() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_project_job(&store, "job-a1", "project-a");
        insert_project_job(&store, "job-a2", "project-a");
        insert_project_job(&store, "job-b1", "project-b");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig {
                queue_capacity: 3,
                max_jobs_per_project: 1,
                ..SchedulerConfig::default()
            },
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert_eq!(scheduler.enqueue_pending(3).unwrap(), 2);

        let report = scheduler.run_until_idle(3);
        assert_eq!(report.completed, 2);
    }

    #[test]
    fn test_scheduler_shutdown_rejects_new_work() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "job-1");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            db,
            ProviderRegistry::new(),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        scheduler.shutdown();

        assert!(matches!(
            scheduler.enqueue("job-1"),
            Err(SchedulerError::Shutdown)
        ));
    }

    #[test]
    fn test_scheduler_releases_provider_reservation_after_dispatch() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_job_with_provider(&store, "job-1", "queued", Some("mock"), Some("mock-model"));

        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        scheduler.enqueue("job-1").unwrap();
        let report = scheduler.run_until_idle(1);

        assert_eq!(report.completed, 1);
        assert_eq!(
            scheduler
                .oracle
                .lock()
                .unwrap()
                .active_reservation_count_for_provider(&ProviderId::new("mock")),
            0
        );
    }

    #[test]
    fn test_scheduler_run_with_route_reuses_reservation_logic() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        let mut selected: Option<(ProviderId, ModelId)> = None;
        let result = scheduler
            .run_with_route(
                "route test input",
                Some("mock"),
                Some("mock-model"),
                Some("auto"),
                64,
                |provider_id, model_id| {
                    selected = Some((provider_id.clone(), model_id.clone()));
                    Ok::<_, ()>("done")
                },
            )
            .unwrap();

        assert_eq!(result, "done");
        assert_eq!(
            selected,
            Some((ProviderId::new("mock"), ModelId::new("mock-model")))
        );
        assert_eq!(
            scheduler
                .oracle
                .lock()
                .unwrap()
                .active_reservation_count_for_provider(&ProviderId::new("mock")),
            0
        );
    }

    #[test]
    fn test_scheduler_records_waiting_rate_limit_and_skips_until_backoff_expires() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_job_with_provider(&store, "job-1", "queued", Some("mock"), Some("mock-model"));

        let scheduler = WorkerScheduler::new(
            SchedulerConfig::default(),
            db,
            route_registry(vec![route_provider_with_parallel(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
                0,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        scheduler.enqueue("job-1").unwrap();
        let report = scheduler.run_until_idle(1);

        assert_eq!(report.rate_limited, 1);
        assert_eq!(report.waiting_rate_limit, 1);
        assert!(scheduler.is_backing_off("job-1"));
        assert_eq!(scheduler.enqueue_pending(1).unwrap(), 0);
        assert_eq!(
            JobStore::new(scheduler.db.conn())
                .list_job_events("job-1", 10)
                .unwrap()
                .into_iter()
                .filter(|event| event.event_type == "waiting_rate_limit")
                .count(),
            1
        );
    }

    #[test]
    fn test_scheduler_run_until_idle_respects_iteration_budget() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "job-1");
        insert_route_job(&store, "job-2");
        insert_route_job(&store, "job-3");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig {
                queue_capacity: 3,
                max_jobs_per_project: 3,
                ..SchedulerConfig::default()
            },
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        assert_eq!(scheduler.enqueue_pending(3).unwrap(), 3);
        let report = scheduler.run_until_idle(1);
        assert_eq!(report.completed, 1);

        let remaining = JobStore::new(scheduler.db.conn())
            .list_jobs(Some("queued"), 10)
            .unwrap();
        assert_eq!(remaining.len(), 2);
    }

    #[test]
    fn test_scheduler_enqueue_pending_caps_to_queue_capacity() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let store = JobStore::new(db.conn());
        insert_route_job(&store, "job-1");
        insert_route_job(&store, "job-2");
        insert_route_job(&store, "job-3");

        let scheduler = WorkerScheduler::new(
            SchedulerConfig {
                queue_capacity: 2,
                ..SchedulerConfig::default()
            },
            db,
            route_registry(vec![route_provider(
                "mock",
                "mock-model",
                ProviderKind::Mock,
                ProviderClass::FreeCloud,
            )]),
            ProviderExecutionPolicy::default(),
        )
        .unwrap();

        let seeded = scheduler.enqueue_pending(10).unwrap();
        assert_eq!(seeded, 2);
    }

    fn insert_route_job(store: &JobStore, job_id: &str) {
        insert_job(store, job_id, "queued");
    }

    fn insert_project_job(store: &JobStore, job_id: &str, project_id: &str) {
        store
            .insert_job(
                job_id,
                project_id,
                "worker.answer_simple",
                "hash",
                "queued",
                "normal",
                None,
                None,
                Some("auto"),
                Some(&serde_json::json!({"input": "route test input"}).to_string()),
            )
            .unwrap();
    }

    fn insert_job(store: &JobStore, job_id: &str, state: &str) {
        insert_job_with_provider(store, job_id, state, None, None);
    }

    fn insert_job_with_provider(
        store: &JobStore,
        job_id: &str,
        state: &str,
        provider_id: Option<&str>,
        model_id: Option<&str>,
    ) {
        store
            .insert_job(
                job_id,
                "proj",
                "worker.answer_simple",
                "hash",
                state,
                "normal",
                provider_id,
                model_id,
                Some("auto"),
                Some(&serde_json::json!({"input": "route test input"}).to_string()),
            )
            .unwrap();
    }

    fn route_registry(providers: Vec<ProviderConfig>) -> ProviderRegistry {
        let mut registry = ProviderRegistry::new();
        registry.load_configs(providers);
        registry
    }

    fn route_provider(
        provider_id: &str,
        model_id: &str,
        kind: ProviderKind,
        class: ProviderClass,
    ) -> ProviderConfig {
        route_provider_with_parallel(provider_id, model_id, kind, class, 1)
    }

    fn route_provider_with_parallel(
        provider_id: &str,
        model_id: &str,
        kind: ProviderKind,
        class: ProviderClass,
        max_parallel: u32,
    ) -> ProviderConfig {
        ProviderConfig {
            provider_id: ProviderId::new(provider_id),
            kind: kind.clone(),
            class,
            display_name: provider_id.to_string(),
            base_url: None,
            api_key_env: None,
            models: vec![ModelConfig {
                model_id: ModelId::new(model_id),
                kind: kind.clone(),
                class,
                limits: LimitConfig {
                    context_window: Some(65_536),
                    max_output_tokens: Some(2_048),
                    max_parallel: Some(max_parallel),
                    ..Default::default()
                },
                supports_tools: false,
                tags: vec![],
                metadata: HashMap::new(),
            }],
            limits: LimitConfig {
                context_window: Some(65_536),
                max_output_tokens: Some(2_048),
                max_parallel: Some(max_parallel),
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
}
