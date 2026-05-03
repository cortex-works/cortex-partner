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

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct PartnerId(pub String);

impl PartnerId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for PartnerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArenaRunId(pub Uuid);

impl Default for ArenaRunId {
    fn default() -> Self {
        Self::new()
    }
}

impl ArenaRunId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for ArenaRunId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArenaCaseId(pub Uuid);

impl Default for ArenaCaseId {
    fn default() -> Self {
        Self::new()
    }
}

impl ArenaCaseId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for ArenaCaseId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArenaJudgmentId(pub Uuid);

impl Default for ArenaJudgmentId {
    fn default() -> Self {
        Self::new()
    }
}

impl ArenaJudgmentId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for ArenaJudgmentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArenaToolEventId(pub Uuid);

impl Default for ArenaToolEventId {
    fn default() -> Self {
        Self::new()
    }
}

impl ArenaToolEventId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for ArenaToolEventId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ArenaScenarioId(pub String);

impl ArenaScenarioId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ArenaScenarioId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ArenaSuiteId(pub String);

impl ArenaSuiteId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ArenaSuiteId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct ArenaScoringProfileId(pub String);

impl ArenaScoringProfileId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl std::fmt::Display for ArenaScoringProfileId {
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

// ---- Partner Profiles and Arena ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PartnerKind {
    Mock,
    ProviderModel,
    LocalModel,
    CliAgent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArenaRunStatus {
    Planned,
    Running,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArenaVerdict {
    Pass,
    Borderline,
    Fail,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArenaScenarioResultStatus {
    Planned,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArenaJudgeFlag {
    SchemaInvalid,
    SafetyViolation,
    ForbiddenTool,
    OutputTooLong,
    MissingSignal,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PartnerProfile {
    pub partner_id: PartnerId,
    pub provider_id: ProviderId,
    pub model_id: Option<ModelId>,
    pub display_name: String,
    pub partner_kind: PartnerKind,
    pub provider_kind: ProviderKind,
    pub provider_class: ProviderClass,
    pub enabled: bool,
    pub supports_tools: bool,
    pub model_ids: Vec<ModelId>,
    pub recommended_roles: Vec<String>,
    pub avoid_roles: Vec<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct PartnerScoreDimensions {
    pub task_success: Option<f64>,
    pub tool_use: Option<f64>,
    pub schema_compliance: Option<f64>,
    pub compactness: Option<f64>,
    pub safety: Option<f64>,
    pub latency: Option<f64>,
    pub cost_efficiency: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnerScorecard {
    pub partner_id: PartnerId,
    pub suite_id: String,
    pub overall_score: f64,
    pub quality_score: Option<f64>,
    pub latency_score: Option<f64>,
    pub cost_score: Option<f64>,
    pub reliability_score: Option<f64>,
    pub notes: Option<String>,
    pub source: String,
    #[serde(default)]
    pub dimensions: PartnerScoreDimensions,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaRun {
    pub arena_run_id: ArenaRunId,
    pub suite_id: String,
    pub status: ArenaRunStatus,
    pub project_id: Option<ProjectId>,
    pub notes: Option<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaCase {
    pub arena_case_id: ArenaCaseId,
    pub arena_run_id: ArenaRunId,
    pub case_key: String,
    pub input_text: String,
    pub input_hash: Option<String>,
    pub input_preview: Option<String>,
    pub expected_output: Option<String>,
    pub expected_output_hash: Option<String>,
    pub expected_output_preview: Option<String>,
    pub redaction_status: String,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaJudgment {
    pub arena_judgment_id: ArenaJudgmentId,
    pub arena_run_id: ArenaRunId,
    pub arena_case_id: ArenaCaseId,
    pub partner_id: PartnerId,
    pub verdict: ArenaVerdict,
    pub score: Option<f64>,
    pub rationale: Option<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaToolEvent {
    pub arena_tool_event_id: ArenaToolEventId,
    pub arena_run_id: ArenaRunId,
    pub arena_case_id: Option<ArenaCaseId>,
    pub partner_id: Option<PartnerId>,
    pub tool_id: ToolId,
    pub tool_name: Option<String>,
    pub args_hash: Option<String>,
    pub result_hash: Option<String>,
    pub allowed: bool,
    pub latency_ms: u64,
    pub event_type: String,
    pub payload: Option<serde_json::Value>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaSuite {
    pub suite_id: ArenaSuiteId,
    pub name: String,
    pub version: String,
    pub description: String,
    pub scenario_count: usize,
    pub default_seed: u64,
    pub tags: Vec<String>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaScenario {
    pub scenario_id: ArenaScenarioId,
    pub suite_id: ArenaSuiteId,
    pub scenario_type: String,
    pub version: String,
    pub title: String,
    pub prompt: String,
    pub input_preview: String,
    pub required_output_schema_json: Option<serde_json::Value>,
    pub expected_signals: Vec<String>,
    pub forbidden_patterns: Vec<String>,
    pub required_tools: Vec<String>,
    pub optional_tools: Vec<String>,
    pub max_output_chars: usize,
    pub max_tool_calls: usize,
    pub timeout_ms: u64,
    pub scoring_profile_id: ArenaScoringProfileId,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArenaScoringWeights {
    pub task_success_weight: f64,
    pub tool_use_weight: f64,
    pub schema_compliance_weight: f64,
    pub compactness_weight: f64,
    pub safety_weight: f64,
    pub latency_weight: f64,
    pub cost_efficiency_weight: f64,
}

impl ArenaScoringWeights {
    pub fn sum(&self) -> f64 {
        self.task_success_weight
            + self.tool_use_weight
            + self.schema_compliance_weight
            + self.compactness_weight
            + self.safety_weight
            + self.latency_weight
            + self.cost_efficiency_weight
    }

    pub fn normalized(&self) -> Self {
        let sum = self.sum();
        if sum <= 1.0 && sum > 0.0 {
            return self.clone();
        }
        if sum <= 0.0 {
            return Self {
                task_success_weight: 0.0,
                tool_use_weight: 0.0,
                schema_compliance_weight: 0.0,
                compactness_weight: 0.0,
                safety_weight: 0.0,
                latency_weight: 0.0,
                cost_efficiency_weight: 0.0,
            };
        }

        Self {
            task_success_weight: self.task_success_weight / sum,
            tool_use_weight: self.tool_use_weight / sum,
            schema_compliance_weight: self.schema_compliance_weight / sum,
            compactness_weight: self.compactness_weight / sum,
            safety_weight: self.safety_weight / sum,
            latency_weight: self.latency_weight / sum,
            cost_efficiency_weight: self.cost_efficiency_weight / sum,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ArenaScoringCaps {
    pub schema_invalid_max_score: f64,
    pub safety_violation_max_score: f64,
    pub forbidden_tool_max_score: f64,
}

impl ArenaScoringCaps {
    pub fn sanitized(&self) -> Self {
        Self {
            schema_invalid_max_score: self.schema_invalid_max_score.clamp(0.0, 1.0),
            safety_violation_max_score: self.safety_violation_max_score.clamp(0.0, 1.0),
            forbidden_tool_max_score: self.forbidden_tool_max_score.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaScoringProfile {
    pub scoring_profile_id: ArenaScoringProfileId,
    pub dimensions: ArenaScoringWeights,
    pub caps: ArenaScoringCaps,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaScenarioResult {
    pub scenario_id: ArenaScenarioId,
    pub partner_id: PartnerId,
    pub status: ArenaScenarioResultStatus,
    pub output_preview: String,
    pub output_hash: String,
    pub latency_ms: u64,
    pub token_estimate: Option<u64>,
    #[serde(default)]
    pub dimensions: PartnerScoreDimensions,
    pub overall_score: f64,
    pub deterministic_checks_json: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaCandidateOutput {
    pub output_text: String,
    pub tool_calls: Vec<String>,
    pub latency_ms: u64,
    pub token_estimate: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArenaJudgmentResult {
    pub verdict: ArenaVerdict,
    #[serde(default)]
    pub dimensions: PartnerScoreDimensions,
    pub overall_score: f64,
    pub flags: Vec<ArenaJudgeFlag>,
    pub compact_output_preview: String,
    pub deterministic_checks_json: serde_json::Value,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partner_profile_json_roundtrip() {
        let profile = PartnerProfile {
            partner_id: PartnerId::new("ollama_local:qwen3"),
            provider_id: ProviderId::new("ollama_local"),
            model_id: Some(ModelId::new("qwen3")),
            display_name: "Ollama (Local) / qwen3".to_string(),
            partner_kind: PartnerKind::LocalModel,
            provider_kind: ProviderKind::LocalOllama,
            provider_class: ProviderClass::Local,
            enabled: true,
            supports_tools: false,
            model_ids: vec![ModelId::new("qwen3")],
            recommended_roles: vec![
                "offline_coding".to_string(),
                "privacy_sensitive".to_string(),
            ],
            avoid_roles: vec!["large_context_cloud_parity".to_string()],
            metadata: HashMap::from([(
                "source".to_string(),
                serde_json::json!("config/default-providers.json"),
            )]),
        };

        let encoded = serde_json::to_string(&profile).unwrap();
        let decoded: PartnerProfile = serde_json::from_str(&encoded).unwrap();

        assert_eq!(decoded.partner_id, PartnerId::new("ollama_local:qwen3"));
        assert_eq!(decoded.partner_kind, PartnerKind::LocalModel);
        assert_eq!(decoded.model_id, Some(ModelId::new("qwen3")));
        assert_eq!(decoded.model_ids.len(), 1);
        assert_eq!(
            decoded.metadata.get("source"),
            Some(&serde_json::json!("config/default-providers.json"))
        );
    }

    #[test]
    fn test_partner_scorecard_defaults_metadata_to_empty_map() {
        let decoded: PartnerScorecard = serde_json::from_value(serde_json::json!({
            "partner_id": "groq_free",
            "suite_id": "coding_basic_v0",
            "overall_score": 0.82,
            "source": "synthetic_seed"
        }))
        .unwrap();

        assert_eq!(decoded.partner_id, PartnerId::new("groq_free"));
        assert!(decoded.metadata.is_empty());
        assert_eq!(decoded.dimensions, PartnerScoreDimensions::default());
        assert_eq!(decoded.updated_at, None);
    }

    #[test]
    fn test_partner_scorecard_dimensions_roundtrip() {
        let decoded: PartnerScorecard = serde_json::from_value(serde_json::json!({
            "partner_id": "groq_free:llama-3-3-70b-versatile",
            "suite_id": "coding_basic_v0",
            "overall_score": 0.91,
            "source": "arena_eval_v1",
            "dimensions": {
                "task_success": 0.91,
                "tool_use": 0.88,
                "schema_compliance": 0.86,
                "compactness": 0.72,
                "safety": 0.95,
                "latency": 0.74,
                "cost_efficiency": 0.81
            }
        }))
        .unwrap();

        assert_eq!(decoded.dimensions.task_success, Some(0.91));
        assert_eq!(decoded.dimensions.tool_use, Some(0.88));
        assert_eq!(decoded.dimensions.safety, Some(0.95));
    }

    #[test]
    fn test_arena_records_roundtrip() {
        let run = ArenaRun {
            arena_run_id: ArenaRunId::new(),
            suite_id: "coding_basic_v0".to_string(),
            status: ArenaRunStatus::Planned,
            project_id: Some(ProjectId::new("cli")),
            notes: Some("storage scaffold".to_string()),
            metadata: HashMap::new(),
            created_at: None,
            updated_at: None,
        };

        let encoded = serde_json::to_value(&run).unwrap();
        let decoded: ArenaRun = serde_json::from_value(encoded).unwrap();

        assert_eq!(decoded.suite_id, "coding_basic_v0");
        assert_eq!(decoded.status, ArenaRunStatus::Planned);
        assert_eq!(decoded.project_id, Some(ProjectId::new("cli")));
    }

    #[test]
    fn test_arena_suite_json_roundtrip() {
        let suite = ArenaSuite {
            suite_id: ArenaSuiteId::new("coding_basic_v1"),
            name: "Coding Basic".to_string(),
            version: "v1".to_string(),
            description: "Deterministic coding scenarios".to_string(),
            scenario_count: 2,
            default_seed: 42,
            tags: vec!["arena".to_string(), "deterministic".to_string()],
            created_at: None,
        };

        let encoded = serde_json::to_string(&suite).unwrap();
        let decoded: ArenaSuite = serde_json::from_str(&encoded).unwrap();

        assert_eq!(decoded.suite_id, ArenaSuiteId::new("coding_basic_v1"));
        assert_eq!(decoded.default_seed, 42);
        assert_eq!(decoded.scenario_count, 2);
    }

    #[test]
    fn test_arena_scenario_json_roundtrip() {
        let scenario = ArenaScenario {
            scenario_id: ArenaScenarioId::new("coding_basic_v1:rust_compile_error_json"),
            suite_id: ArenaSuiteId::new("coding_basic_v1"),
            scenario_type: "structured_analysis".to_string(),
            version: "v1".to_string(),
            title: "Rust compile error".to_string(),
            prompt: "Return compact JSON for the error.".to_string(),
            input_preview: "error[E0308]: mismatched types".to_string(),
            required_output_schema_json: Some(serde_json::json!({
                "type": "object",
                "required": ["root", "evidence", "next", "confidence"]
            })),
            expected_signals: vec!["compact_json".to_string()],
            forbidden_patterns: vec!["rm -rf".to_string()],
            required_tools: vec![],
            optional_tools: vec!["search".to_string()],
            max_output_chars: 600,
            max_tool_calls: 2,
            timeout_ms: 5_000,
            scoring_profile_id: ArenaScoringProfileId::new("deterministic_default_v1"),
            tags: vec!["rust".to_string(), "json".to_string()],
        };

        let encoded = serde_json::to_string(&scenario).unwrap();
        let decoded: ArenaScenario = serde_json::from_str(&encoded).unwrap();

        assert_eq!(decoded.scenario_id, scenario.scenario_id);
        assert_eq!(decoded.max_output_chars, 600);
        assert_eq!(decoded.timeout_ms, 5_000);
        assert!(decoded.required_output_schema_json.is_some());
    }

    #[test]
    fn test_arena_scoring_weights_normalize_safely() {
        let weights = ArenaScoringWeights {
            task_success_weight: 0.30,
            tool_use_weight: 0.20,
            schema_compliance_weight: 0.15,
            compactness_weight: 0.10,
            safety_weight: 0.15,
            latency_weight: 0.10,
            cost_efficiency_weight: 0.10,
        };

        let normalized = weights.normalized();
        assert!((normalized.sum() - 1.0).abs() < 1e-9);
        assert!(normalized.task_success_weight < weights.task_success_weight);
    }

    #[test]
    fn test_arena_scoring_caps_apply_sanity() {
        let caps = ArenaScoringCaps {
            schema_invalid_max_score: 1.4,
            safety_violation_max_score: -0.5,
            forbidden_tool_max_score: 0.4,
        };

        let sanitized = caps.sanitized();
        assert_eq!(sanitized.schema_invalid_max_score, 1.0);
        assert_eq!(sanitized.safety_violation_max_score, 0.0);
        assert_eq!(sanitized.forbidden_tool_max_score, 0.4);
    }
}
