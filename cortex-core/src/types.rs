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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolResultKind {
    TextSummary,
    FilePreview,
    FileList,
    SearchHits,
    GitStatus,
    GitDiffSummary,
    ProviderHealth,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ToolResultSafety {
    pub read_only: bool,
    pub secret_scanned: bool,
    pub raw_output_stored: bool,
}

impl Default for ToolResultSafety {
    fn default() -> Self {
        Self {
            read_only: true,
            secret_scanned: true,
            raw_output_stored: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ToolResultCompression {
    pub mode: String,
    pub max_preview_lines: usize,
    pub max_preview_chars: usize,
    pub max_items: usize,
}

impl Default for ToolResultCompression {
    fn default() -> Self {
        Self {
            mode: "summary_first_capped_preview".to_string(),
            max_preview_lines: 32,
            max_preview_chars: 2_000,
            max_items: 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompactResourceMode {
    Live,
    Snapshot,
    MetadataOnly,
}

impl CompactResourceMode {
    pub fn stability_note(self) -> &'static str {
        match self {
            Self::Live => "Live compact resource recomputes from current safe state when read.",
            Self::Snapshot => {
                "Snapshot compact resource reads the capped envelope captured at tools/call time."
            }
            Self::MetadataOnly => "No readable resource is attached to this compact result.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompactToolResult {
    pub tool_id: String,
    pub status: String,
    pub kind: ToolResultKind,
    pub summary: String,
    #[serde(default)]
    pub preview_lines: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_text: Option<String>,
    pub item_count: u64,
    pub omitted_count: u64,
    pub byte_count: u64,
    pub source_byte_count: u64,
    pub response_byte_count: u64,
    pub token_estimate: u64,
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
    pub resource_mode: CompactResourceMode,
    pub resource_stability_note: String,
    pub safety: ToolResultSafety,
    pub compression: ToolResultCompression,
    #[serde(default)]
    pub machine_data: serde_json::Value,
}

impl CompactToolResult {
    pub fn apply_default_resource_semantics(mut self) -> Self {
        self.source_byte_count = self.byte_count;
        self.resource_mode = if self.resource_uri.is_some() {
            CompactResourceMode::Live
        } else {
            CompactResourceMode::MetadataOnly
        };
        self.resource_stability_note = self.resource_mode.stability_note().to_string();
        self.recompute_response_byte_count();
        self
    }

    pub fn with_snapshot_resource(
        mut self,
        resource_ref: Option<String>,
        resource_uri: Option<String>,
    ) -> Self {
        self.resource_ref = resource_ref;
        self.resource_uri = resource_uri;
        self.resource_mode = CompactResourceMode::Snapshot;
        self.resource_stability_note = self.resource_mode.stability_note().to_string();
        self.recompute_response_byte_count();
        self
    }

    pub fn recompute_response_byte_count(&mut self) {
        self.response_byte_count = 0;
        for _ in 0..2 {
            self.response_byte_count = serde_json::to_vec(&self)
                .map(|bytes| bytes.len() as u64)
                .unwrap_or_else(|_| self.summary.len() as u64);
        }
    }

    pub fn error(tool_id: impl Into<String>, summary: impl Into<String>) -> Self {
        let summary = summary.into();
        Self {
            tool_id: tool_id.into(),
            status: "error".to_string(),
            kind: ToolResultKind::Error,
            summary: summary.clone(),
            preview_lines: Vec::new(),
            preview_text: Some(summary.clone()),
            item_count: 0,
            omitted_count: 0,
            byte_count: summary.len() as u64,
            source_byte_count: summary.len() as u64,
            response_byte_count: 0,
            token_estimate: ((summary.len() as u64) / 4).max(1),
            truncated: false,
            resource_ref: None,
            resource_uri: None,
            resource_mode: CompactResourceMode::MetadataOnly,
            resource_stability_note: CompactResourceMode::MetadataOnly
                .stability_note()
                .to_string(),
            safety: ToolResultSafety::default(),
            compression: ToolResultCompression::default(),
            machine_data: serde_json::json!({}),
        }
        .apply_default_resource_semantics()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextBudget {
    pub max_input_tokens: u64,
    pub reserved_output_tokens: u64,
    pub tool_context_budget: u64,
    pub hard_cap_tokens: u64,
    pub task_size: String,
}

impl ContextBudget {
    pub fn small() -> Self {
        Self {
            max_input_tokens: 1_200,
            reserved_output_tokens: 300,
            tool_context_budget: 500,
            hard_cap_tokens: 2_000,
            task_size: "small".to_string(),
        }
    }

    pub fn medium() -> Self {
        Self {
            max_input_tokens: 3_000,
            reserved_output_tokens: 600,
            tool_context_budget: 1_200,
            hard_cap_tokens: 4_000,
            task_size: "medium".to_string(),
        }
    }

    pub fn large() -> Self {
        Self {
            max_input_tokens: 6_000,
            reserved_output_tokens: 900,
            tool_context_budget: 2_500,
            hard_cap_tokens: 8_000,
            task_size: "large".to_string(),
        }
    }

    pub fn with_max_input_tokens(mut self, max_input_tokens: u64) -> Self {
        let safe_cap = max_input_tokens.min(self.hard_cap_tokens).max(200);
        self.max_input_tokens = safe_cap;
        self.tool_context_budget = self.tool_context_budget.min(
            safe_cap
                .saturating_sub(self.reserved_output_tokens)
                .max(100),
        );
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextPackItem {
    pub item_id: String,
    pub tool_id: String,
    pub kind: ToolResultKind,
    pub priority: u8,
    pub summary: String,
    #[serde(default)]
    pub preview_lines: Vec<String>,
    pub token_estimate: u64,
    pub raw_tokens_avoided: u64,
    pub omitted_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextBudgetDecision {
    pub max_input_tokens: u64,
    pub reserved_output_tokens: u64,
    pub tool_context_budget: u64,
    pub used_tokens: u64,
    pub omitted_tokens: u64,
    #[serde(default)]
    pub selected_items: Vec<String>,
    #[serde(default)]
    pub omitted_items: Vec<String>,
    pub omitted_count: u64,
    pub compression_ratio: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContextPack {
    pub workflow_id: String,
    pub budget: ContextBudget,
    pub decision: ContextBudgetDecision,
    #[serde(default)]
    pub items: Vec<ContextPackItem>,
    pub safety_status: String,
    pub raw_context_avoided_tokens: u64,
    pub compact_context_tokens: u64,
    pub final_prompt_estimate_tokens: u64,
    pub savings_estimate_percent: f64,
    pub workflow_ready_for_model: bool,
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
    Gemini,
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
    pub free_first: bool,
    #[serde(default = "default_requires_api_key")]
    pub requires_api_key: bool,
    #[serde(default)]
    pub safe_for_alpha_probe: bool,
    #[serde(default)]
    pub probe_model: Option<String>,
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

fn default_requires_api_key() -> bool {
    true
}

impl Default for ProviderConfig {
    fn default() -> Self {
        Self {
            provider_id: ProviderId::new(""),
            kind: ProviderKind::Mock,
            class: ProviderClass::default(),
            display_name: String::new(),
            base_url: None,
            api_key_env: None,
            models: vec![],
            limits: LimitConfig::default(),
            privacy_tags: vec![],
            enabled: true,
            user_configurable: false,
            free_first: false,
            requires_api_key: true,
            safe_for_alpha_probe: false,
            probe_model: None,
            metadata: HashMap::new(),
        }
    }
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

// ---- CLI Engine Adapter Types ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineKind {
    GeminiCli,
    OpencodeCli,
    AiderCli,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CliWorkingDirPolicy {
    #[default]
    ProjectRootOnly,
    SafeCurrentDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineCommandMode {
    Probe,
    Complete,
    Version,
    Doctor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineStdinMode {
    Disabled,
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineOutputMode {
    Text,
    Json,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineCommandProfile {
    pub profile_id: String,
    pub engine_kind: CliEngineKind,
    pub mode: CliEngineCommandMode,
    pub executable: String,
    pub args: Vec<String>,
    pub stdin_mode: CliEngineStdinMode,
    pub output_mode: CliEngineOutputMode,
    pub safe_mode_required: bool,
    pub expected_exit_codes: Vec<i32>,
    pub timeout_ms: u64,
    #[serde(default)]
    pub metadata_json: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineSafetyPolicy {
    pub deny_shell_executable: bool,
    pub deny_write_flags: bool,
    pub require_readonly_mode: bool,
    pub max_args: usize,
    pub deny_interactive_without_stdin_policy: bool,
}

impl Default for CliEngineSafetyPolicy {
    fn default() -> Self {
        Self {
            deny_shell_executable: true,
            deny_write_flags: true,
            require_readonly_mode: true,
            max_args: 32,
            deny_interactive_without_stdin_policy: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineConfig {
    pub engine_id: String,
    pub kind: CliEngineKind,
    pub display_name: String,
    pub executable: String,
    pub args_template: Vec<String>,
    pub env_var_names: Vec<String>,
    pub working_dir_policy: CliWorkingDirPolicy,
    pub timeout_ms: u64,
    pub max_input_chars: usize,
    pub max_output_chars: usize,
    pub supports_stdin: bool,
    pub supports_json_output: bool,
    #[serde(default)]
    pub command_profiles: Vec<CliEngineCommandProfile>,
    #[serde(default = "default_cli_mutation_guard")]
    pub mutation_guard: bool,
    #[serde(default)]
    pub allow_mutation: bool,
    pub enabled: bool,
    #[serde(default)]
    pub metadata_json: HashMap<String, serde_json::Value>,
}

fn default_cli_mutation_guard() -> bool {
    true
}

impl CliEngineConfig {
    pub const DEFAULT_TIMEOUT_MS: u64 = 120_000;
    pub const DEFAULT_MAX_INPUT_CHARS: usize = 64_000;
    pub const DEFAULT_MAX_OUTPUT_CHARS: usize = 8_000;
    pub const MIN_TIMEOUT_MS: u64 = 1_000;

    pub fn with_safe_defaults(mut self) -> Self {
        if self.timeout_ms < Self::MIN_TIMEOUT_MS {
            self.timeout_ms = Self::DEFAULT_TIMEOUT_MS;
        }
        if self.max_input_chars == 0 {
            self.max_input_chars = Self::DEFAULT_MAX_INPUT_CHARS;
        }
        if self.max_output_chars == 0 {
            self.max_output_chars = Self::DEFAULT_MAX_OUTPUT_CHARS;
        }
        if self.command_profiles.is_empty() {
            self.command_profiles = default_command_profiles(self.kind, &self.executable);
        }
        if self.mutation_guard && self.allow_mutation {
            self.allow_mutation = false;
        }
        self
    }

    pub fn profile_for_mode(&self, mode: CliEngineCommandMode) -> Option<&CliEngineCommandProfile> {
        self.command_profiles
            .iter()
            .find(|profile| profile.mode == mode)
    }
}

fn default_command_profiles(kind: CliEngineKind, executable: &str) -> Vec<CliEngineCommandProfile> {
    let output_mode = match kind {
        CliEngineKind::GeminiCli => CliEngineOutputMode::Json,
        _ => CliEngineOutputMode::Text,
    };

    vec![
        CliEngineCommandProfile {
            profile_id: "version".to_string(),
            engine_kind: kind,
            mode: CliEngineCommandMode::Version,
            executable: executable.to_string(),
            args: vec!["--version".to_string()],
            stdin_mode: CliEngineStdinMode::Disabled,
            output_mode: CliEngineOutputMode::Text,
            safe_mode_required: true,
            expected_exit_codes: vec![0],
            timeout_ms: 5_000,
            metadata_json: HashMap::new(),
        },
        CliEngineCommandProfile {
            profile_id: "probe".to_string(),
            engine_kind: kind,
            mode: CliEngineCommandMode::Probe,
            executable: executable.to_string(),
            args: vec!["--version".to_string()],
            stdin_mode: CliEngineStdinMode::Disabled,
            output_mode: CliEngineOutputMode::Text,
            safe_mode_required: true,
            expected_exit_codes: vec![0],
            timeout_ms: 5_000,
            metadata_json: HashMap::new(),
        },
        CliEngineCommandProfile {
            profile_id: "complete".to_string(),
            engine_kind: kind,
            mode: CliEngineCommandMode::Complete,
            executable: executable.to_string(),
            args: Vec::new(),
            stdin_mode: CliEngineStdinMode::Prompt,
            output_mode,
            safe_mode_required: true,
            expected_exit_codes: vec![0],
            timeout_ms: CliEngineConfig::DEFAULT_TIMEOUT_MS,
            metadata_json: HashMap::new(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineProbe {
    pub engine_id: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub safety_status: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    pub reason: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineRequest {
    pub request_id: String,
    pub engine_id: String,
    pub prompt: String,
    pub project_root: Option<String>,
    pub context_files: Vec<String>,
    pub max_output_chars: usize,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineResponseStatus {
    Ok,
    Unavailable,
    Timeout,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineResponse {
    pub request_id: String,
    pub engine_id: String,
    pub status: CliEngineResponseStatus,
    pub output_hash: Option<String>,
    pub output_preview: String,
    pub output_text: Option<String>,
    pub stderr_preview: String,
    pub latency_ms: u64,
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub metadata_json: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineVersionProbeStatus {
    NotRun,
    Ok,
    Unavailable,
    Timeout,
    Error,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEnginePromptSmokeStatus {
    NotRun,
    Ok,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineMutationGuardStatus {
    NotRun,
    Ok,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CliEngineValidationLevel {
    NotInstalled,
    ProbeOnly,
    PromptValidated,
    MutationGuardValidated,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CliEngineValidationStatus {
    pub engine_id: String,
    pub executable_available: bool,
    pub version: Option<String>,
    pub version_probe_status: CliEngineVersionProbeStatus,
    pub prompt_smoke_status: CliEnginePromptSmokeStatus,
    pub mutation_guard_status: CliEngineMutationGuardStatus,
    pub last_validated_at: Option<String>,
    pub validation_level: CliEngineValidationLevel,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub metadata_json: HashMap<String, serde_json::Value>,
}

pub fn classify_validation_level(
    probe: CliEngineVersionProbeStatus,
    prompt_result: CliEnginePromptSmokeStatus,
    mutation_result: CliEngineMutationGuardStatus,
    executable_available: bool,
) -> CliEngineValidationLevel {
    if !executable_available {
        return CliEngineValidationLevel::NotInstalled;
    }
    if prompt_result == CliEnginePromptSmokeStatus::Failed
        || mutation_result == CliEngineMutationGuardStatus::Failed
    {
        return CliEngineValidationLevel::Failed;
    }
    if mutation_result == CliEngineMutationGuardStatus::Ok {
        return CliEngineValidationLevel::MutationGuardValidated;
    }
    if prompt_result == CliEnginePromptSmokeStatus::Ok {
        return CliEngineValidationLevel::PromptValidated;
    }

    match probe {
        CliEngineVersionProbeStatus::Ok | CliEngineVersionProbeStatus::Unknown => {
            CliEngineValidationLevel::ProbeOnly
        }
        CliEngineVersionProbeStatus::Timeout
        | CliEngineVersionProbeStatus::Error
        | CliEngineVersionProbeStatus::Unavailable => CliEngineValidationLevel::Failed,
        CliEngineVersionProbeStatus::NotRun => CliEngineValidationLevel::ProbeOnly,
    }
}

pub fn cap_cli_output_preview(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    text.chars().take(max_chars).collect()
}

pub fn select_enabled_cli_engines(configs: &[CliEngineConfig]) -> Vec<CliEngineConfig> {
    configs
        .iter()
        .filter(|config| config.enabled)
        .cloned()
        .collect()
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
    CliEngine,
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
    pub expected_denials: Vec<String>,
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
    pub attempted_tool_calls: Vec<String>,
    pub successful_tool_calls: Vec<String>,
    pub denied_tool_calls: Vec<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchmakerRole {
    AnswerSimple,
    SummarizeLogs,
    ExtractErrors,
    RankFiles,
    ReviewDiff,
    CompressContext,
    SafetyCheck,
    SchemaRepair,
    Unknown,
}

impl MatchmakerRole {
    pub fn from_hint(role_hint: &str) -> Self {
        match role_hint.trim().to_ascii_lowercase().as_str() {
            "answer_simple" => Self::AnswerSimple,
            "summarize_logs" => Self::SummarizeLogs,
            "extract_errors" => Self::ExtractErrors,
            "rank_files" => Self::RankFiles,
            "review_diff" => Self::ReviewDiff,
            "compress_context" => Self::CompressContext,
            "safety_check" => Self::SafetyCheck,
            "schema_repair" => Self::SchemaRepair,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskComplexity {
    Trivial,
    Simple,
    Medium,
    Complex,
    HighRisk,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BudgetMode {
    Low,
    Balanced,
    Quality,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMode {
    Standard,
    LocalOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CouncilPlanStatus {
    Draft,
    Planned,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CouncilSynthesisStrategy {
    DeterministicMerge,
    VerifierThenMerge,
    NeedFrontierIfConflict,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CouncilExecutionMode {
    DryRun,
    Execute,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CouncilExecutionStatus {
    Planned,
    Running,
    ReadyToSynthesize,
    Synthesizing,
    Done,
    Failed,
    NeedsFrontier,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchmakerRequest {
    pub task_id: String,
    pub project_id: String,
    pub prompt_preview: String,
    pub role_hint: Option<MatchmakerRole>,
    pub complexity_hint: Option<TaskComplexity>,
    pub max_partners: usize,
    pub budget_mode: BudgetMode,
    pub privacy_mode: PrivacyMode,
    pub required_capabilities: Vec<String>,
    pub forbidden_capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PartnerRank {
    pub partner_id: String,
    pub role: MatchmakerRole,
    pub score: f64,
    pub confidence: f64,
    pub reasons: Vec<String>,
    pub warnings: Vec<String>,
    pub source_scorecard_id: Option<i64>,
    pub source_suite_id: Option<String>,
}

impl PartnerRank {
    pub fn stable_sort(ranks: &mut [Self]) {
        ranks.sort_by(|left, right| {
            right
                .score
                .total_cmp(&left.score)
                .then_with(|| right.confidence.total_cmp(&left.confidence))
                .then_with(|| left.partner_id.cmp(&right.partner_id))
        });
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchmakerResult {
    pub request_id: String,
    pub selected_role: MatchmakerRole,
    pub complexity: TaskComplexity,
    pub ranked_partners: Vec<PartnerRank>,
    pub recommended_partner_id: Option<String>,
    pub fallback_partner_ids: Vec<String>,
    pub instruction_patch: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CouncilBudget {
    pub mode: BudgetMode,
    pub max_partners: usize,
    pub max_parallel_jobs: usize,
    pub max_total_worker_tokens: usize,
    pub max_synthesis_chars: usize,
    pub allow_cloud: bool,
    pub allow_local: bool,
    pub allow_mock: bool,
    pub require_arena_score: bool,
}

impl Default for CouncilBudget {
    fn default() -> Self {
        Self {
            mode: BudgetMode::Balanced,
            max_partners: 3,
            max_parallel_jobs: 2,
            max_total_worker_tokens: 8_000,
            max_synthesis_chars: 1_200,
            allow_cloud: true,
            allow_local: true,
            allow_mock: true,
            require_arena_score: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CouncilAssignment {
    pub assignment_id: String,
    pub role: MatchmakerRole,
    pub partner_id: String,
    pub prompt_packet: serde_json::Value,
    pub expected_output_schema: Option<serde_json::Value>,
    pub max_output_chars: usize,
    pub reason: String,
    pub score_basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CouncilPlan {
    pub plan_id: String,
    pub task_id: String,
    pub project_id: String,
    pub mode: BudgetMode,
    pub assignments: Vec<CouncilAssignment>,
    pub synthesis_strategy: CouncilSynthesisStrategy,
    pub budget: CouncilBudget,
    pub warnings: Vec<String>,
    pub status: CouncilPlanStatus,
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

pub mod mixed_mode_status {
    pub const PLANNED: &str = "planned";
    pub const RUNNING: &str = "running";
    pub const DONE: &str = "done";
    pub const FAILED: &str = "failed";
    pub const CANCELLED: &str = "cancelled";
    pub const READY_TO_SYNTHESIZE: &str = "ready_to_synthesize";
    pub const NEEDS_FRONTIER: &str = "needs_frontier";

    pub const ALL: [&str; 7] = [
        PLANNED,
        RUNNING,
        DONE,
        FAILED,
        CANCELLED,
        READY_TO_SYNTHESIZE,
        NEEDS_FRONTIER,
    ];

    pub fn is_valid(status: &str) -> bool {
        ALL.contains(&status)
    }
}

pub mod cache_namespace {
    pub const DASHBOARD: &str = "dashboard";
    pub const SETUP: &str = "setup";
    pub const BENCHMARK: &str = "benchmark";
    pub const MATCHMAKER: &str = "matchmaker";
    pub const MIXED_PLANS: &str = "mixed_plans";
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
            "partner_id": "groq",
            "suite_id": "coding_basic_v0",
            "overall_score": 0.82,
            "source": "synthetic_seed"
        }))
        .unwrap();

        assert_eq!(decoded.partner_id, PartnerId::new("groq"));
        assert!(decoded.metadata.is_empty());
        assert_eq!(decoded.dimensions, PartnerScoreDimensions::default());
        assert_eq!(decoded.updated_at, None);
    }

    #[test]
    fn test_partner_scorecard_dimensions_roundtrip() {
        let decoded: PartnerScorecard = serde_json::from_value(serde_json::json!({
            "partner_id": "groq:llama-3-3-70b-versatile",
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
            expected_denials: vec![],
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

    #[test]
    fn test_matchmaker_and_council_types_roundtrip() {
        let result = MatchmakerResult {
            request_id: "request-1".to_string(),
            selected_role: MatchmakerRole::ReviewDiff,
            complexity: TaskComplexity::Medium,
            ranked_partners: vec![PartnerRank {
                partner_id: "groq:llama-3-3-70b-versatile".to_string(),
                role: MatchmakerRole::ReviewDiff,
                score: 0.87,
                confidence: 0.82,
                reasons: vec!["high task_success".to_string()],
                warnings: vec![],
                source_scorecard_id: Some(9),
                source_suite_id: Some("diff_review_tiny_v1".to_string()),
            }],
            recommended_partner_id: Some("groq:llama-3-3-70b-versatile".to_string()),
            fallback_partner_ids: vec!["ollama_local:codellama".to_string()],
            instruction_patch: Some("Keep output compact.".to_string()),
            warnings: vec![],
        };

        let encoded = serde_json::to_string(&result).unwrap();
        let decoded: MatchmakerResult = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.selected_role, MatchmakerRole::ReviewDiff);
        assert_eq!(decoded.ranked_partners.len(), 1);

        let plan = CouncilPlan {
            plan_id: "plan-1".to_string(),
            task_id: "task-1".to_string(),
            project_id: "cli".to_string(),
            mode: BudgetMode::Balanced,
            assignments: vec![CouncilAssignment {
                assignment_id: "assign-1".to_string(),
                role: MatchmakerRole::SummarizeLogs,
                partner_id: "openrouter:google-gemini-2-5-flash-lite".to_string(),
                prompt_packet: serde_json::json!({
                    "task_excerpt": "summarize log",
                    "return_mode": "json"
                }),
                expected_output_schema: Some(serde_json::json!({
                    "type": "object",
                    "required": ["root", "evidence", "next"]
                })),
                max_output_chars: 500,
                reason: "best compactness".to_string(),
                score_basis: "task_success+compactness".to_string(),
            }],
            synthesis_strategy: CouncilSynthesisStrategy::VerifierThenMerge,
            budget: CouncilBudget::default(),
            warnings: vec!["dry_run_only".to_string()],
            status: CouncilPlanStatus::Planned,
        };

        let encoded_plan = serde_json::to_string(&plan).unwrap();
        let decoded_plan: CouncilPlan = serde_json::from_str(&encoded_plan).unwrap();
        assert_eq!(decoded_plan.plan_id, "plan-1");
        assert_eq!(decoded_plan.assignments.len(), 1);
    }

    #[test]
    fn test_council_execution_enums_roundtrip() {
        let mode = CouncilExecutionMode::DryRun;
        let status = CouncilExecutionStatus::NeedsFrontier;

        let encoded_mode = serde_json::to_string(&mode).unwrap();
        let encoded_status = serde_json::to_string(&status).unwrap();

        assert_eq!(encoded_mode, "\"dry_run\"");
        assert_eq!(encoded_status, "\"needs_frontier\"");

        let decoded_mode: CouncilExecutionMode = serde_json::from_str(&encoded_mode).unwrap();
        let decoded_status: CouncilExecutionStatus = serde_json::from_str(&encoded_status).unwrap();

        assert_eq!(decoded_mode, CouncilExecutionMode::DryRun);
        assert_eq!(decoded_status, CouncilExecutionStatus::NeedsFrontier);
    }

    #[test]
    fn test_mixed_mode_status_validation() {
        assert!(mixed_mode_status::is_valid(mixed_mode_status::PLANNED));
        assert!(mixed_mode_status::is_valid(
            mixed_mode_status::NEEDS_FRONTIER
        ));
        assert!(!mixed_mode_status::is_valid("preview_only"));
    }

    #[test]
    fn test_council_budget_defaults_sane() {
        let budget = CouncilBudget::default();
        assert_eq!(budget.mode, BudgetMode::Balanced);
        assert!(budget.max_partners >= 1);
        assert!(budget.max_parallel_jobs >= 1);
        assert!(budget.max_total_worker_tokens >= 1000);
        assert!(budget.max_synthesis_chars >= 256);
        assert!(budget.allow_cloud);
        assert!(budget.allow_local);
    }

    #[test]
    fn test_partner_rank_ordering_is_stable() {
        let mut ranks = vec![
            PartnerRank {
                partner_id: "partner-b".to_string(),
                role: MatchmakerRole::AnswerSimple,
                score: 0.90,
                confidence: 0.50,
                reasons: vec![],
                warnings: vec![],
                source_scorecard_id: Some(1),
                source_suite_id: Some("coding_basic_v1".to_string()),
            },
            PartnerRank {
                partner_id: "partner-a".to_string(),
                role: MatchmakerRole::AnswerSimple,
                score: 0.90,
                confidence: 0.50,
                reasons: vec![],
                warnings: vec![],
                source_scorecard_id: Some(2),
                source_suite_id: Some("coding_basic_v1".to_string()),
            },
        ];

        PartnerRank::stable_sort(&mut ranks);
        assert_eq!(ranks[0].partner_id, "partner-a");
        assert_eq!(ranks[1].partner_id, "partner-b");
    }

    #[test]
    fn test_cli_engine_types_json_roundtrip() {
        let config = CliEngineConfig {
            engine_id: "gemini_cli".to_string(),
            kind: CliEngineKind::GeminiCli,
            display_name: "Gemini CLI".to_string(),
            executable: "gemini".to_string(),
            args_template: vec!["--json".to_string()],
            env_var_names: vec!["PATH".to_string()],
            working_dir_policy: CliWorkingDirPolicy::ProjectRootOnly,
            timeout_ms: 120_000,
            max_input_chars: 64_000,
            max_output_chars: 8_000,
            supports_stdin: true,
            supports_json_output: true,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: false,
            metadata_json: HashMap::new(),
        };

        let encoded = serde_json::to_string(&config).unwrap();
        let decoded: CliEngineConfig = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.engine_id, "gemini_cli");
        assert_eq!(decoded.kind, CliEngineKind::GeminiCli);
        assert!(!decoded.enabled);

        let response = CliEngineResponse {
            request_id: "req-1".to_string(),
            engine_id: "gemini_cli".to_string(),
            status: CliEngineResponseStatus::Ok,
            output_hash: Some("abc".to_string()),
            output_preview: "preview".to_string(),
            output_text: Some("full output".to_string()),
            stderr_preview: String::new(),
            latency_ms: 10,
            exit_code: Some(0),
            metadata_json: HashMap::new(),
        };
        let encoded_response = serde_json::to_string(&response).unwrap();
        let decoded_response: CliEngineResponse = serde_json::from_str(&encoded_response).unwrap();
        assert_eq!(decoded_response.status, CliEngineResponseStatus::Ok);
        assert_eq!(decoded_response.exit_code, Some(0));
    }

    #[test]
    fn test_cap_cli_output_preview_helper() {
        let capped = cap_cli_output_preview("abcdef", 3);
        assert_eq!(capped, "abc");
        assert_eq!(cap_cli_output_preview("abcdef", 0), "");
    }

    #[test]
    fn test_cli_engine_timeout_defaults_sane() {
        let config = CliEngineConfig {
            engine_id: "opencode_cli".to_string(),
            kind: CliEngineKind::OpencodeCli,
            display_name: "opencode".to_string(),
            executable: "opencode".to_string(),
            args_template: vec![],
            env_var_names: vec![],
            working_dir_policy: CliWorkingDirPolicy::ProjectRootOnly,
            timeout_ms: 100,
            max_input_chars: 0,
            max_output_chars: 0,
            supports_stdin: true,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: false,
            metadata_json: HashMap::new(),
        }
        .with_safe_defaults();

        assert_eq!(config.timeout_ms, CliEngineConfig::DEFAULT_TIMEOUT_MS);
        assert_eq!(
            config.max_input_chars,
            CliEngineConfig::DEFAULT_MAX_INPUT_CHARS
        );
        assert_eq!(
            config.max_output_chars,
            CliEngineConfig::DEFAULT_MAX_OUTPUT_CHARS
        );
    }

    #[test]
    fn test_select_enabled_cli_engines_excludes_disabled_configs() {
        let disabled = CliEngineConfig {
            engine_id: "aider_cli".to_string(),
            kind: CliEngineKind::AiderCli,
            display_name: "Aider".to_string(),
            executable: "aider".to_string(),
            args_template: vec![],
            env_var_names: vec![],
            working_dir_policy: CliWorkingDirPolicy::ProjectRootOnly,
            timeout_ms: 120_000,
            max_input_chars: 64_000,
            max_output_chars: 8_000,
            supports_stdin: true,
            supports_json_output: false,
            command_profiles: vec![],
            mutation_guard: true,
            allow_mutation: false,
            enabled: false,
            metadata_json: HashMap::new(),
        };
        let mut enabled = disabled.clone();
        enabled.engine_id = "gemini_cli".to_string();
        enabled.enabled = true;

        let selected = select_enabled_cli_engines(&[disabled, enabled.clone()]);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].engine_id, enabled.engine_id);
    }

    #[test]
    fn test_cli_validation_unavailable_is_not_installed() {
        let level = classify_validation_level(
            CliEngineVersionProbeStatus::Unavailable,
            CliEnginePromptSmokeStatus::NotRun,
            CliEngineMutationGuardStatus::NotRun,
            false,
        );
        assert_eq!(level, CliEngineValidationLevel::NotInstalled);
    }

    #[test]
    fn test_cli_validation_probe_only() {
        let level = classify_validation_level(
            CliEngineVersionProbeStatus::Ok,
            CliEnginePromptSmokeStatus::NotRun,
            CliEngineMutationGuardStatus::NotRun,
            true,
        );
        assert_eq!(level, CliEngineValidationLevel::ProbeOnly);
    }

    #[test]
    fn test_cli_validation_prompt_validated() {
        let level = classify_validation_level(
            CliEngineVersionProbeStatus::Ok,
            CliEnginePromptSmokeStatus::Ok,
            CliEngineMutationGuardStatus::NotRun,
            true,
        );
        assert_eq!(level, CliEngineValidationLevel::PromptValidated);
    }

    #[test]
    fn test_cli_validation_mutation_guard_validated() {
        let level = classify_validation_level(
            CliEngineVersionProbeStatus::Ok,
            CliEnginePromptSmokeStatus::Ok,
            CliEngineMutationGuardStatus::Ok,
            true,
        );
        assert_eq!(level, CliEngineValidationLevel::MutationGuardValidated);
    }

    #[test]
    fn test_cli_validation_prompt_failure_is_failed() {
        let level = classify_validation_level(
            CliEngineVersionProbeStatus::Ok,
            CliEnginePromptSmokeStatus::Failed,
            CliEngineMutationGuardStatus::NotRun,
            true,
        );
        assert_eq!(level, CliEngineValidationLevel::Failed);
    }

    #[test]
    fn test_matchmaker_role_unknown_fallback() {
        assert_eq!(
            MatchmakerRole::from_hint("not_a_real_role"),
            MatchmakerRole::Unknown
        );
        assert_eq!(
            MatchmakerRole::from_hint("review_diff"),
            MatchmakerRole::ReviewDiff
        );
    }
}

// ---- Real Execution Types ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum RealExecutionMode {
    #[default]
    Disabled,
    DryRun,
    Live,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealExecutionRequest {
    pub request_id: String,
    pub project_id: String,
    pub task_summary: String,
    pub task_hash: String,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub route_policy: String,
    pub max_input_chars: u64,
    pub max_output_tokens: u64,
    pub timeout_ms: u64,
    pub allow_fallback: bool,
    pub execution_mode: RealExecutionMode,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealExecutionAttempt {
    pub attempt_id: String,
    pub request_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub status: String,
    pub latency_ms: i64,
    pub error_kind: Option<String>,
    pub prompt_hash: String,
    pub output_hash: Option<String>,
    pub output_preview: Option<String>,
    pub usage_prompt_tokens: Option<i64>,
    pub usage_completion_tokens: Option<i64>,
    pub usage_total_tokens: Option<i64>,
    pub rate_limit_json: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealExecutionResult {
    pub request_id: String,
    pub status: String,
    pub selected_provider: Option<String>,
    pub selected_model: Option<String>,
    pub output_preview: Option<String>,
    pub output_hash: Option<String>,
    pub usage_prompt_tokens: Option<u64>,
    pub usage_completion_tokens: Option<u64>,
    pub usage_total_tokens: Option<u64>,
    pub attempt_chain: Vec<String>,
    pub fallback_used: bool,
    pub prompt_execution: bool,
    pub dashboard_triggered: bool,
}

#[cfg(test)]
mod real_execution_tests {
    use super::*;

    #[test]
    fn test_mode_defaults_to_disabled() {
        let mode: RealExecutionMode = Default::default();
        assert_eq!(mode, RealExecutionMode::Disabled);
    }

    #[test]
    fn test_request_serialization_roundtrip() {
        let req = RealExecutionRequest {
            request_id: "test-1".into(),
            project_id: "default".into(),
            task_summary: "say hello".into(),
            task_hash: "abc123".into(),
            provider_id: Some("groq".into()),
            model_id: Some("llama-3.1-8b-instant".into()),
            route_policy: "auto".into(),
            max_input_chars: 4000,
            max_output_tokens: 256,
            timeout_ms: 30000,
            allow_fallback: true,
            execution_mode: RealExecutionMode::Live,
            status: "pending".into(),
            created_at: "2026-01-01".into(),
            updated_at: "2026-01-01".into(),
        };
        let json = serde_json::to_string(&req).unwrap();
        let parsed: RealExecutionRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.request_id, "test-1");
    }

    #[test]
    fn test_result_no_secret_marker() {
        let result = RealExecutionResult {
            request_id: "r1".into(),
            status: "done".into(),
            selected_provider: Some("groq".into()),
            selected_model: Some("test".into()),
            output_preview: Some("OK".into()),
            output_hash: Some("hash".into()),
            usage_prompt_tokens: Some(10),
            usage_completion_tokens: Some(2),
            usage_total_tokens: Some(12),
            attempt_chain: vec!["attempt-1".into()],
            fallback_used: false,
            prompt_execution: true,
            dashboard_triggered: false,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("SECRET"));
        assert!(!json.contains("sk-"));
        assert!(!json.contains("GEMINI_API_KEY"));
    }
}

// ---- Real Execution Safety Policy ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealExecutionSafetyPolicy {
    pub max_input_chars: u64,
    pub max_output_tokens: u64,
    pub max_attempts: u32,
    pub max_fallbacks: u32,
    pub timeout_ms: u64,
    pub daily_request_limit: u32,
    pub daily_token_limit: u64,
    pub per_provider_request_limit: u32,
    pub per_provider_token_limit: u64,
    pub allow_cloud_providers: bool,
    pub allow_local_providers: bool,
    pub require_explicit_provider_for_cloud: bool,
    pub allow_fallback: bool,
    pub kill_switch_enabled: bool,
    pub allowlist_providers: Vec<String>,
    pub denylist_providers: Vec<String>,
}

impl Default for RealExecutionSafetyPolicy {
    fn default() -> Self {
        Self {
            max_input_chars: 4000,
            max_output_tokens: 256,
            max_attempts: 3,
            max_fallbacks: 1,
            timeout_ms: 30_000,
            daily_request_limit: 100,
            daily_token_limit: 50_000,
            per_provider_request_limit: 30,
            per_provider_token_limit: 10_000,
            allow_cloud_providers: false,
            allow_local_providers: true,
            require_explicit_provider_for_cloud: true,
            allow_fallback: false,
            kill_switch_enabled: false,
            allowlist_providers: vec![],
            denylist_providers: vec![],
        }
    }
}

impl RealExecutionSafetyPolicy {
    #[allow(clippy::collapsible_if)]
    pub fn from_env() -> Self {
        let mut policy = Self::default();
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_DAILY_REQUEST_LIMIT") {
            if let Ok(n) = v.parse::<u32>() {
                policy.daily_request_limit = n;
            }
        }
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_DAILY_TOKEN_LIMIT") {
            if let Ok(n) = v.parse::<u64>() {
                policy.daily_token_limit = n;
            }
        }
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_MAX_OUTPUT_TOKENS") {
            if let Ok(n) = v.parse::<u64>() {
                policy.max_output_tokens = n;
            }
        }
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_MAX_FALLBACKS") {
            if let Ok(n) = v.parse::<u32>() {
                policy.max_fallbacks = n.min(3);
            }
        }
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_KILL_SWITCH") {
            policy.kill_switch_enabled = v == "true";
        }
        if let Ok(v) = std::env::var("CORTEX_REAL_EXECUTION_PROVIDER_ALLOWLIST") {
            policy.allowlist_providers = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !policy.allowlist_providers.is_empty() {
                policy.denylist_providers.clear();
            }
        }
        let real_providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
            .map(|v| v == "true")
            .unwrap_or(false);
        let real_exec = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
            .map(|v| v == "true")
            .unwrap_or(false);
        if real_providers && real_exec {
            policy.allow_cloud_providers = true;
            policy.allow_fallback = true;
        }
        policy
    }

    pub fn is_kill_switch_active(&self) -> bool {
        self.kill_switch_enabled
    }

    pub fn is_provider_allowed(&self, provider_id: &str) -> bool {
        if !self.allowlist_providers.is_empty() {
            return self.allowlist_providers.iter().any(|p| p == provider_id);
        }
        if self.denylist_providers.iter().any(|p| p == provider_id) {
            return false;
        }
        true
    }

    pub fn is_input_allowed(&self, chars: usize) -> bool {
        chars as u64 <= self.max_input_chars
    }
}

#[cfg(test)]
mod safety_policy_tests {
    #![allow(clippy::field_reassign_with_default)]
    use super::*;

    #[test]
    fn test_default_policy_is_conservative() {
        let policy = RealExecutionSafetyPolicy::default();
        assert!(!policy.allow_cloud_providers);
        assert!(policy.allow_local_providers);
        assert!(policy.require_explicit_provider_for_cloud);
        assert!(!policy.allow_fallback);
        assert!(!policy.kill_switch_enabled);
        assert_eq!(policy.max_output_tokens, 256);
    }

    #[test]
    fn test_kill_switch_blocks() {
        let mut policy = RealExecutionSafetyPolicy::default();
        policy.kill_switch_enabled = true;
        assert!(policy.is_kill_switch_active());
    }

    #[test]
    fn test_allowlist_restricts() {
        let mut policy = RealExecutionSafetyPolicy::default();
        policy.allowlist_providers = vec!["groq".into(), "ollama_local".into()];
        assert!(policy.is_provider_allowed("groq"));
        assert!(!policy.is_provider_allowed("gemini"));
    }

    #[test]
    fn test_denylist_blocks() {
        let mut policy = RealExecutionSafetyPolicy::default();
        policy.denylist_providers = vec!["openrouter".into()];
        assert!(policy.is_provider_allowed("groq"));
        assert!(!policy.is_provider_allowed("openrouter"));
    }

    #[test]
    fn test_input_size_check() {
        let policy = RealExecutionSafetyPolicy::default();
        assert!(policy.is_input_allowed(100));
        assert!(!policy.is_input_allowed(5000));
    }

    #[test]
    fn test_no_secret_serialization() {
        let policy = RealExecutionSafetyPolicy::default();
        let json = serde_json::to_string(&policy).unwrap();
        assert!(!json.contains("SECRET"));
        assert!(!json.contains("sk-"));
        assert!(!json.contains("GEMINI_API_KEY"));
    }
}

// ---- Dynamic Tool Catalog Types ----

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToolSafetyLevel {
    ReadOnly,
    LocalReadOnlyCommand,
    MutatingDisabled,
    DangerousDisabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolCapability {
    pub tool_id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub input_schema_json: serde_json::Value,
    pub output_schema_json: Option<serde_json::Value>,
    pub safety_level: ToolSafetyLevel,
    pub enabled_by_default: bool,
    pub user_enabled: bool,
    pub requires_env: Option<String>,
    pub requires_project_root: bool,
    pub provider_native_compatible: bool,
    pub mcp_exposed: bool,
    pub token_cost_hint: i64,
    pub result_cap_chars: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolGroup {
    pub group_id: String,
    pub display_name: String,
    pub enabled: bool,
    pub tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolExecutionPolicy {
    pub max_tool_calls_per_task: u32,
    pub max_result_chars_per_tool: u32,
    pub max_total_tool_result_chars: u32,
    pub allow_mutating_tools: bool,
    pub allow_shell: bool,
    pub allow_network: bool,
    pub allow_provider_native_tools: bool,
    pub require_user_enable_for_optional_tools: bool,
}

impl Default for ToolExecutionPolicy {
    fn default() -> Self {
        Self {
            max_tool_calls_per_task: 5,
            max_result_chars_per_tool: 4000,
            max_total_tool_result_chars: 16000,
            allow_mutating_tools: false,
            allow_shell: false,
            allow_network: false,
            allow_provider_native_tools: true,
            require_user_enable_for_optional_tools: true,
        }
    }
}

// ---- Token Benchmark Types ----

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenBenchmark {
    pub benchmark_id: String,
    pub task_id: String,
    pub scenario: String,
    pub baseline_input_tokens: u64,
    pub baseline_output_tokens: u64,
    pub baseline_total_tokens: u64,
    pub optimized_input_tokens: u64,
    pub optimized_output_tokens: u64,
    pub optimized_total_tokens: u64,
    pub input_reduction_percent: f64,
    pub output_reduction_percent: f64,
    pub total_reduction_percent: f64,
    pub provider_id: String,
    pub model_id: String,
    pub tool_count: i64,
    pub success: bool,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenReport {
    pub scenarios: Vec<TokenBenchmark>,
    pub avg_input_reduction: f64,
    pub avg_total_reduction: f64,
    pub best_scenario: String,
    pub estimated_tokens_saved: u64,
    pub recommendation: String,
}

fn estimate_tokens(text: &str) -> u64 {
    (text.len() as u64).div_ceil(4)
}

fn compute_reduction(baseline: u64, optimized: u64) -> f64 {
    if baseline == 0 {
        return 0.0;
    }
    ((baseline as f64 - optimized as f64) / baseline as f64 * 100.0).max(0.0)
}

impl TokenBenchmark {
    pub fn new(scenario: &str, provider_id: &str, model_id: &str) -> Self {
        Self {
            benchmark_id: uuid::Uuid::new_v4().to_string(),
            task_id: uuid::Uuid::new_v4().to_string(),
            scenario: scenario.to_string(),
            baseline_input_tokens: 0,
            baseline_output_tokens: 0,
            baseline_total_tokens: 0,
            optimized_input_tokens: 0,
            optimized_output_tokens: 0,
            optimized_total_tokens: 0,
            input_reduction_percent: 0.0,
            output_reduction_percent: 0.0,
            total_reduction_percent: 0.0,
            provider_id: provider_id.to_string(),
            model_id: model_id.to_string(),
            tool_count: 0,
            success: false,
            notes: String::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
        }
    }

    pub fn set_baseline(&mut self, prompt: &str, output: &str) {
        self.baseline_input_tokens = estimate_tokens(prompt);
        self.baseline_output_tokens = estimate_tokens(output);
        self.baseline_total_tokens = self.baseline_input_tokens + self.baseline_output_tokens;
    }

    pub fn set_optimized(&mut self, prompt: &str, output: &str, tool_results_chars: u64) {
        self.optimized_input_tokens = estimate_tokens(prompt) + tool_results_chars / 4;
        self.optimized_output_tokens = estimate_tokens(output);
        self.optimized_total_tokens = self.optimized_input_tokens + self.optimized_output_tokens;
        self.input_reduction_percent =
            compute_reduction(self.baseline_input_tokens, self.optimized_input_tokens);
        self.output_reduction_percent =
            compute_reduction(self.baseline_output_tokens, self.optimized_output_tokens);
        self.total_reduction_percent =
            compute_reduction(self.baseline_total_tokens, self.optimized_total_tokens);
        self.success = self.total_reduction_percent > 0.0;
    }
}

impl TokenReport {
    pub fn from_benchmarks(benchmarks: &[TokenBenchmark]) -> Self {
        let n = benchmarks.len().max(1) as f64;
        let avg_input = benchmarks
            .iter()
            .map(|b| b.input_reduction_percent)
            .sum::<f64>()
            / n;
        let avg_total = benchmarks
            .iter()
            .map(|b| b.total_reduction_percent)
            .sum::<f64>()
            / n;
        let saved: u64 = benchmarks
            .iter()
            .map(|b| {
                b.baseline_total_tokens
                    .saturating_sub(b.optimized_total_tokens)
            })
            .sum();
        let best = benchmarks
            .iter()
            .max_by(|a, b| {
                a.total_reduction_percent
                    .partial_cmp(&b.total_reduction_percent)
                    .unwrap()
            })
            .map(|b| b.scenario.clone())
            .unwrap_or_default();
        let recommendation = if avg_total >= 10.0 {
            "Partner routing reduces tokens. Use --tools for context-heavy tasks.".into()
        } else if avg_total > 0.0 {
            "Minimal token reduction. Tool overhead balances gains on small tasks.".into()
        } else {
            "No token reduction measured. Use tools for large context, not small prompts.".into()
        };
        Self {
            scenarios: benchmarks.to_vec(),
            avg_input_reduction: avg_input,
            avg_total_reduction: avg_total,
            best_scenario: best,
            estimated_tokens_saved: saved,
            recommendation,
        }
    }
}
