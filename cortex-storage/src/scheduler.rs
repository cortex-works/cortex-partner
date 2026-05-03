use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::db::JobRow;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerJob {
    pub job_id: String,
    pub project_id: String,
    pub tool_id: String,
    pub route_policy: Option<String>,
    pub priority: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<&JobRow> for WorkerJob {
    type Error = chrono::ParseError;

    fn try_from(value: &JobRow) -> Result<Self, Self::Error> {
        Ok(Self {
            job_id: value.job_id.clone(),
            project_id: value.project_id.clone(),
            tool_id: value.tool_id.clone(),
            route_policy: value.route_policy.clone(),
            priority: value.priority.clone(),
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

fn parse_sqlite_timestamp(value: &str) -> Result<DateTime<Utc>, chrono::ParseError> {
    let with_timezone = format!("{}Z", value.replace(' ', "T"));
    DateTime::parse_from_rfc3339(&with_timezone).map(|ts| ts.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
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
        assert_eq!(left.skipped, 1);
        assert_eq!(left.rate_limited, 1);
    }
}
