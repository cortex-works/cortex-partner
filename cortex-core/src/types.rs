use std::collections::HashMap;

use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---- Provider Identifiers ----

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ProviderId(pub String);

impl ProviderId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ModelId(pub String);

impl ModelId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ModelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub Uuid);

impl Default for JobId {
    fn default() -> Self {
        Self::new()
    }
}

impl JobId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for JobId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<Uuid> for JobId {
    fn from(u: Uuid) -> Self {
        Self(u)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ProjectId(pub String);

impl ProjectId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ProjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ToolId(pub String);

impl ToolId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ToolId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

// ---- Provider Kind and Class ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Mock,
    OpenAiCompatible,
    LocalOllama,
    LocalLmStudio,
    LocalLlamaCpp,
    LocalVllm,
    Cli,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderClass {
    #[default]
    FreeCloud,
    CheapCloud,
    Local,
    Cli,
    Premium,
}

// ---- Limit Types ----

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LimitConfig {
    pub requests_per_minute: Option<u64>,
    pub requests_per_hour: Option<u64>,
    pub requests_per_day: Option<u64>,
    pub tokens_per_minute: Option<u64>,
    pub tokens_per_day: Option<u64>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub max_parallel: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LimitSource {
    DocsDefault,
    UserOverride,
    RuntimeObserved,
    Estimated,
    CommunityDocsOrUserVerifiedRequired,
}

impl std::fmt::Display for LimitSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            LimitSource::DocsDefault => "docs_default",
            LimitSource::UserOverride => "user_override",
            LimitSource::RuntimeObserved => "runtime_observed",
            LimitSource::Estimated => "estimated",
            LimitSource::CommunityDocsOrUserVerifiedRequired => {
                "community_docs_or_user_verified_required"
            }
        };
        write!(f, "{}", label)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserOverride {
    pub requests_per_minute: Option<u64>,
    pub requests_per_hour: Option<u64>,
    pub requests_per_day: Option<u64>,
    pub tokens_per_minute: Option<u64>,
    pub tokens_per_day: Option<u64>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub max_parallel: Option<u32>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RuntimeObservedLimits {
    pub cooldown_until: Option<DateTime<Utc>>,
    pub rpm_usage: u64,
    pub rpd_usage: u64,
    pub tpm_usage: u64,
    pub tpd_usage: u64,
    pub remaining_requests: Option<u64>,
    pub remaining_tokens: Option<u64>,
    pub reset_requests_at: Option<DateTime<Utc>>,
    pub reset_tokens_at: Option<DateTime<Utc>>,
    pub observed_request_limit: Option<u64>,
    pub observed_token_limit: Option<u64>,
    pub last_reset: Option<DateTime<Utc>>,
    pub consecutive_failures: u32,
    pub last_429_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EffectiveLimits {
    pub requests_per_minute: Option<u64>,
    pub requests_per_hour: Option<u64>,
    pub requests_per_day: Option<u64>,
    pub tokens_per_minute: Option<u64>,
    pub tokens_per_day: Option<u64>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub max_parallel: Option<u32>,
    pub cooldown_until: Option<DateTime<Utc>>,
    pub enabled: bool,
    pub source_label: String,
}

// ---- Provider and Model Config ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub model_id: ModelId,
    pub kind: ProviderKind,
    pub class: ProviderClass,
    pub limits: LimitConfig,
    pub supports_tools: bool,
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub provider_id: ProviderId,
    pub kind: ProviderKind,
    pub class: ProviderClass,
    pub display_name: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub models: Vec<ModelConfig>,
    pub limits: LimitConfig,
    pub privacy_tags: Vec<String>,
    pub enabled: bool,
    pub user_configurable: bool,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderRuntime {
    pub provider_id: ProviderId,
    pub observed: RuntimeObservedLimits,
    pub user_override: Option<UserOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCard {
    pub provider: ProviderConfig,
    pub runtime: Option<ProviderRuntime>,
    pub effective_limits: EffectiveLimits,
}

// ---- Job State Machine ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Reserved,
    Running,
    WaitingRateLimit,
    Retrying,
    FallbackSwitching,
    PartialReady,
    Done,
    Failed,
    Cancelled,
    Expired,
}

impl JobState {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            JobState::Done | JobState::Failed | JobState::Cancelled | JobState::Expired
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum JobPriority {
    Low,
    #[default]
    Normal,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub job_id: JobId,
    pub project_id: ProjectId,
    pub tool_id: ToolId,
    pub input_hash: String,
    pub state: JobState,
    pub priority: JobPriority,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub lease_until: Option<DateTime<Utc>>,
    pub compact_summary: Option<String>,
    pub result_id: Option<Uuid>,
    pub route_policy: Option<String>,
    pub attempts_count: u32,
    pub provider_id: Option<ProviderId>,
    pub model_id: Option<ModelId>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEvent {
    pub event_id: Uuid,
    pub job_id: JobId,
    pub timestamp: DateTime<Utc>,
    pub event_type: String,
    pub compact_message: String,
    pub metadata_json: Option<serde_json::Value>,
}

// ---- Result Types ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    Signal,
    Packet,
    DirectUserOutput,
    ResultPointer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobResult {
    pub result_id: uuid::Uuid,
    pub job_id: JobId,
    pub compact_output: String,
    pub full_output: Option<String>,
    pub output_mode: OutputMode,
    pub token_estimate: Option<u64>,
    pub provider_chain: Vec<ProviderId>,
    pub created_at: DateTime<Utc>,
}

// ---- Dispatch Decision ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DenyReason {
    ProviderDisabled,
    AuthMissing,
    Cooldown,
    RpmExhausted,
    RpdExhausted,
    TpmExhausted,
    TpdExhausted,
    MaxParallelExhausted,
    MaxOutputExceeded,
    ContextTooSmall,
    PrivacyBlocked,
    UnknownLimitConservativeBlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DispatchDecision {
    pub allowed: bool,
    pub deny_reason: Option<DenyReason>,
    pub recommended_retry_after_ms: Option<u64>,
    pub alternative_providers: Vec<ProviderId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reservation {
    pub reservation_id: Uuid,
    pub job_id: JobId,
    pub provider_id: ProviderId,
    pub estimated_input_tokens: u64,
    pub estimated_output_tokens: u64,
    pub reserved_at: DateTime<Utc>,
}

// ---- Model Adapter Types ----

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelRequest {
    pub system: Option<String>,
    pub user: String,
    pub max_output_tokens: Option<u64>,
    pub temperature: Option<f32>,
    pub tool_schemas: Option<serde_json::Value>,
    pub response_schema: Option<serde_json::Value>,
    pub stream: bool,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelResponse {
    pub text: String,
    pub tool_calls: Option<serde_json::Value>,
    pub usage: Option<ModelUsage>,
    pub raw_headers: Option<HashMap<String, String>>,
    pub finish_reason: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterHealth {
    pub provider_id: ProviderId,
    pub healthy: bool,
    pub message: String,
    pub latency_ms: u64,
}

// ---- Route Policy ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoutePolicy {
    #[default]
    Auto,
    FreeFirst,
    LocalFirst,
    PrivacyFirst,
    Fastest,
    ManualOrder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderScore {
    pub provider_id: ProviderId,
    pub model_id: ModelId,
    pub score: f64,
    pub quota_remaining_pct: f64,
    pub latencies_ms: Vec<u64>,
    pub failure_rate: f64,
}

// ---- Config Bundle ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigBundle {
    pub providers: Vec<ProviderConfig>,
    pub default_route_policy: RoutePolicy,
    pub storage_path: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("provider not found: {0}")]
    ProviderNotFound(ProviderId),
    #[error("model not found: {0}")]
    ModelNotFound(ModelId),
    #[error("job not found: {0}")]
    JobNotFound(JobId),
    #[error("config error: {0}")]
    ConfigError(String),
    #[error("limit exceeded: {0:?}")]
    LimitExceeded(DenyReason),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
