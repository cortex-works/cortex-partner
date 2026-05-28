export interface FeatureFlags {
  dashboard_api: boolean;
  allow_lan: boolean;
  real_providers_enabled: boolean;
  ollama_enabled: boolean;
  cli_engines_enabled: boolean;
}

export interface StatusResponse {
  ok: boolean;
  status: string;
  app: string;
  version: string;
  timestamp: string;
  uptime_seconds: number;
  db_path: string;
  feature_flags: FeatureFlags;
}

export interface ApiErrorShape {
  ok?: boolean;
  status?: string;
  error?: string;
  message?: string;
}

export const WORKFLOW_IDS = [
  "repo_summary",
  "diff_triage",
  "bug_investigation_readonly",
  "failing_test_triage",
  "code_search_and_explain",
  "provider_health_report",
  "release_readiness_check",
  "docs_consistency_check",
  "dependency_surface_review",
  "mcp_tool_audit",
  "backlog_todo_scan",
  "single_file_write_preview",
  "fixture_write_drill",
] as const;

export type WorkflowId = (typeof WORKFLOW_IDS)[number];

export interface ConfigStatusResponse {
  ok: boolean;
  status: string;
  provider_config: {
    loaded: boolean;
    provider_count: number;
    error?: string | null;
  };
  cli_engine_config: {
    loaded: boolean;
    engine_count: number;
    error?: string | null;
    warnings: string[];
  };
  warnings: string[];
}

export interface ProviderCard {
  provider_id: string;
  display_name: string;
  kind: string;
  class?: string;
  base_url?: string | null;
  management_origin?: string;
  enabled?: boolean;
  model_count: number;
  api_key_env?: string | null;
  api_key_present: boolean;
  api_key_source?: string;
}

export interface ProvidersResponse {
  ok: boolean;
  status: string;
  providers: ProviderCard[];
}

export interface ProviderDefinitionInput {
  provider_id: string;
  display_name: string;
  base_url: string;
  api_key_env: string;
  model_ids: string[];
  class: string;
  supports_tools: boolean;
}

export interface ProviderDefinitionMutationResponse {
  ok: boolean;
  provider_id: string;
  deleted: boolean;
  management_origin?: string;
}

export interface ProviderEnabledMutationResponse {
  ok: boolean;
  provider_id: string;
  enabled: boolean;
}

export interface ProviderSecretMutationResponse {
  ok: boolean;
  provider_id: string;
  stored: boolean;
}

export interface CliEngineCard {
  engine_id: string;
  display_name: string;
  kind: string;
  enabled: boolean;
  executable: string;
  validation_level?: string | null;
  version?: string | null;
  last_probe_status?: string | null;
  last_probe_at?: string | null;
  probe_required: boolean;
}

export interface CliEnginesResponse {
  ok: boolean;
  status: string;
  engines: CliEngineCard[];
}

export interface CliEngineValidation {
  validation_id: string;
  engine_id: string;
  validation_level: string;
  version?: string | null;
  executable_available: boolean;
  probe_status: string;
  prompt_smoke_status: string;
  mutation_guard_status: string;
  latency_ms: number;
  created_at: string;
}

export interface CliEngineValidationsResponse {
  ok: boolean;
  status: string;
  validations: CliEngineValidation[];
}

export interface ToolCatalogItem {
  tool_id: string;
  description: string;
  safety_class: string;
  read_only: boolean;
  input_schema: unknown;
  output_schema: unknown;
}

export interface ToolsResponse {
  ok: boolean;
  status: string;
  tools: ToolCatalogItem[];
}

export interface MemoryCacheStats {
  enabled: boolean;
  entries: number;
  hits: number;
  misses: number;
  expired: number;
  puts: number;
}

export interface SqliteKvCacheStats {
  enabled: boolean;
  total_entries: number;
  entries_by_namespace: Record<string, number>;
  expired_count: number;
}

export interface CacheStatusResponse {
  ok: boolean;
  status: string;
  memory_cache: MemoryCacheStats;
  sqlite_kv_cache: SqliteKvCacheStats;
  lancedb_semantic_memory: string;
  last_refresh_at?: string | null;
}

export interface ConfigValidateResponse {
  ok: boolean;
  status: string;
  provider_config_loaded: boolean;
  cli_engine_config_loaded: boolean;
  warnings: string[];
  errors: string[];
}

export interface CacheRefreshResponse {
  ok: boolean;
  status: string;
  memory_cleared: boolean;
  sqlite_expired_purged: number;
  refreshed_at: string;
  memory_entries_remaining: number;
}

export interface ProviderSetupEntry {
  provider_id: string;
  display_name: string;
  kind: string;
  model_count: number;
  enabled: boolean;
  api_key_env?: string | null;
  api_key_present: boolean;
  status: string;
  setup_hint: string;
  export_command_template?: string | null;
  docs_url?: string | null;
  warnings: string[];
}

export interface CliEngineSetupEntry {
  engine_id: string;
  display_name: string;
  kind: string;
  enabled: boolean;
  executable: string;
  executable_available?: boolean | null;
  validation_level?: string | null;
  version?: string | null;
  status: string;
  probe_command_template: string;
  validation_command_template: string;
  prompt_validation_command_template: string;
  setup_hint: string;
  warnings: string[];
}

export interface SetupSummary {
  providers_ready?: number;
  providers_missing?: number;
  engines_ready?: number;
  engines_missing?: number;
  actions_required: number;
}

export interface SetupProvidersResponse {
  ok: boolean;
  status: string;
  providers: ProviderSetupEntry[];
  summary: SetupSummary;
}

export interface SetupCliEnginesResponse {
  ok: boolean;
  status: string;
  engines: CliEngineSetupEntry[];
  summary: SetupSummary;
}

export interface SetupActionResponse {
  ok: boolean;
  status: string;
  summary: Record<string, unknown>;
  next_step: string;
  warnings: string[];
  errors?: string[];
  updated_cache_namespaces: string[];
}

export interface BenchmarkRoleScores {
  coding?: number | null;
  tool_use?: number | null;
  reasoning?: number | null;
  safety?: number | null;
  compactness?: number | null;
}

export interface BenchmarkPartnerEntry {
  partner_id: string;
  display_name: string;
  provider_id: string;
  model_id?: string | null;
  partner_kind: string;
  latest_scorecard_source?: string | null;
  latest_scorecard_created_at?: string | null;
  overall_score?: number | null;
  role_scores: BenchmarkRoleScores;
  confidence: "none" | "synthetic_only" | "arena_validated" | "mixed";
  source_badge: "synthetic_dev" | "arena_deterministic" | "unknown";
  recommended_use_cases: string[];
  warnings: string[];
}

export interface BenchmarkPartnersResponse {
  ok: boolean;
  status: string;
  partners: BenchmarkPartnerEntry[];
  message?: string;
}

export interface BenchmarkTopPartner {
  partner_id: string;
  display_name: string;
  score: number;
  confidence: string;
}

export interface BenchmarkComparisonRow {
  partner_id: string;
  display_name: string;
  overall_score?: number | null;
  role_score?: number | null;
  weighted_score: number;
  confidence: string;
  source_badge: string;
}

export interface BenchmarkCompareResponse {
  ok: boolean;
  status: string;
  task_role: string;
  top_partners: BenchmarkTopPartner[];
  comparison_table: BenchmarkComparisonRow[];
  best_overall?: string | null;
  best_budget?: string | null;
  best_tool_user?: string | null;
  best_safe?: string | null;
  warnings: string[];
  explanation: string;
}

export interface BenchmarkRecommendRequest {
  task_summary: string;
  task_role_hint: string;
  privacy_mode: "local_only" | "allow_cloud" | "any";
  max_partners: number;
}

export interface BenchmarkRecommendResponse {
  ok: boolean;
  status: string;
  classification: {
    task_role: string;
    classifier_role?: string;
    complexity?: string;
    signals?: string[];
    method?: string;
  };
  selected_partners: BenchmarkTopPartner[];
  recommendation_reason: string;
  fallback_message: string;
  confidence: string;
  warnings: string[];
  task_summary_preview?: string;
}

export interface MatchmakerPlanRequest {
  task_summary: string;
  mode: "auto" | "mixed" | "manual";
  privacy_mode: "local_only" | "allow_cloud" | "any";
  max_partners: number;
  prefer_cheap: boolean;
  require_tools: boolean;
}

export interface MatchmakerSelectedPartner {
  partner_id: string;
  display_name: string;
  role: string;
  reason: string;
  confidence: string;
  expected_strengths: string[];
  warnings: string[];
}

export interface MatchmakerRejectedPartner {
  partner_id: string;
  reason: string;
  category: "privacy" | "disabled" | "insufficient_score" | "lower_ranked" | "unsupported" | "unknown";
}

export interface ExecutionPlanStep {
  step: number;
  action: string;
  description: string;
  partner_id: string | null;
  role: string | null;
}

export interface MatchmakerExecutionPlan {
  steps: ExecutionPlanStep[];
  parallelizable: boolean;
  requires_frontier_synthesis: boolean;
  estimated_token_saving: string;
}

export interface MatchmakerPlanResponse {
  ok: boolean;
  status: string;
  plan_id: string | null;
  dry_run: true;
  mode: string;
  task_classification: {
    role: string;
    complexity: string;
    confidence: number;
    signals: string[];
  };
  strategy: string;
  selected_partners: MatchmakerSelectedPartner[];
  rejected_partners: MatchmakerRejectedPartner[];
  fallback_message?: string | null;
  execution_plan: MatchmakerExecutionPlan;
  warnings: string[];
  task_summary_preview: string;
  prompt_execution: false;
}

export interface MixedModeCreatePlanRequest {
  task_summary: string;
  mode?: string;
  privacy_mode?: string;
  max_partners?: number;
  prefer_cheap?: boolean;
  require_tools?: boolean;
  project_id?: string;
  confirm_create: true;
}

export interface MixedModeCreatePlanResponse {
  ok: boolean;
  plan_id: string;
  status: "planned";
  dry_run: false;
  execution_required: false;
  mode: string;
  strategy: string;
  task_summary_preview: string;
  selected_partners_count: number;
  warnings: string[];
  message: string;
  prompt_execution: false;
}

export interface MixedModePlanSummary {
  plan_id: string;
  project_id: string;
  status: string;
  mode: string;
  strategy: string;
  task_summary_preview: string;
  selected_partners_count: number;
  created_at: string;
  updated_at: string;
}

export interface MixedModePlansResponse {
  ok: boolean;
  plans: MixedModePlanSummary[];
}

export interface MixedModePlanDetail {
  ok: boolean;
  plan_id: string;
  project_id: string;
  status: string;
  source: string;
  mode: string;
  privacy_mode: string;
  strategy: string;
  task_summary_preview: string;
  task_summary_hash: string;
  selected_partners: MatchmakerSelectedPartner[];
  rejected_partners: MatchmakerRejectedPartner[];
  execution_plan: ExecutionPlanStep[];
  warnings: string[];
  child_job_ids: string[];
  created_at: string;
  updated_at: string;
}

export interface PlanExecuteRequest {
  confirm_execute: true;
  execution_mode: "mock" | "configured";
}

export interface PlanExecuteResponse {
  ok: boolean;
  plan_id: string;
  status: string;
  execution_mode: string;
  child_job_ids: string[];
  message: string;
  prompt_execution: false;
}

export interface AlphaStatusResponse {
  ok: boolean;
  status: string;
  execution_mode: "mock_only";
  real_provider_execution: string;
  cli_prompt_execution: string;
  prompt_execution: false;
  db_accessible: boolean;
  version: string;
  dashboard_url: string;
}

export interface AlphaReportResponse {
  ok: boolean;
  app: string;
  version: string;
  timestamp: string;
  db_path: string;
  execution_mode: "mock_only";
  real_provider_execution: string;
  cli_prompt_execution: string;
  prompt_execution: false;
  provider_count: number;
  cli_engine_count: number;
  partner_count: number;
  synthetic_demo_partner_count?: number;
  scorecard_count?: number;
  plan_count: number;
  latest_alpha_plan_id?: string;
  latest_alpha_plan_status?: string;
  latest_alpha_selected_partners_count?: number;
  demo_data_seeded: boolean;
  synthetic_scorecard_count: number;
  cache_status_summary?: {
    memory_entries?: number;
    memory_hits?: number;
    sqlite_namespaces?: Array<{ namespace: string; entries: number }>;
  };
  known_limitations: string[];
}

export interface AlphaDemoDataStatusResponse {
  ok: boolean;
  demo_data_seeded: boolean;
  synthetic_partner_count?: number;
  synthetic_scorecard_count: number;
  synthetic_only?: boolean;
  source: string;
  not_real_benchmark: true;
}

export interface AlphaDemoDataSeedResponse {
  ok: boolean;
  seeded: number;
  idempotent: boolean;
  synthetic_partner_count?: number;
  synthetic_only?: boolean;
  source?: string;
  not_real_benchmark?: true;
  message?: string;
}

export interface AlphaDemoDataClearResponse {
  ok: boolean;
  cleared: number;
  source_filter: string;
}

export interface AlphaDemoFlowPreviewResponse {
  ok: boolean;
  dry_run: true;
  prompt_execution: false;
  execution_mode: "mock_only";
  available_partners: number;
  preview: string;
  steps: string[];
}

export interface AlphaDemoFlowCreatePlanResponse {
  ok: boolean;
  plan_id: string;
  dry_run: true;
  prompt_execution: false;
  execution_mode: "mock_only";
  status: string;
  selected_partners_count?: number;
}

export interface AlphaDemoFlowExecuteMockResponse {
  ok: boolean;
  plan_id: string;
  status?: string;
  previous_status?: string;
  execution_mode: "mock_only";
  prompt_execution: false;
  real_provider_execution: false;
  idempotent?: boolean;
  message: string;
}

export interface ModelInfo {
  provider: string;
  model: string;
  status: string;
  quality: string;
  notes: string;
  deprecation_note?: string;
}

export interface ProviderModelsResponse {
  ok: boolean;
  providers?: Array<{
    provider_id: string;
    display_name: string;
    key_present: boolean;
    models: ModelInfo[];
    selected_model?: string;
    auto_model_enabled?: boolean;
    recommended_model?: string;
    recommendation_reason?: string;
  }>;
}

export interface ProviderSelectedModelMutationResponse {
  ok: boolean;
  provider_id: string;
  selected_model?: string | null;
}

export interface ProviderAutoModelMutationResponse {
  ok: boolean;
  provider_id: string;
  auto_model_enabled: boolean;
}

export interface DynamicToolInfo {
  tool_id: string;
  display_name: string;
  description?: string;
  category?: string;
  safety_level: string;
  enabled_by_default?: boolean;
  enabled: boolean;
  mcp_exposed: boolean;
  provider_native_compatible: boolean;
  management_origin?: string;
  delegate_tool_id?: string;
}

export interface DynamicToolsResponse {
  ok: boolean;
  tools?: DynamicToolInfo[];
  groups?: Array<{ group_id: string; enabled: boolean; tools: string[] }>;
}

export interface DynamicToolDefinitionInput {
  tool_id: string;
  display_name: string;
  description: string;
  category: string;
  delegate_tool_id: string;
  enabled_by_default: boolean;
}

export interface DynamicToolDefinitionMutationResponse {
  ok: boolean;
  tool_id: string;
  deleted: boolean;
  management_origin?: string;
  delegate_tool_id?: string;
}

export interface DynamicToolEnabledMutationResponse {
  ok: boolean;
  tool_id: string;
  enabled: boolean;
}

export interface RoutingPlan {
  mode: string;
  use_case: string;
  selected_provider?: string;
  selected_model?: string;
  selected_tools?: string[];
  reason?: string;
  strategy?: string;
  reduction?: string;
}

export interface RoutingPlanResponse { ok: boolean; plan?: RoutingPlan; }

export interface PartnerPlannerGuardrails {
  max_input_tokens?: number;
  reserved_output_tokens?: number;
  tool_context_budget?: number;
  max_context_items?: number;
  max_preview_lines?: number;
}

export interface PartnerPlan {
  workflow_id: WorkflowId;
  task_classification: string;
  mode: string;
  selected_tools: string[];
  skipped_tools: string[];
  provider_recommendation?: string;
  model_recommendation?: string;
  context_budget_tokens: number;
  estimated_input_tokens: number;
  expected_savings_tokens: number;
  safety_notes: string[];
  reason: string;
  next_actions: string[];
}

export interface PartnerPlanResponse { ok: boolean; plan?: PartnerPlan; }

export interface PartnerContextBudget {
  max_input_tokens: number;
  reserved_output_tokens: number;
  tool_context_budget: number;
}

export interface PartnerBudgetDecision {
  max_input_tokens: number;
  reserved_output_tokens: number;
  tool_context_budget: number;
  used_tokens: number;
  omitted_tokens: number;
  selected_items: string[];
  omitted_items: string[];
  omitted_count: number;
  compression_ratio: number;
  reason: string;
}

export interface PartnerContextPackItem {
  item_id: string;
  tool_id: string;
  kind: string;
  priority: number;
  summary: string;
  preview_lines: string[];
  token_estimate: number;
  raw_tokens_avoided: number;
  omitted_tokens: number;
  resource_ref?: string | null;
  resource_uri?: string | null;
}

export interface PartnerContextPack {
  workflow_id: WorkflowId;
  budget: PartnerContextBudget;
  decision: PartnerBudgetDecision;
  items: PartnerContextPackItem[];
  safety_status: string;
  raw_context_avoided_tokens: number;
  compact_context_tokens: number;
  final_prompt_estimate_tokens: number;
  savings_estimate_percent: number;
  workflow_ready_for_model: boolean;
}

export interface PartnerBudget {
  workflow_id: WorkflowId;
  context_budget: PartnerContextBudget;
  budget_decision: PartnerBudgetDecision;
  compact_context_pack: PartnerContextPack;
}

export interface PartnerBudgetResponse { ok: boolean; budget?: PartnerBudget; }

export interface PartnerRouteCandidate {
  provider: string;
  model: string;
  quality?: string;
  reason?: string;
}

export interface PartnerRoute {
  workflow_id: WorkflowId;
  selected_provider: string;
  selected_model: string;
  selected_mode: string;
  tools_first: boolean;
  reason: string;
  fallback_chain: PartnerRouteCandidate[];
  rejected_candidates: PartnerRouteCandidate[];
  budget_decision: PartnerBudgetDecision;
}

export interface PartnerRouteResponse { ok: boolean; route?: PartnerRoute; }

export interface ContextCapsuleSafety {
  read_only: boolean;
  secret_scanned: boolean;
  raw_output_stored: boolean;
}

export interface ContextCapsule {
  capsule_id: string;
  project_id: string;
  kind: string;
  level: string;
  summary: string;
  preview: string;
  source_uri: string;
  content_hash: string;
  freshness: string;
  confidence: number;
  noise_score: number;
  token_estimate: number;
  byte_count: number;
  safety: ContextCapsuleSafety;
  expandable: boolean;
  resource_uri?: string | null;
}

export interface SelectedContextCapsule {
  capsule: ContextCapsule;
  why_selected: string;
}

export interface OmittedContextCapsule {
  capsule_id: string;
  item_id: string;
  source_uri?: string | null;
  token_estimate: number;
  why_omitted: string;
}

export interface ContextTraceLane {
  lane: string;
  hits: number;
}

export interface ContextTrace {
  trace_id: string;
  request_hash: string;
  workflow_id: string;
  retrieval: ContextTraceLane[];
  selected_capsules: string[];
  omitted_capsules: string[];
  token_budget: number;
  tokens_sent: number;
  raw_tokens_avoided: number;
  safety_status: string;
}

export interface ContextFabricPack {
  pack_id: string;
  project_id: string;
  workflow_id: string;
  summary: string;
  max_tokens: number;
  selected_capsules: SelectedContextCapsule[];
  omitted_capsules: OmittedContextCapsule[];
  budget_decision: PartnerBudgetDecision;
  trace: ContextTrace;
  safety_status: string;
  raw_tokens_avoided: number;
  compact_tokens_sent: number;
  created_from: string;
}

export interface ContextIngestStored {
  pack_id: string;
  trace_id: string;
  selected_capsules: number;
  omitted_capsules: number;
  compact_tokens_sent: number;
  raw_tokens_avoided: number;
}

export interface ContextIngestResponse {
  ok: boolean;
  status: string;
  workflow_id: string;
  project_id: string;
  created_at: string;
  stored: ContextIngestStored;
  context_pack: ContextFabricPack;
}

export interface ContextQueryHit {
  item_id: string;
  project_id: string;
  kind: string;
  source_uri: string;
  summary?: string | null;
  preview?: string | null;
  token_estimate: number;
  freshness_status: string;
  confidence?: number | null;
  score: number;
  matched_terms: number;
  updated_at: string;
}

export interface ContextQueryResponse {
  ok: boolean;
  status: string;
  project_id: string;
  query: string;
  limit: number;
  hit_count: number;
  hits: ContextQueryHit[];
}

export interface TokenReportScenario {
  benchmark_id?: string;
  task_id?: string;
  scenario: string;
  baseline_input_tokens?: number;
  baseline_output_tokens?: number;
  baseline_total_tokens: number;
  optimized_input_tokens?: number;
  optimized_output_tokens?: number;
  optimized_total_tokens: number;
  input_reduction_percent?: number;
  output_reduction_percent?: number;
  total_reduction_percent: number;
  provider_id?: string;
  model_id?: string;
  tool_count: number;
  success?: boolean;
  notes?: string;
  created_at?: string;
  target_met?: boolean;
}

export interface TokenReportData {
  scenarios?: TokenReportScenario[];
  avg_input_reduction?: number;
  avg_total_reduction?: number;
  best_scenario?: string;
  estimated_tokens_saved?: number;
  recommendation?: string;
}

export interface TokenReportResponse { ok: boolean; report?: TokenReportData; }

export interface ParityEntry {
  provider: string;
  model: string;
  schema_export?: boolean;
  live_loop?: string;
  quality?: string;
  key_present?: boolean;
  recommendation?: string;
}

export interface ParityResponse { ok: boolean; entries?: ParityEntry[]; }

export interface SnapshotStoreStatus {
  total_snapshots: number;
  retained_limit: number;
  total_source_bytes: number;
  total_response_bytes: number;
  total_compact_json_bytes: number;
  oldest_created_at: string | null;
  newest_created_at: string | null;
  generated_at: string;
}

export interface SnapshotListEntry {
  id: string;
  tool_id: string;
  created_at: string;
  resource_mode: string | null;
  source_bytes: number;
  response_bytes: number;
  compact_json_bytes: number;
  snapshot_uri: string | null;
  live_uri: string | null;
  read_mode: string;
  read_stability_note: string;
}

export interface SnapshotRecentResponse {
  ok: boolean;
  snapshots: SnapshotListEntry[];
  count: number;
}

export interface SnapshotReadResult {
  id: string;
  tool_id: string;
  created_at: string;
  read_mode: string;
  read_stability_note: string;
  resource_mode: string | null;
  source_bytes: number;
  response_bytes: number;
  compact_json_bytes: number;
  snapshot_uri: string | null;
  live_uri: string | null;
  compact_result: unknown;
}

