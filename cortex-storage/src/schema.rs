pub const MIGRATIONS: &str = "
CREATE TABLE IF NOT EXISTS providers_runtime (
    provider_id TEXT PRIMARY KEY,
    rpm_usage INTEGER NOT NULL DEFAULT 0,
    rpd_usage INTEGER NOT NULL DEFAULT 0,
    tpm_usage INTEGER NOT NULL DEFAULT 0,
    tpd_usage INTEGER NOT NULL DEFAULT 0,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    cooldown_until TEXT,
    last_429_at TEXT,
    remaining_requests INTEGER,
    remaining_tokens INTEGER,
    reset_requests_at TEXT,
    reset_tokens_at TEXT,
    observed_request_limit INTEGER,
    observed_token_limit INTEGER
);

CREATE TABLE IF NOT EXISTS quota_ledger (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    provider_id TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    action TEXT NOT NULL,
    tokens INTEGER NOT NULL DEFAULT 0,
    metadata TEXT
);

CREATE TABLE IF NOT EXISTS jobs (
    job_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    tool_id TEXT NOT NULL,
    input_hash TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'queued',
    priority TEXT NOT NULL DEFAULT 'normal',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    lease_until TEXT,
    compact_summary TEXT,
    result_id TEXT,
    route_policy TEXT,
    attempts_count INTEGER NOT NULL DEFAULT 0,
    provider_id TEXT,
    model_id TEXT,
    metadata TEXT
);

CREATE INDEX IF NOT EXISTS idx_jobs_state ON jobs(state);
CREATE INDEX IF NOT EXISTS idx_jobs_project ON jobs(project_id);
CREATE INDEX IF NOT EXISTS idx_jobs_created ON jobs(created_at);

CREATE TABLE IF NOT EXISTS job_events (
    event_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    event_type TEXT NOT NULL,
    compact_message TEXT NOT NULL,
    metadata_json TEXT,
    FOREIGN KEY (job_id) REFERENCES jobs(job_id)
);

CREATE INDEX IF NOT EXISTS idx_job_events_job ON job_events(job_id);

CREATE TABLE IF NOT EXISTS results (
    result_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    compact_output TEXT NOT NULL,
    full_output TEXT,
    output_mode TEXT NOT NULL DEFAULT 'packet',
    token_estimate INTEGER,
    provider_chain TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    FOREIGN KEY (job_id) REFERENCES jobs(job_id)
);

CREATE INDEX IF NOT EXISTS idx_results_job ON results(job_id);

CREATE TABLE IF NOT EXISTS usage_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    latency_ms INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS project_memory (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(project_id, key)
);

CREATE TABLE IF NOT EXISTS partner_profiles (
    partner_id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL,
    model_id TEXT,
    display_name TEXT NOT NULL,
    partner_kind TEXT NOT NULL,
    provider_kind TEXT NOT NULL,
    provider_class TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    supports_tools INTEGER NOT NULL DEFAULT 0,
    model_ids_json TEXT NOT NULL DEFAULT '[]',
    recommended_roles_json TEXT NOT NULL DEFAULT '[]',
    avoid_roles_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_partner_profiles_provider_id ON partner_profiles(provider_id);

CREATE TABLE IF NOT EXISTS partner_scorecards (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    partner_id TEXT NOT NULL,
    suite_id TEXT NOT NULL,
    overall_score REAL NOT NULL,
    quality_score REAL,
    latency_score REAL,
    cost_score REAL,
    reliability_score REAL,
    notes TEXT,
    source TEXT NOT NULL DEFAULT 'manual',
    dimensions_json TEXT NOT NULL DEFAULT '{}',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE(partner_id, suite_id)
);

CREATE INDEX IF NOT EXISTS idx_partner_scorecards_partner ON partner_scorecards(partner_id);

CREATE TABLE IF NOT EXISTS arena_runs (
    arena_run_id TEXT PRIMARY KEY,
    suite_id TEXT NOT NULL,
    status TEXT NOT NULL,
    project_id TEXT,
    notes TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS arena_cases (
    arena_case_id TEXT PRIMARY KEY,
    arena_run_id TEXT NOT NULL,
    case_key TEXT NOT NULL,
    input_text TEXT NOT NULL,
    input_hash TEXT,
    input_preview TEXT,
    expected_output TEXT,
    expected_output_hash TEXT,
    expected_output_preview TEXT,
    redaction_status TEXT NOT NULL DEFAULT 'unknown',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    FOREIGN KEY (arena_run_id) REFERENCES arena_runs(arena_run_id),
    UNIQUE(arena_run_id, case_key)
);

CREATE INDEX IF NOT EXISTS idx_arena_cases_run ON arena_cases(arena_run_id);

CREATE TABLE IF NOT EXISTS arena_judgments (
    arena_judgment_id TEXT PRIMARY KEY,
    arena_run_id TEXT NOT NULL,
    arena_case_id TEXT NOT NULL,
    partner_id TEXT NOT NULL,
    verdict TEXT NOT NULL,
    score REAL,
    rationale TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    FOREIGN KEY (arena_run_id) REFERENCES arena_runs(arena_run_id),
    FOREIGN KEY (arena_case_id) REFERENCES arena_cases(arena_case_id),
    UNIQUE(arena_run_id, arena_case_id, partner_id)
);

CREATE INDEX IF NOT EXISTS idx_arena_judgments_run ON arena_judgments(arena_run_id);
CREATE INDEX IF NOT EXISTS idx_arena_judgments_partner ON arena_judgments(partner_id);

CREATE TABLE IF NOT EXISTS arena_tool_events (
    arena_tool_event_id TEXT PRIMARY KEY,
    arena_run_id TEXT NOT NULL,
    arena_case_id TEXT,
    partner_id TEXT,
    tool_id TEXT NOT NULL,
    tool_name TEXT,
    args_hash TEXT,
    result_hash TEXT,
    allowed INTEGER NOT NULL DEFAULT 1,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    event_type TEXT NOT NULL,
    payload_json TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (arena_run_id) REFERENCES arena_runs(arena_run_id),
    FOREIGN KEY (arena_case_id) REFERENCES arena_cases(arena_case_id)
);

CREATE INDEX IF NOT EXISTS idx_arena_tool_events_run ON arena_tool_events(arena_run_id);

CREATE TABLE IF NOT EXISTS council_plans (
    plan_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    task_hash TEXT NOT NULL,
    task_preview TEXT NOT NULL,
    role TEXT NOT NULL,
    complexity TEXT NOT NULL,
    budget_mode TEXT NOT NULL,
    privacy_mode TEXT NOT NULL,
    synthesis_strategy TEXT NOT NULL,
    status TEXT NOT NULL,
    dry_run INTEGER NOT NULL DEFAULT 1,
    execution_mode TEXT NOT NULL,
    max_partners INTEGER NOT NULL,
    warnings_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_council_plans_project ON council_plans(project_id);
CREATE INDEX IF NOT EXISTS idx_council_plans_status ON council_plans(status);

CREATE TABLE IF NOT EXISTS council_assignments (
    assignment_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    role TEXT NOT NULL,
    partner_id TEXT NOT NULL,
    provider_id TEXT,
    model_id TEXT,
    prompt_hash TEXT NOT NULL,
    prompt_preview TEXT NOT NULL,
    expected_output_schema_json TEXT NOT NULL DEFAULT '{}',
    max_output_chars INTEGER NOT NULL,
    status TEXT NOT NULL,
    job_id TEXT,
    reason TEXT,
    score_basis_json TEXT NOT NULL DEFAULT '{}',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (plan_id) REFERENCES council_plans(plan_id)
);

CREATE INDEX IF NOT EXISTS idx_council_assignments_plan ON council_assignments(plan_id);

CREATE TABLE IF NOT EXISTS council_outputs (
    output_id TEXT PRIMARY KEY,
    assignment_id TEXT NOT NULL,
    plan_id TEXT NOT NULL,
    partner_id TEXT NOT NULL,
    job_id TEXT,
    status TEXT NOT NULL,
    output_hash TEXT,
    output_preview TEXT,
    confidence REAL,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    FOREIGN KEY (plan_id) REFERENCES council_plans(plan_id),
    FOREIGN KEY (assignment_id) REFERENCES council_assignments(assignment_id)
);

CREATE INDEX IF NOT EXISTS idx_council_outputs_plan ON council_outputs(plan_id);
CREATE INDEX IF NOT EXISTS idx_council_outputs_assignment ON council_outputs(assignment_id);

CREATE TABLE IF NOT EXISTS council_syntheses (
    synthesis_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    strategy TEXT NOT NULL,
    status TEXT NOT NULL,
    root TEXT,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    next TEXT,
    confidence REAL,
    conflicts_json TEXT NOT NULL DEFAULT '[]',
    contributors_json TEXT NOT NULL DEFAULT '[]',
    needs_frontier INTEGER NOT NULL DEFAULT 0,
    compact_result TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    FOREIGN KEY (plan_id) REFERENCES council_plans(plan_id)
);

CREATE INDEX IF NOT EXISTS idx_council_syntheses_plan ON council_syntheses(plan_id);

CREATE TABLE IF NOT EXISTS tool_invocations (
    invocation_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    tool_id TEXT NOT NULL,
    caller TEXT NOT NULL,
    status TEXT NOT NULL,
    input_hash TEXT,
    output_hash TEXT,
    output_preview TEXT,
    policy_decision TEXT NOT NULL,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tool_invocations_project ON tool_invocations(project_id);
CREATE INDEX IF NOT EXISTS idx_tool_invocations_tool_id ON tool_invocations(tool_id);

CREATE TABLE IF NOT EXISTS cli_engine_invocations (
    invocation_id TEXT PRIMARY KEY,
    engine_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    input_hash TEXT,
    output_hash TEXT,
    output_preview TEXT,
    stderr_preview TEXT,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    exit_code INTEGER,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cli_engine_invocations_engine_id ON cli_engine_invocations(engine_id);
CREATE INDEX IF NOT EXISTS idx_cli_engine_invocations_created_at ON cli_engine_invocations(created_at);

CREATE TABLE IF NOT EXISTS cli_engine_validations (
    validation_id TEXT PRIMARY KEY,
    engine_id TEXT NOT NULL,
    validation_level TEXT NOT NULL,
    executable_available INTEGER NOT NULL DEFAULT 0,
    version TEXT,
    probe_status TEXT NOT NULL,
    prompt_status TEXT NOT NULL,
    mutation_guard_status TEXT NOT NULL,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cli_engine_validations_engine_id ON cli_engine_validations(engine_id);
CREATE INDEX IF NOT EXISTS idx_cli_engine_validations_created_at ON cli_engine_validations(created_at);

CREATE TABLE IF NOT EXISTS cache_entries (
    namespace TEXT NOT NULL,
    cache_key TEXT NOT NULL,
    value_json TEXT NOT NULL,
    input_hash TEXT,
    expires_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY(namespace, cache_key)
);

CREATE INDEX IF NOT EXISTS idx_cache_entries_expires_at ON cache_entries(expires_at);
CREATE INDEX IF NOT EXISTS idx_cache_entries_namespace ON cache_entries(namespace);

CREATE TABLE IF NOT EXISTS mixed_mode_plans (
    plan_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL,
    request_hash TEXT NOT NULL,
    task_summary_preview TEXT NOT NULL,
    task_summary_hash TEXT NOT NULL,
    mode TEXT NOT NULL,
    privacy_mode TEXT NOT NULL,
    strategy TEXT NOT NULL,
    selected_partners_json TEXT NOT NULL DEFAULT '[]',
    rejected_partners_json TEXT NOT NULL DEFAULT '[]',
    execution_plan_json TEXT NOT NULL DEFAULT '[]',
    warnings_json TEXT NOT NULL DEFAULT '[]',
    child_job_ids_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mixed_mode_plans_project ON mixed_mode_plans(project_id);
CREATE INDEX IF NOT EXISTS idx_mixed_mode_plans_status ON mixed_mode_plans(status);

CREATE TABLE IF NOT EXISTS provider_probe_observations (
    id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    status TEXT NOT NULL,
    error_kind TEXT,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    prompt_hash TEXT NOT NULL,
    output_hash TEXT,
    output_preview TEXT,
    usage_prompt_tokens INTEGER,
    usage_completion_tokens INTEGER,
    usage_total_tokens INTEGER,
    rate_limit_json TEXT,
    source TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_provider_probe_provider ON provider_probe_observations(provider_id);
CREATE INDEX IF NOT EXISTS idx_provider_probe_created ON provider_probe_observations(created_at);

CREATE TABLE IF NOT EXISTS real_execution_requests (
    request_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    task_summary TEXT NOT NULL,
    task_hash TEXT NOT NULL,
    provider_id TEXT,
    model_id TEXT,
    route_policy TEXT NOT NULL,
    max_output_tokens INTEGER NOT NULL DEFAULT 256,
    allow_fallback INTEGER NOT NULL DEFAULT 0,
    execution_mode TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_real_exec_requests_project ON real_execution_requests(project_id);
CREATE INDEX IF NOT EXISTS idx_real_exec_requests_status ON real_execution_requests(status);

CREATE TABLE IF NOT EXISTS real_execution_attempts (
    attempt_id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    status TEXT NOT NULL,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    error_kind TEXT,
    prompt_hash TEXT NOT NULL,
    output_hash TEXT,
    output_preview TEXT,
    usage_prompt_tokens INTEGER,
    usage_completion_tokens INTEGER,
    usage_total_tokens INTEGER,
    rate_limit_json TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_real_exec_attempts_request ON real_execution_attempts(request_id);

CREATE TABLE IF NOT EXISTS real_execution_budget_events (
    event_id TEXT PRIMARY KEY,
    request_id TEXT,
    attempt_id TEXT,
    provider_id TEXT,
    model_id TEXT,
    event_type TEXT NOT NULL,
    prompt_tokens INTEGER,
    completion_tokens INTEGER,
    total_tokens INTEGER,
    estimated_cost_units INTEGER,
    created_at TEXT NOT NULL,
    metadata_json TEXT
);

CREATE INDEX IF NOT EXISTS idx_budget_events_request ON real_execution_budget_events(request_id);
CREATE INDEX IF NOT EXISTS idx_budget_events_created ON real_execution_budget_events(created_at);
CREATE INDEX IF NOT EXISTS idx_budget_events_type ON real_execution_budget_events(event_type);

CREATE TABLE IF NOT EXISTS write_audit_events (
    event_id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    execution_id TEXT,
    approval_token_id TEXT,
    event_kind TEXT NOT NULL,
    event_scope TEXT NOT NULL,
    redacted_summary TEXT NOT NULL,
    detail_hash TEXT NOT NULL,
    repo_context_hash TEXT,
    production_allowed INTEGER NOT NULL DEFAULT 0,
    fixture_only INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_write_audit_events_created ON write_audit_events(created_at);
CREATE INDEX IF NOT EXISTS idx_write_audit_events_kind ON write_audit_events(event_kind);
CREATE INDEX IF NOT EXISTS idx_write_audit_events_plan ON write_audit_events(plan_id);

CREATE TABLE IF NOT EXISTS provider_reliability_state (
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL DEFAULT '',
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    consecutive_successes INTEGER NOT NULL DEFAULT 0,
    last_success_at TEXT,
    last_failure_at TEXT,
    cooldown_until TEXT,
    circuit_state TEXT NOT NULL DEFAULT 'closed',
    last_error_kind TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (provider_id, model_id)
);

CREATE TABLE IF NOT EXISTS dynamic_tool_invocations (
    invocation_id TEXT PRIMARY KEY,
    tool_id TEXT NOT NULL,
    status TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'cli',
    input_hash TEXT,
    input_preview TEXT,
    output_hash TEXT,
    output_preview TEXT,
    estimated_input_tokens INTEGER,
    estimated_output_tokens INTEGER,
    duration_ms INTEGER,
    truncated INTEGER NOT NULL DEFAULT 0,
    error_kind TEXT,
    compact_result_json TEXT,
    source_byte_count INTEGER,
    response_byte_count INTEGER,
    resource_mode TEXT,
    resource_stability_note TEXT,
    live_resource_uri TEXT,
    snapshot_resource_uri TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_dynamic_invocations_tool ON dynamic_tool_invocations(tool_id);
CREATE INDEX IF NOT EXISTS idx_dynamic_invocations_created ON dynamic_tool_invocations(created_at);

CREATE TABLE IF NOT EXISTS context_items (
    item_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    origin_item_id TEXT,
    workflow_id TEXT,
    source_namespace TEXT,
    kind TEXT NOT NULL,
    source_uri TEXT NOT NULL,
    path TEXT,
    content_hash TEXT NOT NULL,
    chunk_hash TEXT NOT NULL,
    summary_l0 TEXT,
    summary_l1 TEXT,
    preview TEXT,
    token_estimate INTEGER NOT NULL DEFAULT 0,
    byte_count INTEGER NOT NULL DEFAULT 0,
    secret_scan_status TEXT NOT NULL DEFAULT 'unknown',
    freshness_status TEXT NOT NULL DEFAULT 'unknown',
    confidence REAL,
    noise_score REAL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_items_project ON context_items(project_id);
CREATE INDEX IF NOT EXISTS idx_context_items_origin ON context_items(origin_item_id);
CREATE INDEX IF NOT EXISTS idx_context_items_workflow ON context_items(workflow_id);
CREATE INDEX IF NOT EXISTS idx_context_items_kind ON context_items(kind);
CREATE INDEX IF NOT EXISTS idx_context_items_path ON context_items(path);
CREATE INDEX IF NOT EXISTS idx_context_items_content_hash ON context_items(content_hash);

CREATE TABLE IF NOT EXISTS context_edges (
    edge_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    from_item_id TEXT NOT NULL,
    to_item_id TEXT NOT NULL,
    edge_kind TEXT NOT NULL,
    confidence REAL,
    evidence TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_edges_project ON context_edges(project_id);
CREATE INDEX IF NOT EXISTS idx_context_edges_from ON context_edges(from_item_id);
CREATE INDEX IF NOT EXISTS idx_context_edges_to ON context_edges(to_item_id);

CREATE TABLE IF NOT EXISTS context_packs (
    pack_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    workflow_id TEXT,
    request_hash TEXT NOT NULL,
    max_tokens INTEGER NOT NULL DEFAULT 0,
    selected_items_json TEXT NOT NULL DEFAULT '[]',
    omitted_items_json TEXT NOT NULL DEFAULT '[]',
    budget_decision_json TEXT NOT NULL DEFAULT '{}',
    trace_id TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_packs_project ON context_packs(project_id);
CREATE INDEX IF NOT EXISTS idx_context_packs_workflow ON context_packs(workflow_id);
CREATE INDEX IF NOT EXISTS idx_context_packs_created ON context_packs(created_at);

CREATE TABLE IF NOT EXISTS context_pins (
    pin_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    item_id TEXT NOT NULL,
    pin_kind TEXT NOT NULL,
    reason TEXT,
    ttl_seconds INTEGER,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_pins_project ON context_pins(project_id);
CREATE INDEX IF NOT EXISTS idx_context_pins_item ON context_pins(item_id);

CREATE TABLE IF NOT EXISTS context_usage_events (
    event_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    workflow_id TEXT,
    provider_id TEXT,
    model_id TEXT,
    estimated_input_tokens INTEGER,
    reported_input_tokens INTEGER,
    estimated_output_tokens INTEGER,
    reported_output_tokens INTEGER,
    cache_read_tokens INTEGER,
    cache_write_tokens INTEGER,
    raw_tokens_avoided INTEGER,
    compact_tokens_sent INTEGER,
    quality_label TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_context_usage_project ON context_usage_events(project_id);
CREATE INDEX IF NOT EXISTS idx_context_usage_workflow ON context_usage_events(workflow_id);
CREATE INDEX IF NOT EXISTS idx_context_usage_created ON context_usage_events(created_at);

CREATE TABLE IF NOT EXISTS browser_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
";
