use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Utc};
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
    is_shutdown: AtomicBool,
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

        if remaining == 0 {
            return Ok(0);
        }

        for state in ["running", "queued"] {
            if remaining == 0 {
                break;
            }

            let jobs = store.list_jobs(Some(state), remaining)?;
            for job in jobs {
                self.enqueue(&job.job_id)?;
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

        let reservation = match self.reserve_provider_capacity(&job) {
            Ok(reservation) => reservation,
            Err(outcome) => {
                let mut report = SchedulerReport::default();
                report.record_outcome(&outcome);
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
            self.oracle
                .lock()
                .expect("scheduler oracle poisoned")
                .release_reservation(reservation.reservation_id);
        }

        report
    }

    pub fn run_until_idle(&self, max_iterations: usize) -> SchedulerReport {
        let mut aggregate = SchedulerReport::default();

        for _ in 0..max_iterations {
            let report = self.run_once();
            if report.started == 0 {
                break;
            }
            aggregate.absorb(&report);
        }

        aggregate
    }

    pub fn shutdown(&self) {
        self.is_shutdown.store(true, Ordering::SeqCst);
        let mut receiver = self.receiver.lock().expect("scheduler receiver poisoned");
        receiver.close();
    }
}

#[derive(Debug, Clone)]
struct ActiveReservation {
    reservation_id: uuid::Uuid,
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
    fn reserve_provider_capacity(
        &self,
        job: &WorkerJob,
    ) -> Result<Option<ActiveReservation>, WorkerOutcome> {
        let input_text = job_input_text(job.metadata.as_deref());
        let estimated_input_tokens = ContextFitter::estimate_tokens(&input_text);
        let estimated_output_tokens = 512;
        let mut oracle = self.oracle.lock().expect("scheduler oracle poisoned");

        let selected =
            if let (Some(provider_id), Some(model_id)) = (&job.provider_id, &job.model_id) {
                let provider_id = ProviderId::new(provider_id.clone());
                let decision = oracle.can_dispatch(
                    &self.provider_registry,
                    &provider_id,
                    estimated_input_tokens,
                    estimated_output_tokens,
                );
                if !decision.allowed {
                    return Err(outcome_for_deny_reason(decision.deny_reason));
                }
                Some((provider_id, ModelId::new(model_id.clone())))
            } else {
                let route_policy = route_policy_for_job(job.route_policy.as_deref());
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

        let Some((provider_id, _model_id)) = selected else {
            return Ok(None);
        };

        let reservation = oracle.reserve_capacity(
            parse_job_id(&job.job_id),
            provider_id.clone(),
            estimated_input_tokens,
            estimated_output_tokens,
        );

        Ok(Some(ActiveReservation {
            reservation_id: reservation.reservation_id,
        }))
    }
}

fn parse_job_id(job_id: &str) -> JobId {
    uuid::Uuid::parse_str(job_id)
        .map(JobId::from)
        .unwrap_or_default()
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

fn outcome_for_deny_reason(deny_reason: Option<DenyReason>) -> WorkerOutcome {
    match deny_reason {
        Some(
            DenyReason::Cooldown
            | DenyReason::MaxParallelExhausted
            | DenyReason::RpmExhausted
            | DenyReason::RpdExhausted
            | DenyReason::TpmExhausted
            | DenyReason::TpdExhausted,
        ) => WorkerOutcome::RateLimited,
        _ => WorkerOutcome::Skipped,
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

    fn insert_route_job(store: &JobStore, job_id: &str) {
        insert_job(store, job_id, "queued");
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
                    max_parallel: Some(1),
                    ..Default::default()
                },
                supports_tools: false,
                tags: vec![],
                metadata: HashMap::new(),
            }],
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
}
