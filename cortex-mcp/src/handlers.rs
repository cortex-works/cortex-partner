mod protocol;
pub mod server;

pub use protocol::{McpRequest, McpResponse};

pub mod cortex_handlers {
    use std::{
        collections::BTreeSet,
        fmt::Write,
        path::Path,
        path::PathBuf,
        process::Command,
        sync::mpsc::{self, SyncSender},
        sync::{Arc, Mutex},
    };

    use cortex_core::{
        architecture_next::build_architecture_next_plan,
        contracts::{advertised_mcp_tools, mcp_tools},
        execution::ProviderExecutionPolicy,
        registry::ProviderRegistry,
        secret_scan::{SecretScanMode, scan_text},
        tool_broker::local_readonly_tools,
        types::{CompactToolResult, ToolResultCompression, ToolResultKind, ToolResultSafety},
        valve::{ContextFitter, hash_input},
        write_approval::{
            WriteApprovalIssueRequest, WriteApprovalIssuerMode, WriteApprovalScope,
            issue_write_approval_token,
        },
        write_approval_issuer::build_approval_issuer_state,
        write_approval_validation::build_approval_validation_chain,
        write_confirmation::{WriteConfirmationRequest, build_write_confirmation_preview},
        write_execute_real::build_write_execute_real_state,
        write_executor::{
            WriteExecutionBlocker, WriteExecutionDecision, WriteExecutionResult, WriteExecutorMode,
            build_write_execution_decision, build_write_execution_production_check,
            build_write_production_guard_status,
        },
        write_explicit_enablement::build_explicit_enablement_state,
        write_fixture_executor::build_fixture_executor_status,
        write_patch_application::build_patch_application_state,
        write_plan::{
            DEFAULT_DIFF_PREVIEW_MAX_LINES, WritePlan, WritePlanDirtyTreePolicyStatus,
            WritePlanOperationKind, WritePlanRequest, build_dry_run_write_plan,
        },
        write_preflight::{WritePreflightRequest, build_write_preflight_decision},
        write_production_audit_ledger::build_production_audit_ledger_state,
        write_readiness_decision::build_write_readiness_decision,
        write_readiness_freeze::build_write_readiness_freeze,
        write_recovery::build_write_recovery_packet,
        write_recovery_restore_validation::build_recovery_restore_validation,
        write_recovery_snapshot::build_recovery_snapshot_state,
        write_repo_executor::{
            RepoExecutorApprovalArtifact, RepoExecutorApprovalScope, RepoExecutorOperation,
            RepoExecutorPreflightDecision, build_repo_executor_approval_decision,
            build_repo_executor_preflight, build_repo_executor_recovery_plan,
            build_repo_executor_status, detect_repo_executor_dirty_tree_status,
        },
        write_signing_policy::build_signing_policy_state,
        write_validation_chain::build_validation_chain_state,
    };
    use cortex_storage::{
        db::{
            ArenaStore, CliEngineInvocationStore, CliEngineValidationStore, CouncilStore, Database,
            JobStore, ResultStore, ToolInvocationStore, WriteAuditStorageSummary,
        },
        scheduler::{SchedulerConfig, SchedulerReport, WorkerScheduler},
        worker::{WorkerRuntime, load_runtime_into_registry},
    };
    use serde_json::Value;

    use super::{McpRequest, McpResponse};

    pub struct CortexHandlers {
        db: Arc<Mutex<Option<Database>>>,
        db_path: Option<PathBuf>,
        scheduler_tx: Arc<Mutex<Option<SyncSender<String>>>>,
    }

    const RESOURCE_LIST_MAX_ITEMS: usize = 48;
    const RESOURCE_LIST_JOB_LIMIT: usize = RESOURCE_LIST_MAX_ITEMS / 3;
    const RESOURCE_EVENTS_LIMIT: usize = 50;
    const RESOURCE_PROJECT_BRIEF_LIMIT: usize = 800;
    const RESOURCE_TOOL_AUDIT_LIMIT: usize = 50;
    const RESOURCE_TEXT_PREVIEW_LIMIT: usize = 160;
    const RESOURCE_BRIEF_PREVIEW_LIMIT: usize = 240;
    const RESOURCE_COUNCIL_ASSIGNMENT_LIMIT: usize = 25;
    const RESOURCE_COUNCIL_OUTPUT_LIMIT: usize = 25;
    const RESOURCE_CLI_ENGINE_AUDIT_LIMIT: usize = 25;
    const BATCH_MAX_ITEMS: usize = 20;
    const BATCH_SUMMARY_LIMIT: usize = 20;
    const DYNAMIC_RESOURCE_EXAMPLE_QUERY: &str = "compact";

    impl Default for CortexHandlers {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CortexHandlers {
        fn cap_text(text: &str, max_chars: usize) -> (String, bool) {
            let capped: String = text.chars().take(max_chars).collect();
            let truncated = text.chars().count() > max_chars;
            (capped, truncated)
        }

        fn redact_sensitive_text(text: &str) -> String {
            text.replace("SECRET_SHOULD_NOT_APPEAR", "[REDACTED_SECRET]")
        }

        pub fn new() -> Self {
            Self {
                db: Arc::new(Mutex::new(None)),
                db_path: None,
                scheduler_tx: Arc::new(Mutex::new(None)),
            }
        }

        pub fn with_db_path(path: PathBuf) -> Self {
            Self {
                db: Arc::new(Mutex::new(None)),
                db_path: Some(path),
                scheduler_tx: Arc::new(Mutex::new(None)),
            }
        }

        fn data_dir() -> PathBuf {
            std::env::var("CORTEX_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    let home = std::env::var("HOME")
                        .or_else(|_| std::env::var("USERPROFILE"))
                        .unwrap_or_else(|_| ".".into());
                    PathBuf::from(home).join(".cortex")
                })
        }

        fn db_path() -> PathBuf {
            Self::data_dir().join("cortex.db")
        }

        fn resolved_db_path(&self) -> PathBuf {
            self.db_path.clone().unwrap_or_else(Self::db_path)
        }

        fn runtime_registry(db: &Database) -> Result<ProviderRegistry, String> {
            let mut registry = ProviderRegistry::new();
            let config_path = std::env::var("CORTEX_CONFIG_PATH")
                .unwrap_or_else(|_| "config/default-providers.json".into());

            if std::path::Path::new(&config_path).exists() {
                let content = std::fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
                let configs: Vec<cortex_core::types::ProviderConfig> =
                    serde_json::from_str(&content).map_err(|e| e.to_string())?;
                registry.load_configs(configs);
            }

            load_runtime_into_registry(db, &mut registry);
            Ok(registry)
        }

        fn provider_execution_policy() -> Result<ProviderExecutionPolicy, String> {
            ProviderExecutionPolicy::from_env_with_mode_var("CORTEX_MCP_PROVIDER_MODE")
                .map_err(|e| e.to_string())
        }

        fn mark_job_failed(db: &Database, job_id: &str, message: &str) {
            let store = JobStore::new(db.conn());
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

        fn mark_job_deferred(db: &Database, job_id: &str) {
            let store = JobStore::new(db.conn());
            let _ = store.insert_job_event(
                &uuid::Uuid::new_v4().to_string(),
                job_id,
                "deferred",
                "Job deferred by scheduler",
                None,
            );
        }

        fn is_deferred_state(state: &str) -> bool {
            matches!(
                state,
                "queued"
                    | "running"
                    | "reserved"
                    | "retrying"
                    | "waiting_rate_limit"
                    | "fallback_switching"
                    | "partial_ready"
            )
        }

        fn scheduler_config(queue_capacity: usize) -> SchedulerConfig {
            SchedulerConfig {
                queue_capacity: queue_capacity.max(1),
                max_active_jobs: 1,
                max_jobs_per_project: 1,
                ..SchedulerConfig::default()
            }
        }

        fn run_scheduler_recovery(path: &Path, limit: usize) -> Result<SchedulerReport, String> {
            let db = Database::open(path).map_err(|e| e.to_string())?;
            db.migrate().map_err(|e| e.to_string())?;
            let registry = Self::runtime_registry(&db)?;
            let policy = Self::provider_execution_policy()?;
            let scheduler =
                WorkerScheduler::new(Self::scheduler_config(limit), db, registry, policy)
                    .map_err(|e| e.to_string())?;
            scheduler
                .enqueue_pending(limit)
                .map_err(|e| e.to_string())?;
            Ok(scheduler.run_until_idle(limit.max(1)))
        }

        fn run_scheduler_job(path: &Path, job_id: &str) -> Result<(), String> {
            let db = Database::open(path).map_err(|e| e.to_string())?;
            db.migrate().map_err(|e| e.to_string())?;
            let registry = Self::runtime_registry(&db)?;
            let policy = Self::provider_execution_policy()?;
            let scheduler = WorkerScheduler::new(Self::scheduler_config(1), db, registry, policy)
                .map_err(|e| e.to_string())?;
            scheduler.enqueue(job_id).map_err(|e| e.to_string())?;
            let report = scheduler.run_until_idle(1);

            if report.failed > 0 || report.completed > 0 {
                return Ok(());
            }

            let verify_db = Database::open(path).map_err(|e| e.to_string())?;
            let store = JobStore::new(verify_db.conn());
            if let Ok(Some(job)) = store.get_job(job_id) {
                if job.state == "failed" || job.state == "done" {
                    return Ok(());
                }

                if Self::is_deferred_state(job.state.as_str()) {
                    Self::mark_job_deferred(&verify_db, job_id);
                    return Ok(());
                }

                Self::mark_job_failed(
                    &verify_db,
                    job_id,
                    &format!(
                        "scheduler invariant violation: unexpected non-terminal state {}",
                        job.state
                    ),
                );
            }

            Ok(())
        }

        fn ensure_scheduler_dispatcher(&self) -> Result<SyncSender<String>, String> {
            let mut guard = self.scheduler_tx.lock().map_err(|e| e.to_string())?;
            if let Some(sender) = guard.as_ref() {
                return Ok(sender.clone());
            }

            let path = self.resolved_db_path();
            let (sender, receiver) = mpsc::sync_channel::<String>(64);
            let thread_path = path.clone();
            std::thread::spawn(move || {
                while let Ok(job_id) = receiver.recv() {
                    if let Err(err) = Self::run_scheduler_job(&thread_path, &job_id) {
                        eprintln!(
                            "[cortex-mcp] scheduler dispatch failed for {}: {}",
                            job_id, err
                        );
                    }
                }
            });
            *guard = Some(sender.clone());
            Ok(sender)
        }

        fn dispatch_scheduler_job(&self, job_id: String) -> Result<(), String> {
            let sender = self.ensure_scheduler_dispatcher()?;
            match sender.try_send(job_id) {
                Ok(()) => Ok(()),
                Err(mpsc::TrySendError::Full(_)) => {
                    Err("scheduler dispatch backpressure".to_string())
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    Err("scheduler dispatch unavailable: disconnected".to_string())
                }
            }
        }

        pub fn init_db(&self) -> Result<(), String> {
            let mut guard = self.db.lock().unwrap();
            if guard.is_some() {
                return Ok(());
            }

            let path = self.resolved_db_path();
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let db = Database::open(&path).map_err(|e| e.to_string())?;
            db.migrate().map_err(|e| e.to_string())?;
            *guard = Some(db);

            eprintln!("[cortex-mcp] database opened at {}", path.display());
            Ok(())
        }

        pub fn handle(&self, request: &McpRequest) -> McpResponse {
            match request.method.as_str() {
                "initialize" => self.handle_initialize(request),
                "tools/list" => self.handle_tools_list(request),
                "tools/call" => self.handle_tools_call(request),
                "resources/list" => self.handle_resources_list(request),
                "resources/read" => self.handle_resources_read(request),
                "resources/templates/list" => self.handle_resource_templates_list(request),
                _ => McpResponse::error(
                    request.id.clone(),
                    -32601,
                    &format!("Method not found: {}", request.method),
                ),
            }
        }

        fn handle_initialize(&self, request: &McpRequest) -> McpResponse {
            if let Err(e) = self.init_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            if recover_on_init_enabled() {
                let recovered = Self::run_scheduler_recovery(&self.resolved_db_path(), 100);
                if let Ok(report) = recovered {
                    eprintln!(
                        "[cortex-mcp] recovery: recovered={} completed={} skipped={} failed={}",
                        report.recovered, report.completed, report.skipped, report.failed,
                    );
                }
            }

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                    },
                    "serverInfo": {
                        "name": "cortex-partner",
                        "version": "0.1.0",
                    },
                }),
            )
        }

        fn handle_tools_list(&self, request: &McpRequest) -> McpResponse {
            let include_hidden = request
                .params
                .get("include_hidden")
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            let mut tools: Vec<serde_json::Value> = if include_hidden {
                mcp_tools()
                    .iter()
                    .map(|t| advertise_tool_name(t.to_mcp_tool()))
                    .collect()
            } else {
                advertised_mcp_tools()
                    .iter()
                    .map(|t| advertise_tool_name(t.to_mcp_tool()))
                    .collect()
            };
            tools.extend(dynamic_mcp_tools().into_iter().map(advertise_tool_name));
            McpResponse::success(request.id.clone(), serde_json::json!({ "tools": tools }))
        }

        fn handle_resource_templates_list(&self, request: &McpRequest) -> McpResponse {
            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "resourceTemplates": [
                        {
                            "title": "Compact Snapshot Result",
                            "uriTemplate": "cortex://compact/tool-result/{invocation_id}",
                            "name": "Compact snapshot result",
                            "description": "Read compact JSON envelope for a dynamic tool snapshot by invocation_id. Safe, read-only, capped. No raw full outputs.",
                            "mimeType": "application/json",
                        },
                        {
                            "title": "Project File Preview",
                            "uriTemplate": "cortex://project/file-preview/{path}",
                            "name": "Project file preview",
                            "description": "Safe capped file preview. Bounded by source byte count. No secrets.",
                            "mimeType": "application/json",
                        },
                        {
                            "title": "Project Directory Listing",
                            "uriTemplate": "cortex://project/dir-list/{path}",
                            "name": "Project directory listing",
                            "description": "Safe capped directory listing.",
                            "mimeType": "application/json",
                        },
                        {
                            "title": "Project Text Search",
                            "uriTemplate": "cortex://project/search/{query}",
                            "name": "Project text search",
                            "description": "Safe capped text search result.",
                            "mimeType": "application/json",
                        },
                    ]
                }),
            )
        }

        fn handle_resources_list(&self, request: &McpRequest) -> McpResponse {
            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                let jobs = store
                    .list_jobs(None, RESOURCE_LIST_JOB_LIMIT)
                    .map_err(|e| e.to_string())?;
                let mut resources = Vec::new();
                let mut project_ids = BTreeSet::new();

                for job in jobs {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://job/{}/result", job.job_id),
                        "name": format!("Job {} result", job.job_id),
                        "description": format!("{} [{}]", job.tool_id, job.state),
                        "mimeType": "application/json",
                    }));
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://job/{}/events", job.job_id),
                        "name": format!("Job {} events", job.job_id),
                        "description": format!("Execution events for {}", job.job_id),
                        "mimeType": "application/json",
                    }));
                    project_ids.insert(job.project_id);
                }

                for project_id in &project_ids {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://project/{}/brief", project_id),
                        "name": format!("Project {} brief", project_id),
                        "description": format!("Recent summary for project {}", project_id),
                        "mimeType": "text/plain",
                    }));
                }

                resources.push(serde_json::json!({
                    "uri": "cortex://capabilities/local-readonly-tools",
                    "name": "Local Read-Only Tool Capabilities",
                    "description": "Catalog of local.readonly.* tools",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://tools/capabilities",
                    "name": "Tool Capabilities",
                    "description": "Canonical read-only tool capability catalog",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://tools/audit/recent",
                    "name": "Recent Tool Invocation Audit",
                    "description": "Recent local tool invocations captured in storage",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://cli-engines/configured",
                    "name": "Configured CLI Engines",
                    "description": "Configured CLI engines (safe metadata only)",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://cli-engines/audit/recent",
                    "name": "Recent CLI Engine Audit",
                    "description": "Recent CLI engine invocation audit rows",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://cli-engines/validation/recent",
                    "name": "Recent CLI Engine Validation",
                    "description": "Recent CLI engine validation outcomes",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": dynamic_project_file_preview_uri("README.md"),
                    "name": "Project README preview",
                    "description": "Safe capped preview for README.md",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": dynamic_project_dir_list_uri("."),
                    "name": "Project root directory list",
                    "description": "Safe capped directory listing for the project root",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": dynamic_project_search_uri(DYNAMIC_RESOURCE_EXAMPLE_QUERY),
                    "name": "Project search example",
                    "description": "Safe capped search preview for the query compact",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://git/status",
                    "name": "Git status summary",
                    "description": "Safe compact git status resource",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://git/diff-summary",
                    "name": "Git diff summary",
                    "description": "Safe compact git diff resource",
                    "mimeType": "application/json",
                }));
                resources.push(serde_json::json!({
                    "uri": "cortex://providers/health",
                    "name": "Provider health summary",
                    "description": "Safe compact provider health resource",
                    "mimeType": "application/json",
                }));

                let snapshots = db
                    .list_dynamic_tool_snapshots(8)
                    .map_err(|e| e.to_string())?;
                for row in snapshots {
                    let snapshot_uri = row
                        .snapshot_resource_uri
                        .clone()
                        .unwrap_or_else(|| dynamic_snapshot_resource_uri(&row.invocation_id));
                    let mode = row.resource_mode.as_deref().unwrap_or("metadata_only");
                    resources.push(serde_json::json!({
                        "uri": snapshot_uri,
                        "name": format!("Compact snapshot {}", row.tool_id),
                        "description": format!(
                            "Snapshot compact resource [{}] captured for invocation {}",
                            mode,
                            row.invocation_id
                        ),
                        "mimeType": "application/json",
                    }));
                }

                for engine_id in Self::configured_cli_engine_ids() {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://cli-engines/audit/{}", engine_id),
                        "name": format!("CLI Engine Audit {}", engine_id),
                        "description": format!("CLI engine audit rows for {}", engine_id),
                        "mimeType": "application/json",
                    }));
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://cli-engines/validation/{}", engine_id),
                        "name": format!("CLI Engine Validation {}", engine_id),
                        "description": format!("Latest CLI engine validation summary for {}", engine_id),
                        "mimeType": "application/json",
                    }));
                }

                for project_id in &project_ids {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://tools/audit/{}", project_id),
                        "name": format!("Tool Audit {}", project_id),
                        "description": format!("Project-scoped tool invocations for {}", project_id),
                        "mimeType": "application/json",
                    }));
                }

                let arena = ArenaStore::new(db.conn());
                let runs = arena.list_runs(10).map_err(|e| e.to_string())?;
                for run in runs {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://arena/{}/tool-events", run.arena_run_id),
                        "name": format!("Arena {} tool events", run.arena_run_id),
                        "description": format!("Compact arena tool-use events for {}", run.suite_id),
                        "mimeType": "application/json",
                    }));
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://arena/cli-engine/{}", run.arena_run_id),
                        "name": format!("Arena CLI Engine {}", run.arena_run_id),
                        "description": format!("CLI engine arena summary for {}", run.suite_id),
                        "mimeType": "application/json",
                    }));
                }

                let council = CouncilStore::new(db.conn());
                let plans = council.list_plans(None, 10).map_err(|e| e.to_string())?;
                for plan in plans {
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://council/{}/summary", plan.plan_id),
                        "name": format!("Council {} summary", plan.plan_id),
                        "description": format!("Council plan {} [{}]", plan.plan_id, plan.status),
                        "mimeType": "application/json",
                    }));
                    resources.push(serde_json::json!({
                        "uri": format!("cortex://council/{}/tool-audit", plan.plan_id),
                        "name": format!("Council {} tool audit", plan.plan_id),
                        "description": format!("Tool audit rows linked to council plan {}", plan.plan_id),
                        "mimeType": "application/json",
                    }));
                }

                resources.truncate(RESOURCE_LIST_MAX_ITEMS);
                Ok(resources)
            }) {
                Ok(resources) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({ "resources": resources }),
                ),
                Err(mut e) => {
                    e.id = request.id.clone();
                    e
                }
            }
        }

        fn handle_resources_read(&self, request: &McpRequest) -> McpResponse {
            let uri = request
                .params
                .get("uri")
                .and_then(|value| value.as_str())
                .unwrap_or("");

            if uri.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "uri is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let resource = match Self::parse_resource_uri(uri) {
                Some(resource) => resource,
                None => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        &format!("Unknown resource: {}", uri),
                    );
                }
            };

            match self.with_db(|db| match resource {
                ResourceUri::JobResult(job_id) => Self::read_job_result_resource(db, &job_id, uri),
                ResourceUri::JobEvents(job_id) => Self::read_job_events_resource(db, &job_id, uri),
                ResourceUri::ProjectBrief(project_id) => {
                    Self::read_project_brief_resource(db, &project_id, uri)
                }
                ResourceUri::SnapshotToolResult(invocation_id) => {
                    Self::read_dynamic_tool_snapshot_resource(db, &invocation_id, uri)
                }
                ResourceUri::ProjectFilePreview(path) => Self::read_dynamic_tool_resource(
                    uri,
                    "project.files.read",
                    serde_json::json!({ "path": path }),
                ),
                ResourceUri::ProjectDirList(path) => Self::read_dynamic_tool_resource(
                    uri,
                    "project.files.list",
                    serde_json::json!({ "path": path }),
                ),
                ResourceUri::ProjectSearch(query) => Self::read_dynamic_tool_resource(
                    uri,
                    "project.search_text",
                    serde_json::json!({ "query": query }),
                ),
                ResourceUri::GitStatus => Self::read_dynamic_tool_resource(
                    uri,
                    "project.git.status",
                    serde_json::json!({}),
                ),
                ResourceUri::GitDiffSummary => Self::read_dynamic_tool_resource(
                    uri,
                    "project.git.diff_summary",
                    serde_json::json!({}),
                ),
                ResourceUri::ProviderHealth => Self::read_dynamic_tool_resource(
                    uri,
                    "cortex.provider.health",
                    serde_json::json!({}),
                ),
                ResourceUri::CapabilitiesLocalReadonlyTools => {
                    Self::read_local_readonly_capabilities_resource(uri)
                }
                ResourceUri::ToolsCapabilities => {
                    Self::read_local_readonly_capabilities_resource(uri)
                }
                ResourceUri::ToolAuditRecent => Self::read_tool_audit_recent_resource(db, uri),
                ResourceUri::ToolAuditProject(project_id) => {
                    Self::read_tool_audit_project_resource(db, &project_id, uri)
                }
                ResourceUri::CliEnginesConfigured => {
                    Self::read_cli_engines_configured_resource(uri)
                }
                ResourceUri::CliEngineAuditRecent => {
                    Self::read_cli_engine_audit_recent_resource(db, uri)
                }
                ResourceUri::CliEngineValidationRecent => {
                    Self::read_cli_engine_validation_recent_resource(db, uri)
                }
                ResourceUri::CliEngineValidation(engine_id) => {
                    Self::read_cli_engine_validation_resource(db, &engine_id, uri)
                }
                ResourceUri::CliEngineAudit(engine_id) => {
                    Self::read_cli_engine_audit_resource(db, &engine_id, uri)
                }
                ResourceUri::ArenaToolEvents(run_id) => {
                    Self::read_arena_tool_events_resource(db, &run_id, uri)
                }
                ResourceUri::ArenaCliEngine(run_id) => {
                    Self::read_arena_cli_engine_resource(db, &run_id, uri)
                }
                ResourceUri::CouncilSummary(plan_id) => {
                    Self::read_council_summary_resource(db, &plan_id, uri)
                }
                ResourceUri::CouncilToolAudit(plan_id) => {
                    Self::read_council_tool_audit_resource(db, &plan_id, uri)
                }
            }) {
                Ok(result) => McpResponse::success(request.id.clone(), result),
                Err(mut e) => {
                    e.id = request.id.clone();
                    e
                }
            }
        }

        fn handle_tools_call(&self, request: &McpRequest) -> McpResponse {
            let requested_tool_name = request
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let tool_name = resolve_mcp_tool_name(requested_tool_name)
                .unwrap_or_else(|| requested_tool_name.to_string());

            let args = request
                .params
                .get("arguments")
                .cloned()
                .unwrap_or(Value::Null);

            match tool_name.as_str() {
                "cortex.submit" => self.handle_cortex_submit(request, &args),
                "cortex.status" => self.handle_cortex_status(request, &args),
                "cortex.result" => self.handle_cortex_result(request, &args),
                "cortex.run" => self.handle_cortex_run(request, &args),
                "cortex.batch" => self.handle_cortex_batch(request, &args),
                "cortex.resume_context" => self.handle_cortex_resume_context(request, &args),
                "cortex.write_plan_dry_run" => {
                    self.handle_cortex_write_plan_dry_run(request, &args)
                }
                "cortex.write_executor_decision_dry_run" => {
                    self.handle_cortex_write_executor_decision_dry_run(request, &args)
                }
                "cortex.write_fixture_executor_status" => {
                    self.handle_cortex_write_fixture_executor_status(request)
                }
                "cortex.write_production_guard_status" => {
                    self.handle_cortex_write_production_guard_status(request)
                }
                "cortex.approval_issuer_status" => {
                    self.handle_cortex_approval_issuer_status(request)
                }
                "cortex.approval_validation_chain" => {
                    self.handle_cortex_approval_validation_chain(request, &args)
                }
                "cortex.validation_chain_status" => {
                    self.handle_cortex_validation_chain_status(request)
                }
                "cortex.explicit_enablement_status" => {
                    self.handle_cortex_explicit_enablement_status(request)
                }
                "cortex.signing_policy_status" => self.handle_cortex_signing_policy_status(request),
                "cortex.recovery_snapshot_status" => {
                    self.handle_cortex_recovery_snapshot_status(request)
                }
                "cortex.recovery_restore_validation" => {
                    self.handle_cortex_recovery_restore_validation(request, &args)
                }
                "cortex.production_audit_ledger_status" => {
                    self.handle_cortex_production_audit_ledger_status(request)
                }
                "cortex.patch_application_status" => {
                    self.handle_cortex_patch_application_status(request)
                }
                "cortex.write_readiness_decision" => {
                    self.handle_cortex_write_readiness_decision(request)
                }
                "cortex.write_readiness_freeze_status" => {
                    self.handle_cortex_write_readiness_freeze_status(request)
                }
                "cortex.architecture_next_status" => {
                    self.handle_cortex_architecture_next_status(request)
                }
                "cortex.execute_real_status" => self.handle_cortex_execute_real_status(request),
                "cortex.write_approval_preview" => {
                    self.handle_cortex_write_approval_preview(request, &args)
                }
                "cortex.write_audit_status" => self.handle_cortex_write_audit_status(request),
                "cortex.write_recovery_preview" => {
                    self.handle_cortex_write_recovery_preview(request, &args)
                }
                "cortex.write_preflight_preview" => {
                    self.handle_cortex_write_preflight_preview(request, &args)
                }
                "cortex.write_confirmation_preview" => {
                    self.handle_cortex_write_confirmation_preview(request, &args)
                }
                "cortex.write_recovery_drill_status" => {
                    self.handle_cortex_write_recovery_drill_status(request)
                }
                "cortex.repo_executor_status" => self.handle_cortex_repo_executor_status(request),
                "cortex.repo_executor_preflight_preview" => {
                    self.handle_cortex_repo_executor_preflight_preview(request, &args)
                }
                "cortex.repo_executor_approval_preview" => {
                    self.handle_cortex_repo_executor_approval_preview(request, &args)
                }
                "cortex.repo_executor_recovery_requirements" => {
                    self.handle_cortex_repo_executor_recovery_requirements(request, &args)
                }
                _ => {
                    if let Some(result) = try_dynamic_tool(
                        request.id.clone(),
                        tool_name.as_str(),
                        &args,
                        Some(self.resolved_db_path()),
                    ) {
                        result
                    } else {
                        McpResponse::error(
                            request.id.clone(),
                            -32602,
                            &format!("Unknown tool: {}", requested_tool_name),
                        )
                    }
                }
            }
        }

        fn ensure_db(&self) -> Result<(), String> {
            let need_init = {
                let guard = self.db.lock().unwrap();
                guard.is_none()
            };
            if need_init {
                self.init_db()?;
            }
            Ok(())
        }

        #[allow(clippy::result_large_err)]
        fn with_db<F, R>(&self, f: F) -> Result<R, McpResponse>
        where
            F: FnOnce(&Database) -> Result<R, String>,
        {
            let guard = self.db.lock().unwrap();
            let db = guard.as_ref().ok_or_else(|| {
                McpResponse::error(Value::Null, -32603, "Database not initialized")
            })?;
            f(db).map_err(|e| McpResponse::error(Value::Null, -32603, &e))
        }

        fn handle_cortex_submit(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let tool = args
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("worker.answer_simple");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");

            if text.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "text is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let route_policy = args
                .get("route_policy")
                .and_then(|v| v.as_str())
                .unwrap_or("auto");
            let project_id = args
                .get("project_id")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-session");

            let job_id_str =
                match self.create_queued_job(tool, text, project_id, route_policy, None) {
                    Ok(job_id) => job_id,
                    Err(err) => return McpResponse::error(request.id.clone(), -32603, &err),
                };

            let (dispatch, poll_after_ms) = match self.dispatch_scheduler_job(job_id_str.clone()) {
                Ok(()) => ("enqueued", 100),
                Err(err) if err.contains("backpressure") => {
                    let _ = self.with_db(|db| {
                        JobStore::new(db.conn())
                            .insert_job_event(
                                &uuid::Uuid::new_v4().to_string(),
                                &job_id_str,
                                "dispatch_deferred",
                                "Scheduler dispatch deferred by backpressure",
                                None,
                            )
                            .map_err(|e| e.to_string())?;
                        Ok(())
                    });
                    ("backpressure", 500)
                }
                Err(err) => return McpResponse::error(request.id.clone(), -32603, &err),
            };

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "job_id": job_id_str,
                    "status": "queued",
                    "dispatch": dispatch,
                    "poll_after_ms": poll_after_ms,
                    "do_not_retry": true,
                }),
            )
        }

        fn handle_cortex_status(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let job_id = args.get("job_id").and_then(|v| v.as_str()).unwrap_or("");

            if job_id.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "job_id is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store.get_job(job_id).map_err(|e| e.to_string())
            }) {
                Ok(Some(job)) => {
                    let compact = job.compact_summary.as_deref().unwrap_or("");
                    let truncated = ContextFitter::truncate_middle(compact, 250);
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "job_id": job.job_id,
                            "state": job.state,
                            "progress": truncated,
                            "poll_after_ms": 250,
                            "do_not_retry": true,
                            "created_at": job.created_at,
                        }),
                    )
                }
                Ok(None) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "error": "not_found",
                        "message": "No job found with that ID",
                    }),
                ),
                Err(e) => e,
            }
        }

        fn handle_cortex_result(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let job_id = args.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
            let detail = args
                .get("detail")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if job_id.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "job_id is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let job = match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store.get_job(job_id).map_err(|e| e.to_string())
            }) {
                Ok(Some(job)) => job,
                Ok(None) => {
                    return McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "error": "not_found",
                            "message": "No job found with that ID",
                        }),
                    );
                }
                Err(e) => return e,
            };

            let job_state = job.state.clone();

            if job_state != "done" && job_state != "failed" {
                return McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "status": "not_ready",
                        "state": job_state,
                        "poll_after_ms": 250,
                        "do_not_retry": true,
                        "message": format!("Job is still {}. Poll status for progress.", job_state),
                    }),
                );
            }

            match self.with_db(|db| {
                let rstore = ResultStore::new(db.conn());
                rstore
                    .get_result_by_job_id(job_id)
                    .map_err(|e| e.to_string())
            }) {
                Ok(Some(result)) => {
                    let output = if detail {
                        result
                            .full_output
                            .as_deref()
                            .unwrap_or(&result.compact_output)
                            .to_string()
                    } else {
                        result.compact_output.clone()
                    };
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "job_id": result.job_id,
                            "output": output,
                            "output_mode": result.output_mode,
                            "token_estimate": result.token_estimate,
                            "created_at": result.created_at,
                        }),
                    )
                }
                Ok(None) => {
                    if job_state == "failed" {
                        McpResponse::success(
                            request.id.clone(),
                            serde_json::json!({
                                "status": "failed",
                                "state": job_state,
                                "do_not_retry": true,
                                "message": job.compact_summary.unwrap_or_else(|| "Job failed".to_string()),
                            }),
                        )
                    } else {
                        McpResponse::success(
                            request.id.clone(),
                            serde_json::json!({
                                "status": "not_ready",
                                "state": job_state,
                                "poll_after_ms": 250,
                                "do_not_retry": true,
                                "message": "Job is done but no result yet. Poll again shortly.",
                            }),
                        )
                    }
                }
                Err(e) => e,
            }
        }

        fn handle_cortex_run(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let _tool = args
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("worker.answer_simple");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");

            if text.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "text is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let run_db = match Database::open(&self.resolved_db_path()) {
                Ok(db) => db,
                Err(e) => return McpResponse::error(request.id.clone(), -32603, &e.to_string()),
            };
            if let Err(e) = run_db.migrate() {
                return McpResponse::error(request.id.clone(), -32603, &e.to_string());
            }

            let input_hash = hash_input(text);
            let job_id = cortex_core::types::JobId::new();
            let job_id_str = job_id.to_string();
            let project_id = args
                .get("project_id")
                .and_then(|v| v.as_str())
                .unwrap_or("mcp-session");

            let run_result: Result<_, String> = (|| {
                let store = JobStore::new(run_db.conn());
                store
                    .insert_job(
                        &job_id_str,
                        project_id,
                        _tool,
                        &input_hash,
                        "running",
                        "normal",
                        None,
                        None,
                        Some("auto"),
                        Some(&serde_json::json!({"input": text}).to_string()),
                    )
                    .map_err(|e| e.to_string())?;

                store
                    .insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id_str,
                        "running",
                        "Sync run started",
                        None,
                    )
                    .map_err(|e| e.to_string())?;

                let registry = Self::runtime_registry(&run_db)?;
                let policy = Self::provider_execution_policy()?;
                let completed = WorkerRuntime::complete_single_with_registry(
                    &run_db,
                    &job_id_str,
                    &registry,
                    &policy,
                );
                let job = store.get_job(&job_id_str).map_err(|e| e.to_string())?;
                let result = ResultStore::new(run_db.conn())
                    .get_result_by_job_id(&job_id_str)
                    .map_err(|e| e.to_string())?;

                Ok((completed, job, result))
            })();

            match run_result {
                Err(e) => McpResponse::error(request.id.clone(), -32603, &e),
                Ok((_, Some(job), Some(result))) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "job_id": job.job_id,
                        "output": result.compact_output,
                        "output_mode": result.output_mode,
                        "token_estimate": result.token_estimate,
                        "created_at": result.created_at,
                    }),
                ),
                Ok((completed, Some(job), None)) if job.state == "failed" || !completed => {
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "job_id": job.job_id,
                            "status": "failed",
                            "state": job.state,
                            "do_not_retry": true,
                            "message": job.compact_summary.unwrap_or_else(|| "Job failed".to_string()),
                        }),
                    )
                }
                Ok((_, Some(job), None)) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "job_id": job.job_id,
                        "status": "not_ready",
                        "state": job.state,
                    }),
                ),
                Ok((_, None, _)) => McpResponse::error(
                    request.id.clone(),
                    -32603,
                    "job disappeared during sync run",
                ),
            }
        }

        fn handle_cortex_batch(&self, request: &McpRequest, args: &Value) -> McpResponse {
            if let Some(batch_id) = args.get("batch_id").and_then(|value| value.as_str()) {
                if let Err(e) = self.ensure_db() {
                    return McpResponse::error(request.id.clone(), -32603, &e);
                }

                match self.with_db(|db| Self::read_batch_aggregate(db, batch_id)) {
                    Ok(payload) => return McpResponse::success(request.id.clone(), payload),
                    Err(e) => return e,
                }
            }

            let jobs = match args.get("jobs").and_then(|v| v.as_array()) {
                Some(items) => items,
                None => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "jobs array is required",
                    );
                }
            };

            if jobs.is_empty() {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "jobs array cannot be empty",
                );
            }

            if jobs.len() > BATCH_MAX_ITEMS {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!("batch size exceeds cap of {}", BATCH_MAX_ITEMS),
                );
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let project_id = args
                .get("project_id")
                .and_then(|value| value.as_str())
                .unwrap_or("mcp-session");
            let route_policy = args
                .get("route_policy")
                .and_then(|value| value.as_str())
                .unwrap_or("auto");
            let batch_id = cortex_core::types::JobId::new().to_string();

            let mut validated_jobs: Vec<(&str, &str, usize)> = Vec::new();
            for (index, job) in jobs.iter().enumerate() {
                let tool = job
                    .get("tool")
                    .and_then(|value| value.as_str())
                    .unwrap_or("worker.answer_simple");
                let text = job
                    .get("text")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                if text.is_empty() {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        &format!("batch job {} text is required", index),
                    );
                }
                validated_jobs.push((tool, text, index));
            }

            let parent_insert = self.with_db(|db| {
                let store = JobStore::new(db.conn());
                let metadata = serde_json::json!({
                    "kind": "batch_parent",
                    "batch_id": batch_id,
                    "project_id": project_id,
                    "child_job_ids": [],
                });
                store
                    .insert_job(
                        &batch_id,
                        project_id,
                        "worker.batch",
                        &hash_input(&batch_id),
                        "batch_pending",
                        "normal",
                        None,
                        None,
                        Some(route_policy),
                        Some(&metadata.to_string()),
                    )
                    .map_err(|e| e.to_string())?;
                store
                    .insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &batch_id,
                        "queued",
                        &format!("Batch accepted with {} jobs", validated_jobs.len()),
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(())
            });

            if let Err(e) = parent_insert {
                return e;
            }

            let mut child_job_ids = Vec::new();
            for (tool, text, index) in validated_jobs {
                let job_id = match self.create_queued_job(
                    tool,
                    text,
                    project_id,
                    route_policy,
                    Some(serde_json::json!({
                        "batch_id": batch_id,
                        "batch_index": index,
                    })),
                ) {
                    Ok(job_id) => job_id,
                    Err(err) => {
                        let _ = self.with_db(|db| {
                            JobStore::new(db.conn())
                                .insert_job_event(
                                    &uuid::Uuid::new_v4().to_string(),
                                    &batch_id,
                                    "dispatch_deferred",
                                    &format!("Batch child insert stopped at index {}", index),
                                    None,
                                )
                                .map_err(|e| e.to_string())?;
                            Ok(())
                        });
                        return McpResponse::error(request.id.clone(), -32603, &err);
                    }
                };
                child_job_ids.push(job_id);
            }

            let parent_finalize = self.with_db(|db| {
                let store = JobStore::new(db.conn());
                let metadata = serde_json::json!({
                    "kind": "batch_parent",
                    "batch_id": batch_id,
                    "project_id": project_id,
                    "child_job_ids": child_job_ids.clone(),
                });
                store
                    .update_job_metadata(&batch_id, &metadata.to_string())
                    .map_err(|e| e.to_string())?;
                store
                    .update_job_state(&batch_id, "batch_queued")
                    .map_err(|e| e.to_string())?;
                store
                    .update_job_compact_summary(
                        &batch_id,
                        &format!("Batch accepted with {} child jobs", child_job_ids.len()),
                    )
                    .map_err(|e| e.to_string())?;
                Ok(())
            });

            if let Err(e) = parent_finalize {
                return e;
            }

            for child_job_id in &child_job_ids {
                if let Err(err) = self.dispatch_scheduler_job(child_job_id.to_string()) {
                    if err.contains("backpressure") {
                        let _ = self.with_db(|db| {
                            let store = JobStore::new(db.conn());
                            store
                                .insert_job_event(
                                    &uuid::Uuid::new_v4().to_string(),
                                    child_job_id,
                                    "dispatch_deferred",
                                    "Scheduler dispatch deferred by backpressure",
                                    None,
                                )
                                .map_err(|e| e.to_string())?;
                            store
                                .insert_job_event(
                                    &uuid::Uuid::new_v4().to_string(),
                                    &batch_id,
                                    "dispatch_deferred",
                                    "One or more batch children deferred by scheduler backpressure",
                                    None,
                                )
                                .map_err(|e| e.to_string())?;
                            Ok(())
                        });
                        continue;
                    }
                    return McpResponse::error(request.id.clone(), -32603, &err);
                }
            }

            let aggregate = match self.with_db(|db| Self::read_batch_aggregate(db, &batch_id)) {
                Ok(payload) => payload,
                Err(e) => return e,
            };

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "batch_id": batch_id,
                    "child_job_ids": aggregate["child_job_ids"],
                    "total": aggregate["total"],
                    "poll_after_ms": 250,
                    "status": aggregate["status"],
                    "queued_count": aggregate["queued_count"],
                    "running_count": aggregate["running_count"],
                    "waiting_rate_limit_count": aggregate["waiting_rate_limit_count"],
                    "other_count": aggregate["other_count"],
                    "failed_count": aggregate["failed_count"],
                    "done_count": aggregate["done_count"],
                    "compact_summaries": aggregate["compact_summaries"],
                }),
            )
        }

        fn create_queued_job(
            &self,
            tool: &str,
            text: &str,
            project_id: &str,
            route_policy: &str,
            metadata_extra: Option<Value>,
        ) -> Result<String, String> {
            let job_id = cortex_core::types::JobId::new().to_string();
            let input_hash = hash_input(text);
            let metadata = match metadata_extra {
                Some(Value::Object(mut object)) => {
                    object.insert("input".to_string(), serde_json::json!(text));
                    Value::Object(object)
                }
                _ => serde_json::json!({"input": text}),
            };

            self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store
                    .insert_job(
                        &job_id,
                        project_id,
                        tool,
                        &input_hash,
                        "queued",
                        "normal",
                        None,
                        None,
                        Some(route_policy),
                        Some(&metadata.to_string()),
                    )
                    .map_err(|e| e.to_string())?;
                store
                    .insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id,
                        "queued",
                        "Job submitted",
                        None,
                    )
                    .map_err(|e| e.to_string())?;
                Ok(())
            })
            .map_err(|response| {
                response
                    .error
                    .as_ref()
                    .map(|err| err.message.clone())
                    .unwrap_or_else(|| "failed to insert job".to_string())
            })?;

            Ok(job_id)
        }

        fn read_batch_aggregate(db: &Database, batch_id: &str) -> Result<Value, String> {
            let store = JobStore::new(db.conn());
            let parent = store
                .get_job(batch_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("batch not found: {}", batch_id))?;
            let metadata = parent
                .metadata
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .ok_or_else(|| format!("batch metadata missing: {}", batch_id))?;
            if metadata
                .get("kind")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                != "batch_parent"
            {
                return Err(format!("job is not a batch parent: {}", batch_id));
            }

            let child_job_ids: Vec<String> = metadata
                .get("child_job_ids")
                .and_then(|value| value.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|value| value.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            let mut done_count = 0usize;
            let mut failed_count = 0usize;
            let mut queued_count = 0usize;
            let mut running_count = 0usize;
            let mut waiting_rate_limit_count = 0usize;
            let mut other_count = 0usize;
            let mut compact_summaries = Vec::new();

            for child_job_id in &child_job_ids {
                if let Some(child) = store.get_job(child_job_id).map_err(|e| e.to_string())? {
                    match child.state.as_str() {
                        "done" => done_count += 1,
                        "failed" => failed_count += 1,
                        "queued" => queued_count += 1,
                        "running" => running_count += 1,
                        "waiting_rate_limit" => waiting_rate_limit_count += 1,
                        _ => other_count += 1,
                    }

                    if compact_summaries.len() < BATCH_SUMMARY_LIMIT {
                        let summary = child
                            .compact_summary
                            .clone()
                            .filter(|value| !value.trim().is_empty())
                            .unwrap_or_else(|| {
                                child
                                    .metadata
                                    .as_deref()
                                    .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                                    .and_then(|json| {
                                        json.get("input")
                                            .and_then(|value| value.as_str())
                                            .map(str::to_string)
                                    })
                                    .unwrap_or_else(|| "(no summary)".to_string())
                            });
                        compact_summaries.push(serde_json::json!({
                            "job_id": child.job_id,
                            "state": child.state,
                            "summary": ContextFitter::compact_result(&summary, 120),
                        }));
                    }
                }
            }

            let total = child_job_ids.len();
            let status = if total > 0 && done_count == total {
                "done"
            } else if failed_count > 0
                && queued_count == 0
                && running_count == 0
                && waiting_rate_limit_count == 0
            {
                "failed"
            } else if running_count > 0 {
                "running"
            } else if waiting_rate_limit_count > 0 {
                "waiting_rate_limit"
            } else if queued_count > 0 {
                "queued"
            } else {
                "mixed"
            };

            let parent_state = match status {
                "queued" => "batch_queued",
                "running" => "batch_running",
                "waiting_rate_limit" => "batch_waiting_rate_limit",
                "failed" => "failed",
                "mixed" => "batch_mixed",
                _ => "done",
            };
            let summary = format!(
                "batch {}: done={} failed={} queued={} running={} waiting_rate_limit={} other={}",
                batch_id,
                done_count,
                failed_count,
                queued_count,
                running_count,
                waiting_rate_limit_count,
                other_count
            );
            let _ = store.update_job_state(batch_id, parent_state);
            let _ = store.update_job_compact_summary(
                batch_id,
                &ContextFitter::compact_result(&summary, 250),
            );

            Ok(serde_json::json!({
                "batch_id": batch_id,
                "child_job_ids": child_job_ids,
                "total": total,
                "poll_after_ms": 250,
                "do_not_retry": true,
                "status": status,
                "done_count": done_count,
                "failed_count": failed_count,
                "queued_count": queued_count,
                "running_count": running_count,
                "waiting_rate_limit_count": waiting_rate_limit_count,
                "other_count": other_count,
                "compact_summaries": compact_summaries,
            }))
        }

        fn handle_cortex_resume_context(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let project_id = args
                .get("project_id")
                .and_then(|v| v.as_str())
                .unwrap_or("default");

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                let jobs = store
                    .list_jobs_by_project(project_id, None, 10)
                    .map_err(|e| e.to_string())?;
                let brief = store
                    .project_brief(project_id, 10, 800)
                    .map_err(|e| e.to_string())?;
                let summary: Vec<serde_json::Value> = jobs
                    .iter()
                    .map(|j| {
                        serde_json::json!({
                            "job_id": j.job_id,
                            "tool": j.tool_id,
                            "state": j.state,
                            "compact": j.compact_summary,
                        })
                    })
                    .collect();
                Ok((project_id, brief, summary))
            }) {
                Ok((pid, brief, summary)) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "project_id": pid,
                        "brief": brief,
                        "recent_jobs": summary,
                        "message": format!("{} recent jobs found", summary.len()),
                    }),
                ),
                Err(e) => e,
            }
        }

        fn handle_cortex_write_plan_dry_run(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let plan =
                match Self::build_mcp_write_plan(request, args, "mcp.cortex.write_plan_dry_run") {
                    Ok(plan) => plan,
                    Err(response) => return *response,
                };
            let plan_value = serde_json::to_value(&plan).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_plan_dry_run",
                    "dry_run_only": true,
                    "execution_enabled": false,
                    "write_tools_enabled": false,
                    "sandbox_eligible": plan.sandbox_eligible,
                    "sandbox_execution_enabled": plan.sandbox_execution_enabled,
                    "production_execution_enabled": plan.production_execution_enabled,
                    "approval_issue_preview_available": true,
                    "audit_ledger_preview_available": true,
                    "rollback_preview_available": true,
                    "approval_required": plan.approval_required,
                    "path_policy_status": plan.path_policy.status,
                    "blocked_reason": plan.blocked_reason,
                    "safety_findings": plan.safety_report.safety_findings,
                    "plan": plan_value.clone(),
                    "structuredContent": plan_value,
                    "content": [{
                        "type": "text",
                        "text": Self::write_plan_summary_text(&plan),
                    }],
                }),
            )
        }

        fn handle_cortex_write_executor_decision_dry_run(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let plan = match Self::build_mcp_write_plan(
                request,
                args,
                "mcp.cortex.write_executor_decision_dry_run",
            ) {
                Ok(plan) => plan,
                Err(response) => return *response,
            };
            let requested_mode = args
                .get("mode")
                .and_then(|value| value.as_str())
                .unwrap_or("fixture_only");
            let decision = match requested_mode {
                "disabled" => build_write_execution_decision(&plan, WriteExecutorMode::Disabled),
                "fixture_only" => {
                    build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly)
                }
                "production_check" => build_write_execution_production_check(&plan),
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "mode must be one of disabled, fixture_only, production_check",
                    );
                }
            };
            let plan_value = serde_json::to_value(&plan).unwrap_or_else(|_| serde_json::json!({}));
            let decision_value =
                serde_json::to_value(&decision).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_executor_decision_dry_run",
                    "dry_run_only": true,
                    "execution_enabled": false,
                    "mcp_executable_write_tools": false,
                    "executor_mode": requested_mode,
                    "executor_state": decision.state,
                    "fixture_execution_enabled": decision.fixture_execution_enabled,
                    "production_execution_enabled": decision.production_execution_enabled,
                    "repo_mutation_allowed": decision.repo_mutation_allowed,
                    "write_tools_enabled": plan.write_tools_enabled,
                    "blockers": decision.blockers,
                    "plan": plan_value.clone(),
                    "decision": decision_value.clone(),
                    "structuredContent": {
                        "plan": plan_value,
                        "decision": decision_value,
                    },
                    "content": [{
                        "type": "text",
                        "text": Self::write_executor_decision_summary_text(&decision, requested_mode),
                    }],
                }),
            )
        }

        fn handle_cortex_write_fixture_executor_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_fixture_executor_status();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_fixture_executor_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "cli_apply_available": status.cli_apply_available,
                    "cli_rollback_available": status.cli_rollback_available,
                    "temp_fixture_root_only": status.temp_fixture_root_only,
                    "repo_root_write_allowed": status.repo_root_write_allowed,
                    "production_execution_allowed": status.production_execution_allowed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_fixture_executor_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_write_production_guard_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_write_production_guard_status();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_production_guard_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_execute_real_available": status.production_execute_real_available,
                    "repo_root_write_allowed": status.repo_root_write_allowed,
                    "production_executor_status": status.production_executor_status,
                    "production_attempt_result": status.production_attempt_result,
                    "blockers": status.blockers,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_production_guard_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_execute_real_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_write_execute_real_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.execute_real_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "execute_real_status": status_value
                        .get("execute_real_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "execute_real_available": status.execute_real_available,
                    "repo_root_execution_enabled": status.repo_root_execution_enabled,
                    "repo_root_mutation_allowed": status.repo_root_mutation_allowed,
                    "write_tools_enabled": status.write_tools_enabled,
                    "primary_reason": status_value
                        .get("primary_reason")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "no_action_control": status.no_action_control,
                    "no_write_performed": status.no_write_performed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::execute_real_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_approval_issuer_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_approval_issuer_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.approval_issuer_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "approval_issuer_status": status_value
                        .get("approval_issuer_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "approval_issuer_available": status.approval_issuer_available,
                    "production_token_issuance_available": status.production_token_issuance_available,
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "no_token_issued": status.no_token_issued,
                    "no_signature_created": status.no_signature_created,
                    "no_write_performed": status.no_write_performed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::approval_issuer_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_signing_policy_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_signing_policy_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.signing_policy_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "signing_policy_status": status_value
                        .get("signing_policy_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "signing_available": status.signing_available,
                    "signature_required": status.signature_required,
                    "key_source_required": status.key_source_required,
                    "operator_identity_required": status.operator_identity_required,
                    "timestamp_required": status.timestamp_required,
                    "proof_binding_required": status.proof_binding_required,
                    "production_signature_available": status.production_signature_available,
                    "private_key_material_configured": status.private_key_material_configured,
                    "key_files_read": status.key_files_read,
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "no_signature_created": status.no_signature_created,
                    "no_write_performed": status.no_write_performed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::signing_policy_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_recovery_snapshot_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_recovery_snapshot_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.recovery_snapshot_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "recovery_snapshot_status": status_value
                        .get("recovery_snapshot_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "snapshot_capture_available": status.snapshot_capture_available,
                    "restore_available": status.restore_available,
                    "repo_root_snapshot_allowed": status.repo_root_snapshot_allowed,
                    "required_snapshot_types": status_value
                        .get("required_snapshot_types")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "no_snapshot_captured": status.no_snapshot_captured,
                    "target_files_copied": status.target_files_copied,
                    "repo_mutation_detected": status.repo_mutation_detected,
                    "no_restore_performed": status.no_restore_performed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::recovery_snapshot_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_validation_chain_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_validation_chain_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.validation_chain_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "validation_chain_status": status_value
                        .get("validation_chain_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "validation_passed": status.validation_passed,
                    "required_checks": status_value
                        .get("required_checks")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "repo_mutation_detected": status.repo_mutation_detected,
                    "no_write_performed": status.no_write_performed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::validation_chain_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_explicit_enablement_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_explicit_enablement_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.explicit_enablement_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "explicit_enablement_status": status_value
                        .get("explicit_enablement_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "enablement_allowed": status.enablement_allowed,
                    "execute_real_allowed": status.execute_real_allowed,
                    "repo_root_execution_allowed": status.repo_root_execution_allowed,
                    "execute_real_status": status_value
                        .get("execute_real_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "repo_executor_design_status": status_value
                        .get("repo_executor_design_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "repo_executor_gate_status": status_value
                        .get("repo_executor_gate_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "approval_issuer_status": status_value
                        .get("approval_issuer_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "signing_policy_status": status_value
                        .get("signing_policy_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "validation_chain_status": status_value
                        .get("validation_chain_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "explicit_enablement_status": status_value
                        .get("explicit_enablement_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "execute_real_allowed": status.execute_real_allowed,
                    "repo_root_execution_allowed": status.repo_root_execution_allowed,
                    "recovery_snapshot_status": status_value
                        .get("recovery_snapshot_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "production_audit_ledger_status": status_value
                        .get("production_audit_ledger_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "patch_application_status": status_value
                        .get("patch_application_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_prerequisites": status_value
                        .get("required_prerequisites")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::explicit_enablement_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_recovery_restore_validation(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight_json = match args.get("preflight_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "preflight_json is required",
                    );
                }
            };
            let recovery_plan_json = match args
                .get("recovery_plan_json")
                .and_then(|value| value.as_str())
            {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "recovery_plan_json is required",
                    );
                }
            };
            let snapshot_status_json = match args
                .get("snapshot_status_json")
                .and_then(|value| value.as_str())
            {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "snapshot_status_json is required",
                    );
                }
            };

            let preflight: RepoExecutorPreflightDecision =
                match serde_json::from_str(preflight_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "preflight_json must be valid repo executor preflight JSON",
                        );
                    }
                };
            let recovery_plan: cortex_core::write_repo_executor::RepoExecutorRecoveryPlan =
                match serde_json::from_str(recovery_plan_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "recovery_plan_json must be valid repo executor recovery plan JSON",
                        );
                    }
                };
            let snapshot_status: cortex_core::write_recovery_snapshot::RecoverySnapshotState =
                match serde_json::from_str(snapshot_status_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "snapshot_status_json must be valid recovery snapshot status JSON",
                        );
                    }
                };

            let status =
                build_recovery_restore_validation(&preflight, &recovery_plan, &snapshot_status);
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.recovery_restore_validation",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "recovery_restore_validation_status": status_value
                        .get("recovery_restore_validation_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "recovery_status": status_value
                        .get("recovery_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "recovery_snapshot_status": status_value
                        .get("recovery_snapshot_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "snapshot_capture_available": status.snapshot_capture_available,
                    "restore_available": status.restore_available,
                    "repo_root_snapshot_allowed": status.repo_root_snapshot_allowed,
                    "recovery_plan_ready": status.recovery_plan_ready,
                    "restore_allowed": status.restore_allowed,
                    "no_restore_performed": status.no_restore_performed,
                    "no_write_performed": status.no_write_performed,
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::recovery_restore_validation_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_production_audit_ledger_status(
            &self,
            request: &McpRequest,
        ) -> McpResponse {
            let status = build_production_audit_ledger_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.production_audit_ledger_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_audit_ledger_status": status_value
                        .get("production_audit_ledger_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "production_audit_write_available": status.production_audit_write_available,
                    "required_event_kinds": status_value
                        .get("required_event_kinds")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "tamper_evidence_required": status.tamper_evidence_required,
                    "append_only_required": status.append_only_required,
                    "external_export_required": status.external_export_required,
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "no_production_audit_written": status.no_production_audit_written,
                    "existing_audit_paths_are_non_production": status.existing_audit_paths_are_non_production,
                    "repo_mutation_detected": status.repo_mutation_detected,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::production_audit_ledger_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_patch_application_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_patch_application_state();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.patch_application_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "patch_application_status": status_value
                        .get("patch_application_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "apply_available": status.apply_available,
                    "no_patch_applied": status.no_patch_applied,
                    "supported_patch_formats": status_value
                        .get("supported_patch_formats")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "required_checks": status_value
                        .get("required_checks")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "primary_blocker": status_value
                        .get("primary_blocker")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "repo_mutation_detected": status.repo_mutation_detected,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::patch_application_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_write_readiness_decision(&self, request: &McpRequest) -> McpResponse {
            let proof_health = Self::load_write_readiness_proof_health();
            self.handle_cortex_write_readiness_decision_with_proof_health(request, &proof_health)
        }

        fn handle_cortex_write_readiness_freeze_status(&self, request: &McpRequest) -> McpResponse {
            let proof_health = Self::load_write_readiness_proof_health();
            self.handle_cortex_write_readiness_freeze_status_with_proof_health(
                request,
                &proof_health,
            )
        }

        fn handle_cortex_architecture_next_status(&self, request: &McpRequest) -> McpResponse {
            let proof_health = Self::load_write_readiness_proof_health();
            self.handle_cortex_architecture_next_status_with_proof_health(request, &proof_health)
        }

        fn handle_cortex_write_readiness_decision_with_proof_health(
            &self,
            request: &McpRequest,
            proof_health: &Value,
        ) -> McpResponse {
            let status = build_write_readiness_decision(proof_health);
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_readiness_decision",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "write_readiness_status": status_value
                        .get("write_readiness_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "enablement_allowed": status.enablement_allowed,
                    "execute_real_status": status_value
                        .get("execute_real_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "repo_executor_design_status": status_value
                        .get("repo_executor_design_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "repo_executor_gate_status": status_value
                        .get("repo_executor_gate_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "repo_root_execution_enabled": status.repo_root_execution_enabled,
                    "repo_root_mutation_allowed": status.repo_root_mutation_allowed,
                    "approval_issuer_status": status_value
                        .get("approval_issuer_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "signing_policy_status": status_value
                        .get("signing_policy_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "validation_chain_status": status_value
                        .get("validation_chain_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "explicit_enablement_status": status_value
                        .get("explicit_enablement_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "execute_real_allowed": status.execute_real_allowed,
                    "repo_root_execution_allowed": status.repo_root_execution_allowed,
                    "recovery_snapshot_status": status_value
                        .get("recovery_snapshot_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "production_audit_ledger_status": status_value
                        .get("production_audit_ledger_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "patch_application_status": status_value
                        .get("patch_application_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "proof_health_status": status.proof_health_status,
                    "proof_health_write_tools_enabled": status.proof_health_write_tools_enabled,
                    "proof_health_mcp_executable_write_tools": status.proof_health_mcp_executable_write_tools,
                    "remaining_blockers": status_value
                        .get("remaining_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "next_required_human_decision": status_value
                        .get("next_required_human_decision")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_readiness_decision_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_write_readiness_freeze_status_with_proof_health(
            &self,
            request: &McpRequest,
            proof_health: &Value,
        ) -> McpResponse {
            let status = build_write_readiness_freeze(proof_health);
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_readiness_freeze_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "write_readiness_status": status_value
                        .get("write_readiness_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "enablement_allowed": status.enablement_allowed,
                    "execute_real_disabled": status.execute_real_disabled,
                    "repo_root_execution_disabled": status.repo_root_execution_disabled,
                    "approval_issuer_draft_only": status.approval_issuer_draft_only,
                    "signing_policy_not_configured": status.signing_policy_not_configured,
                    "validation_chain_blocked_by_design": status.validation_chain_blocked_by_design,
                    "recovery_snapshot_not_enabled": status.recovery_snapshot_not_enabled,
                    "production_audit_ledger_not_enabled": status.production_audit_ledger_not_enabled,
                    "patch_application_design_only": status.patch_application_design_only,
                    "explicit_enablement_missing": status.explicit_enablement_missing,
                    "final_write_decision_required": status.final_write_decision_required,
                    "future_enablement_requires_new_approval": status.future_enablement_requires_new_approval,
                    "proof_health_status": status.proof_health_status,
                    "proof_health_write_tools_enabled": status.proof_health_write_tools_enabled,
                    "proof_health_mcp_executable_write_tools": status.proof_health_mcp_executable_write_tools,
                    "blockers": status_value
                        .get("blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "recommended_next_decision": status_value
                        .get("recommended_next_decision")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "human_decision_options": status_value
                        .get("human_decision_options")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_readiness_freeze_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_architecture_next_status_with_proof_health(
            &self,
            request: &McpRequest,
            proof_health: &Value,
        ) -> McpResponse {
            let status = build_architecture_next_plan(proof_health);
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.architecture_next_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "architecture_next_status": status_value
                        .get("architecture_next_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "continuous_architecture_work_allowed": status.continuous_architecture_work_allowed,
                    "irreversible_actions_blocked": status.irreversible_actions_blocked,
                    "release_actions_blocked": status.release_actions_blocked,
                    "live_provider_actions_blocked": status.live_provider_actions_blocked,
                    "production_write_actions_blocked": status.production_write_actions_blocked,
                    "proof_health_status": status.proof_health_status,
                    "write_readiness_status": status.write_readiness_status,
                    "write_readiness_freeze_status": status.write_readiness_freeze_status,
                    "remaining_blockers": status_value
                        .get("remaining_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "next_safe_work_items": status_value
                        .get("next_safe_work_items")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "blocked_irreversible_work_items": status_value
                        .get("blocked_irreversible_work_items")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "docs_references": status_value
                        .get("docs_references")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::architecture_next_summary_text(&status),
                    }],
                }),
            )
        }

        fn load_write_readiness_proof_health() -> Value {
            match Self::try_load_write_readiness_proof_health() {
                Ok(payload) => payload,
                Err(message) => serde_json::json!({
                    "status": "missing",
                    "write_tools_enabled": false,
                    "mcp_executable_write_tools": false,
                    "approval_validation_status": "blocked_by_design",
                    "error": message,
                }),
            }
        }

        fn try_load_write_readiness_proof_health() -> Result<Value, String> {
            let script_path = Self::resolve_proof_health_script()
                .ok_or_else(|| "unable to locate scripts/proof-health-summary.sh".to_string())?;
            let output = Command::new(&script_path)
                .arg("--json")
                .output()
                .map_err(|error| format!("failed to run {}: {error}", script_path.display()))?;

            let stdout = String::from_utf8(output.stdout)
                .map_err(|_| "proof health summary emitted non-utf8 output".to_string())?;
            match serde_json::from_str(&stdout) {
                Ok(payload) => Ok(payload),
                Err(error) => {
                    if !output.status.success() {
                        return Err(format!(
                            "{} exited with status {}: {}",
                            script_path.display(),
                            output.status,
                            String::from_utf8_lossy(&output.stderr).trim(),
                        ));
                    }

                    Err(format!(
                        "proof health summary did not emit valid JSON: {error}"
                    ))
                }
            }
        }

        fn resolve_proof_health_script() -> Option<PathBuf> {
            let mut candidates = Vec::new();
            if let Ok(current_dir) = std::env::current_dir() {
                candidates.push(current_dir.join("scripts/proof-health-summary.sh"));
            }
            if let Some(repo_root) = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent() {
                candidates.push(repo_root.join("scripts/proof-health-summary.sh"));
            }

            candidates.into_iter().find(|path| path.is_file())
        }

        fn handle_cortex_approval_validation_chain(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight_json = match args.get("preflight_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "preflight_json is required",
                    );
                }
            };
            let ceremony_json = match args.get("ceremony_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "ceremony_json is required",
                    );
                }
            };
            let issuer_json = match args.get("issuer_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "issuer_json is required",
                    );
                }
            };
            let signing_json = match args.get("signing_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "signing_json is required",
                    );
                }
            };
            let recovery_json = match args.get("recovery_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "recovery_json is required",
                    );
                }
            };
            let proof_health_json = match args
                .get("proof_health_json")
                .and_then(|value| value.as_str())
            {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "proof_health_json is required",
                    );
                }
            };

            let preflight: RepoExecutorPreflightDecision =
                match serde_json::from_str(preflight_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "preflight_json must be valid repo executor preflight JSON",
                        );
                    }
                };
            let ceremony: cortex_core::write_operator_approval::OperatorApprovalCeremony =
                match serde_json::from_str(ceremony_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "ceremony_json must be valid operator approval ceremony JSON",
                        );
                    }
                };
            let issuer: cortex_core::write_approval_issuer::ApprovalIssuerState =
                match serde_json::from_str(issuer_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "issuer_json must be valid approval issuer status JSON",
                        );
                    }
                };
            let signing: cortex_core::write_signing_policy::SigningPolicyState =
                match serde_json::from_str(signing_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "signing_json must be valid signing policy status JSON",
                        );
                    }
                };
            let recovery: cortex_core::write_repo_executor::RepoExecutorRecoveryPlan =
                match serde_json::from_str(recovery_json) {
                    Ok(value) => value,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "recovery_json must be valid repo executor recovery plan JSON",
                        );
                    }
                };
            let proof_health: Value = match serde_json::from_str(proof_health_json) {
                Ok(value) => value,
                Err(_) => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "proof_health_json must be valid proof health JSON",
                    );
                }
            };

            let status = build_approval_validation_chain(
                &preflight,
                &ceremony,
                &issuer,
                &signing,
                &recovery,
                &proof_health,
            );
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.approval_validation_chain",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "validation_status": status_value
                        .get("validation_status")
                        .cloned()
                        .unwrap_or(Value::Null),
                    "token_valid": status.token_valid,
                    "signature_valid": status.signature_valid,
                    "production_execution_allowed": status.production_execution_allowed,
                    "no_token_issued": status.no_token_issued,
                    "no_signature_created": status.no_signature_created,
                    "no_write_performed": status.no_write_performed,
                    "required_blockers": status_value
                        .get("required_blockers")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::approval_validation_chain_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_write_approval_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let decision_json = match args.get("decision_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "decision_json is required",
                    );
                }
            };
            let decision: WriteExecutionDecision = match serde_json::from_str(decision_json) {
                Ok(decision) => decision,
                Err(_) => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "decision_json must be valid write executor decision JSON",
                    );
                }
            };
            let scope = match args
                .get("scope")
                .and_then(|value| value.as_str())
                .unwrap_or("fixture_only")
            {
                "fixture_only" => WriteApprovalScope::FixtureOnly,
                "production" => WriteApprovalScope::Production,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "scope must be one of fixture_only or production",
                    );
                }
            };
            let ttl_seconds = args
                .get("ttl_seconds")
                .and_then(|value| value.as_i64())
                .unwrap_or(300);
            let issuer_mode = match scope {
                WriteApprovalScope::FixtureOnly => WriteApprovalIssuerMode::FixtureOnly,
                WriteApprovalScope::Production => WriteApprovalIssuerMode::ProductionBlocked,
            };
            let issue_decision = issue_write_approval_token(
                &decision,
                WriteApprovalIssueRequest::from_decision(
                    &decision,
                    scope,
                    ttl_seconds,
                    issuer_mode,
                    "mcp.cortex.write_approval_preview",
                ),
            );
            let issue_value =
                serde_json::to_value(&issue_decision).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_approval_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_allowed": false,
                    "production_approval_available": false,
                    "fixture_only": true,
                    "decision": issue_value.clone(),
                    "structuredContent": issue_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_approval_preview_summary_text(&issue_decision),
                    }],
                }),
            )
        }

        fn handle_cortex_write_audit_status(&self, request: &McpRequest) -> McpResponse {
            if let Err(error) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &error);
            }
            let summary =
                match self.with_db(|db| db.write_audit_summary().map_err(|e| e.to_string())) {
                    Ok(summary) => summary,
                    Err(mut response) => {
                        response.id = request.id.clone();
                        return response;
                    }
                };
            let summary_value =
                serde_json::to_value(&summary).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_audit_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_event_insert_available": false,
                    "summary": summary_value.clone(),
                    "structuredContent": summary_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_audit_status_summary_text(&summary),
                    }],
                }),
            )
        }

        fn handle_cortex_write_recovery_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let execution_json = match args.get("execution_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "execution_json is required",
                    );
                }
            };
            let execution: WriteExecutionResult = match serde_json::from_str(execution_json) {
                Ok(execution) => execution,
                Err(_) => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "execution_json must be valid write execution JSON",
                    );
                }
            };
            let packet = match build_write_recovery_packet(&execution) {
                Ok(packet) => packet,
                Err(error) => return McpResponse::error(request.id.clone(), -32602, &error),
            };
            let packet_value =
                serde_json::to_value(&packet).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_recovery_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_recovery_supported": false,
                    "packet": packet_value.clone(),
                    "structuredContent": packet_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_recovery_preview_summary_text(&packet),
                    }],
                }),
            )
        }

        fn handle_cortex_write_preflight_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let plan_json = args.get("plan_json").and_then(|value| value.as_str());
            let decision_json = args.get("decision_json").and_then(|value| value.as_str());

            if plan_json.is_some() == decision_json.is_some() {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "exactly one of plan_json or decision_json is required",
                );
            }

            if let Err(error) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &error);
            }

            let fixture_root = args
                .get("fixture_root")
                .and_then(|value| value.as_str())
                .filter(|value| !value.trim().is_empty());
            let repo_root = args
                .get("repo_root")
                .and_then(|value| value.as_str())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(".");

            let mut preflight_request = if let Some(plan_json) = plan_json {
                let plan: WritePlan = match serde_json::from_str(plan_json) {
                    Ok(plan) => plan,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "plan_json must be valid write plan JSON",
                        );
                    }
                };
                WritePreflightRequest::from_plan(&plan, fixture_root.map(Path::new))
            } else {
                let decision: WriteExecutionDecision =
                    match serde_json::from_str(decision_json.expect("decision_json checked above"))
                    {
                        Ok(decision) => decision,
                        Err(_) => {
                            return McpResponse::error(
                                request.id.clone(),
                                -32602,
                                "decision_json must be valid write executor decision JSON",
                            );
                        }
                    };
                WritePreflightRequest::from_decision(
                    &decision,
                    repo_root,
                    Self::dirty_tree_status_from_decision(&decision),
                    Self::path_policy_status_from_decision(&decision),
                    Self::sandbox_eligible_from_decision(&decision),
                    fixture_root.map(Path::new),
                )
            };

            if let Some(approval_json) = args.get("approval_json").and_then(|value| value.as_str())
                && !approval_json.trim().is_empty()
            {
                let approval: cortex_core::write_approval::WriteApprovalIssueDecision =
                    match serde_json::from_str(approval_json) {
                        Ok(approval) => approval,
                        Err(_) => {
                            return McpResponse::error(
                                request.id.clone(),
                                -32602,
                                "approval_json must be valid write approval JSON",
                            );
                        }
                    };
                preflight_request.decision_id = preflight_request
                    .decision_id
                    .or(approval.decision_id.clone())
                    .or(approval.execution_id.clone());
                preflight_request.approval_token_id =
                    approval.token.as_ref().map(|token| token.token_id.clone());
                preflight_request.approval_fixture_only =
                    approval.issued && approval.fixture_only && !approval.production_allowed;
            }

            if let Some(recovery_json) = args.get("recovery_json").and_then(|value| value.as_str())
                && !recovery_json.trim().is_empty()
            {
                let recovery: cortex_core::write_recovery::WriteRecoveryPacket =
                    match serde_json::from_str(recovery_json) {
                        Ok(recovery) => recovery,
                        Err(_) => {
                            return McpResponse::error(
                                request.id.clone(),
                                -32602,
                                "recovery_json must be valid write recovery packet JSON",
                            );
                        }
                    };
                preflight_request.decision_id = preflight_request
                    .decision_id
                    .or(Some(recovery.execution_id.clone()));
                preflight_request.recovery_packet_id =
                    Some(Self::write_recovery_packet_id(&recovery));
                preflight_request.recovery_fixture_only =
                    !recovery.production_recovery_supported && !recovery.repo_mutation_detected;
            }

            let audit_summary =
                match self.with_db(|db| db.write_audit_summary().map_err(|e| e.to_string())) {
                    Ok(summary) => summary,
                    Err(mut response) => {
                        response.id = request.id.clone();
                        return response;
                    }
                };
            preflight_request.audit_summary_id = Some(Self::write_audit_summary_id(&audit_summary));
            preflight_request.audit_fixture_only = !audit_summary.production_event_insert_available;

            let preflight = build_write_preflight_decision(&preflight_request);
            let preflight_value =
                serde_json::to_value(&preflight).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_preflight_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_execution_allowed": false,
                    "repo_mutation_allowed": false,
                    "preflight": preflight_value.clone(),
                    "structuredContent": preflight_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_preflight_preview_summary_text(&preflight),
                    }],
                }),
            )
        }

        fn handle_cortex_write_confirmation_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight_json = match args.get("preflight_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "preflight_json is required",
                    );
                }
            };
            let preflight: cortex_core::write_preflight::WritePreflightDecision =
                match serde_json::from_str(preflight_json) {
                    Ok(preflight) => preflight,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "preflight_json must be valid write preflight JSON",
                        );
                    }
                };

            let phrase = args
                .get("phrase")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string());
            let confirmation = build_write_confirmation_preview(
                &preflight,
                WriteConfirmationRequest::from_preflight(
                    &preflight,
                    phrase,
                    "mcp.cortex.write_confirmation_preview",
                ),
            );
            let confirmation_value =
                serde_json::to_value(&confirmation).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_confirmation_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "fixture_drill_allowed": confirmation.fixture_drill_allowed,
                    "production_execution_allowed": false,
                    "repo_mutation_allowed": false,
                    "confirmation": confirmation_value.clone(),
                    "structuredContent": confirmation_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_confirmation_preview_summary_text(&confirmation),
                    }],
                }),
            )
        }

        fn handle_cortex_write_recovery_drill_status(&self, request: &McpRequest) -> McpResponse {
            if let Err(error) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &error);
            }
            let summary =
                match self.with_db(|db| db.write_audit_summary().map_err(|e| e.to_string())) {
                    Ok(summary) => summary,
                    Err(mut response) => {
                        response.id = request.id.clone();
                        return response;
                    }
                };
            let summary_value =
                serde_json::to_value(&summary).unwrap_or_else(|_| serde_json::json!({}));
            let status_value = serde_json::json!({
                "recovery_drill_status": "fixture_only_proof_available",
                "fixture_only": true,
                "production_execution_allowed": false,
                "repo_mutation_allowed": false,
                "production_recovery_supported": false,
                "confirmation_scope": "fixture_drill_only",
                "next_blocker": "explicit user-approved limited executor enablement",
                "audit_summary": summary_value.clone(),
            });

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.write_recovery_drill_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "production_execution_allowed": false,
                    "repo_mutation_allowed": false,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::write_recovery_drill_status_summary_text(&summary),
                    }],
                }),
            )
        }

        fn handle_cortex_repo_executor_status(&self, request: &McpRequest) -> McpResponse {
            let status = build_repo_executor_status();
            let status_value =
                serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.repo_executor_status",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "repo_root_execution_enabled": status.policy.execution_enabled,
                    "repo_root_mutation_allowed": status.policy.repo_root_mutation_allowed,
                    "status": status_value.clone(),
                    "structuredContent": status_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::repo_executor_status_summary_text(&status),
                    }],
                }),
            )
        }

        fn handle_cortex_repo_executor_preflight_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight = match Self::build_mcp_repo_executor_preflight(request, args) {
                Ok(preflight) => preflight,
                Err(response) => return *response,
            };
            let preflight_value =
                serde_json::to_value(&preflight).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.repo_executor_preflight_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "repo_root_execution_enabled": false,
                    "repo_root_mutation_allowed": false,
                    "production_execution_enabled": false,
                    "preflight": preflight_value.clone(),
                    "structuredContent": preflight_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::repo_executor_preflight_summary_text(&preflight),
                    }],
                }),
            )
        }

        fn handle_cortex_repo_executor_approval_preview(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight_json = match args.get("preflight_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "preflight_json is required",
                    );
                }
            };
            let preflight: RepoExecutorPreflightDecision =
                match serde_json::from_str(preflight_json) {
                    Ok(preflight) => preflight,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "preflight_json must be valid repo executor preflight JSON",
                        );
                    }
                };
            let approval = match args.get("approval_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => {
                    match Self::parse_repo_executor_approval_artifact_json(value) {
                        Ok(approval) => Some(approval),
                        Err(error) => {
                            return McpResponse::error(request.id.clone(), -32602, &error);
                        }
                    }
                }
                _ => None,
            };
            let decision = build_repo_executor_approval_decision(&preflight, approval.as_ref());
            let decision_value =
                serde_json::to_value(&decision).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.repo_executor_approval_preview",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "repo_root_execution_enabled": false,
                    "repo_execution_allowed": false,
                    "approval": decision_value.clone(),
                    "structuredContent": decision_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::repo_executor_approval_summary_text(&decision),
                    }],
                }),
            )
        }

        fn handle_cortex_repo_executor_recovery_requirements(
            &self,
            request: &McpRequest,
            args: &Value,
        ) -> McpResponse {
            let preflight_json = match args.get("preflight_json").and_then(|value| value.as_str()) {
                Some(value) if !value.trim().is_empty() => value,
                _ => {
                    return McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "preflight_json is required",
                    );
                }
            };
            let preflight: RepoExecutorPreflightDecision =
                match serde_json::from_str(preflight_json) {
                    Ok(preflight) => preflight,
                    Err(_) => {
                        return McpResponse::error(
                            request.id.clone(),
                            -32602,
                            "preflight_json must be valid repo executor preflight JSON",
                        );
                    }
                };
            let recovery = build_repo_executor_recovery_plan(&preflight);
            let recovery_value =
                serde_json::to_value(&recovery).unwrap_or_else(|_| serde_json::json!({}));

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "tool_name": "cortex.repo_executor_recovery_requirements",
                    "dry_run_only": true,
                    "mcp_executable_write_tools": false,
                    "repo_root_execution_enabled": false,
                    "repo_root_mutation_allowed": false,
                    "recovery": recovery_value.clone(),
                    "structuredContent": recovery_value.clone(),
                    "content": [{
                        "type": "text",
                        "text": Self::repo_executor_recovery_summary_text(&recovery),
                    }],
                }),
            )
        }

        fn build_mcp_write_plan(
            request: &McpRequest,
            args: &Value,
            requested_by: &str,
        ) -> Result<WritePlan, Box<McpResponse>> {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "path is required",
                )));
            }

            let summary = args.get("summary").and_then(|v| v.as_str()).unwrap_or("");
            if summary.is_empty() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "summary is required",
                )));
            }

            let operation_kind = match args
                .get("kind")
                .and_then(|v| v.as_str())
                .unwrap_or("replace")
            {
                "replace" => WritePlanOperationKind::Replace,
                "patch" => WritePlanOperationKind::Patch,
                "create" => WritePlanOperationKind::Create,
                "delete" => WritePlanOperationKind::Delete,
                _ => {
                    return Err(Box::new(McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "kind must be one of replace, patch, create, delete",
                    )));
                }
            };

            let project_root = args
                .get("project_root")
                .and_then(|v| v.as_str())
                .unwrap_or(".");
            let project_root = PathBuf::from(project_root);
            let proposed_text = args
                .get("proposed_text")
                .and_then(|value| value.as_str())
                .map(ToString::to_string);
            if proposed_text
                .as_deref()
                .is_some_and(|content| scan_text(content, SecretScanMode::Block).raw_secret_present)
            {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "proposed_text looks like a secret and cannot be previewed",
                )));
            }
            let max_preview_lines = match args
                .get("max_preview_lines")
                .and_then(|value| value.as_u64())
            {
                Some(0) => {
                    return Err(Box::new(McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "max_preview_lines must be greater than zero",
                    )));
                }
                Some(value) => value as usize,
                None => DEFAULT_DIFF_PREVIEW_MAX_LINES,
            };
            if !project_root.exists() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!("project_root does not exist: {}", project_root.display()),
                )));
            }
            if !project_root.is_dir() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!(
                        "project_root is not a directory: {}",
                        project_root.display()
                    ),
                )));
            }

            Ok(build_dry_run_write_plan(
                &project_root,
                WritePlanRequest {
                    requested_by: requested_by.to_string(),
                    operation_kind,
                    target_path_display: path.to_string(),
                    summary: summary.to_string(),
                    proposed_text,
                    max_preview_lines,
                    dirty_tree_policy_status: Self::write_plan_dirty_tree_status(&project_root),
                },
            ))
        }

        fn build_mcp_repo_executor_preflight(
            request: &McpRequest,
            args: &Value,
        ) -> Result<RepoExecutorPreflightDecision, Box<McpResponse>> {
            let target = args
                .get("target")
                .and_then(|value| value.as_str())
                .unwrap_or("");
            if target.is_empty() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "target is required",
                )));
            }

            let (operation, operation_kind, summary) = match args
                .get("operation")
                .and_then(|value| value.as_str())
                .unwrap_or("")
            {
                "replace_file" => (
                    RepoExecutorOperation::ReplaceFile,
                    WritePlanOperationKind::Replace,
                    "repo executor preflight preview",
                ),
                "create_file" => (
                    RepoExecutorOperation::CreateFile,
                    WritePlanOperationKind::Create,
                    "repo executor create preflight preview",
                ),
                _ => {
                    return Err(Box::new(McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "operation must be one of replace_file or create_file",
                    )));
                }
            };

            let project_root = args
                .get("project_root")
                .and_then(|value| value.as_str())
                .unwrap_or(".");
            let project_root = PathBuf::from(project_root);
            if !project_root.exists() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!("project_root does not exist: {}", project_root.display()),
                )));
            }
            if !project_root.is_dir() {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!(
                        "project_root is not a directory: {}",
                        project_root.display()
                    ),
                )));
            }

            let proposed_text = args
                .get("proposed_text")
                .and_then(|value| value.as_str())
                .map(ToString::to_string);
            if proposed_text
                .as_deref()
                .is_some_and(|content| scan_text(content, SecretScanMode::Block).raw_secret_present)
            {
                return Err(Box::new(McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "proposed_text looks like a secret and cannot be previewed",
                )));
            }
            let max_preview_lines = match args
                .get("max_preview_lines")
                .and_then(|value| value.as_u64())
            {
                Some(0) => {
                    return Err(Box::new(McpResponse::error(
                        request.id.clone(),
                        -32602,
                        "max_preview_lines must be greater than zero",
                    )));
                }
                Some(value) => value as usize,
                None => DEFAULT_DIFF_PREVIEW_MAX_LINES,
            };

            let plan = build_dry_run_write_plan(
                &project_root,
                WritePlanRequest {
                    requested_by: "mcp.cortex.repo_executor_preflight_preview".to_string(),
                    operation_kind,
                    target_path_display: target.to_string(),
                    summary: summary.to_string(),
                    proposed_text,
                    max_preview_lines,
                    dirty_tree_policy_status: detect_repo_executor_dirty_tree_status(&project_root),
                },
            );

            Ok(build_repo_executor_preflight(
                &project_root,
                &plan,
                operation,
            ))
        }

        fn parse_repo_executor_approval_artifact_json(
            approval_json: &str,
        ) -> Result<RepoExecutorApprovalArtifact, String> {
            if let Ok(artifact) =
                serde_json::from_str::<RepoExecutorApprovalArtifact>(approval_json)
            {
                return Ok(artifact);
            }

            let approval: cortex_core::write_approval::WriteApprovalIssueDecision =
                serde_json::from_str(approval_json).map_err(|_| {
                    "approval_json must be valid repo executor approval JSON or write approval JSON"
                        .to_string()
                })?;

            Ok(RepoExecutorApprovalArtifact {
                approval_id: approval.token.as_ref().map(|token| token.token_id.clone()),
                scope: match approval.scope {
                    WriteApprovalScope::FixtureOnly => RepoExecutorApprovalScope::FixtureOnly,
                    WriteApprovalScope::Production => RepoExecutorApprovalScope::RepoRoot,
                },
                approved: approval.issued,
                product_gate_present: false,
                note: approval.denial_reason.map(|reason| format!("{reason:?}")),
            })
        }

        fn write_plan_dirty_tree_status(project_root: &Path) -> WritePlanDirtyTreePolicyStatus {
            let output = Command::new("git")
                .arg("status")
                .arg("--short")
                .current_dir(project_root)
                .output();

            match output {
                Ok(output) if output.status.success() => {
                    if output.stdout.is_empty() {
                        WritePlanDirtyTreePolicyStatus::Clean
                    } else {
                        WritePlanDirtyTreePolicyStatus::Dirty
                    }
                }
                _ => WritePlanDirtyTreePolicyStatus::Unknown,
            }
        }

        fn write_plan_summary_text(plan: &WritePlan) -> String {
            let operation = plan.operations.first();
            let target_path = operation
                .map(|item| item.target_path_display.as_str())
                .unwrap_or("unknown");
            let blocked_reason = plan.blocked_reason.as_deref().unwrap_or("none");
            let preview_mode = operation
                .map(|item| format!("{:?}", item.preview_mode))
                .unwrap_or_else(|| "Unavailable".to_string());
            format!(
                "Dry-run write plan only. execution_enabled=false. write_tools_enabled=false. sandbox_eligible={sandbox_eligible}. sandbox_execution_enabled={sandbox_execution_enabled}. production_execution_enabled={production_execution_enabled}. approval_issue_preview_available=true. audit_ledger_preview_available=true. rollback_preview_available=true. target={target_path}. approval_required={approval_required:?}. path_policy_status={path_policy_status:?}. preview_mode={preview_mode}. rollback_strategy={rollback_strategy:?}. approval_scope={approval_scope:?}. audit_events={audit_events}. blocked_reason={blocked_reason}",
                sandbox_eligible = plan.sandbox_eligible,
                sandbox_execution_enabled = plan.sandbox_execution_enabled,
                production_execution_enabled = plan.production_execution_enabled,
                approval_required = plan.approval_required,
                path_policy_status = plan.path_policy.status,
                rollback_strategy = plan.rollback_manifest.strategy,
                approval_scope = plan.approval_request.approval_scope,
                audit_events = plan.audit_summary.event_count,
            )
        }

        fn write_executor_decision_summary_text(
            decision: &WriteExecutionDecision,
            requested_mode: &str,
        ) -> String {
            let blocker_codes = decision
                .blockers
                .iter()
                .map(|blocker: &WriteExecutionBlocker| format!("{:?}", blocker.code))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "Dry-run executor boundary only. mcp_executable_write_tools=false. requested_mode={requested_mode}. state={state:?}. execution_enabled=false. fixture_execution_enabled={fixture_execution_enabled}. production_execution_enabled={production_execution_enabled}. repo_mutation_allowed={repo_mutation_allowed}. blockers={blockers}",
                state = decision.state,
                fixture_execution_enabled = decision.fixture_execution_enabled,
                production_execution_enabled = decision.production_execution_enabled,
                repo_mutation_allowed = decision.repo_mutation_allowed,
                blockers = blocker_codes,
            )
        }

        fn write_fixture_executor_status_summary_text(
            status: &cortex_core::write_fixture_executor::FixtureExecutorStatus,
        ) -> String {
            format!(
                "Read-only fixture executor status. mcp_executable_write_tools=false. cli_apply_available={cli_apply_available}. cli_rollback_available={cli_rollback_available}. temp_fixture_root_only={temp_fixture_root_only}. repo_root_write_allowed={repo_root_write_allowed}. production_execution_allowed={production_execution_allowed}",
                cli_apply_available = status.cli_apply_available,
                cli_rollback_available = status.cli_rollback_available,
                temp_fixture_root_only = status.temp_fixture_root_only,
                repo_root_write_allowed = status.repo_root_write_allowed,
                production_execution_allowed = status.production_execution_allowed,
            )
        }

        fn write_production_guard_status_summary_text(
            status: &cortex_core::write_executor::WriteProductionGuardStatus,
        ) -> String {
            let blocker_codes = status
                .blockers
                .iter()
                .map(|blocker: &WriteExecutionBlocker| format!("{:?}", blocker.code))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "Read-only production guard status. mcp_executable_write_tools=false. production_execute_real_available={production_execute_real_available}. repo_root_write_allowed={repo_root_write_allowed}. production_executor_status={production_executor_status:?}. production_attempt_result={production_attempt_result:?}. blockers={blockers}",
                production_execute_real_available = status.production_execute_real_available,
                repo_root_write_allowed = status.repo_root_write_allowed,
                production_executor_status = status.production_executor_status,
                production_attempt_result = status.production_attempt_result,
                blockers = blocker_codes,
            )
        }

        fn execute_real_status_summary_text(
            status: &cortex_core::write_execute_real::WriteExecuteRealState,
        ) -> String {
            format!(
                "Read-only Execute Real status. mcp_executable_write_tools=false. execute_real_status={execute_real_status:?}. execute_real_available={execute_real_available}. repo_root_execution_enabled={repo_root_execution_enabled}. repo_root_mutation_allowed={repo_root_mutation_allowed}. write_tools_enabled={write_tools_enabled}. primary_reason={primary_reason:?}",
                execute_real_status = status.execute_real_status,
                execute_real_available = status.execute_real_available,
                repo_root_execution_enabled = status.repo_root_execution_enabled,
                repo_root_mutation_allowed = status.repo_root_mutation_allowed,
                write_tools_enabled = status.write_tools_enabled,
                primary_reason = status.primary_reason,
            )
        }

        fn approval_issuer_status_summary_text(
            status: &cortex_core::write_approval_issuer::ApprovalIssuerState,
        ) -> String {
            format!(
                "Read-only approval issuer status. mcp_executable_write_tools=false. approval_issuer_status={approval_issuer_status:?}. approval_issuer_available={approval_issuer_available}. production_token_issuance_available={production_token_issuance_available}. primary_blocker={primary_blocker:?}",
                approval_issuer_status = status.approval_issuer_status,
                approval_issuer_available = status.approval_issuer_available,
                production_token_issuance_available = status.production_token_issuance_available,
                primary_blocker = status.primary_blocker,
            )
        }

        fn signing_policy_status_summary_text(
            status: &cortex_core::write_signing_policy::SigningPolicyState,
        ) -> String {
            format!(
                "Read-only signing policy status. mcp_executable_write_tools=false. signing_policy_status={signing_policy_status:?}. signing_available={signing_available}. signature_required={signature_required}. key_source_required={key_source_required}. operator_identity_required={operator_identity_required}. timestamp_required={timestamp_required}. proof_binding_required={proof_binding_required}. production_signature_available={production_signature_available}. private_key_material_configured={private_key_material_configured}. key_files_read={key_files_read}. primary_blocker={primary_blocker:?}",
                signing_policy_status = status.signing_policy_status,
                signing_available = status.signing_available,
                signature_required = status.signature_required,
                key_source_required = status.key_source_required,
                operator_identity_required = status.operator_identity_required,
                timestamp_required = status.timestamp_required,
                proof_binding_required = status.proof_binding_required,
                production_signature_available = status.production_signature_available,
                private_key_material_configured = status.private_key_material_configured,
                key_files_read = status.key_files_read,
                primary_blocker = status.primary_blocker,
            )
        }

        fn recovery_snapshot_status_summary_text(
            status: &cortex_core::write_recovery_snapshot::RecoverySnapshotState,
        ) -> String {
            format!(
                "Read-only recovery snapshot status. mcp_executable_write_tools=false. recovery_snapshot_status={recovery_snapshot_status:?}. snapshot_capture_available={snapshot_capture_available}. restore_available={restore_available}. repo_root_snapshot_allowed={repo_root_snapshot_allowed}. primary_blocker={primary_blocker:?}",
                recovery_snapshot_status = status.recovery_snapshot_status,
                snapshot_capture_available = status.snapshot_capture_available,
                restore_available = status.restore_available,
                repo_root_snapshot_allowed = status.repo_root_snapshot_allowed,
                primary_blocker = status.primary_blocker,
            )
        }

        fn recovery_restore_validation_summary_text(
            status: &cortex_core::write_recovery_restore_validation::RecoveryRestoreValidation,
        ) -> String {
            format!(
                "Read-only recovery restore validation. mcp_executable_write_tools=false. recovery_restore_validation_status={recovery_restore_validation_status:?}. recovery_status={recovery_status:?}. recovery_snapshot_status={recovery_snapshot_status:?}. recovery_plan_ready={recovery_plan_ready}. restore_allowed={restore_allowed}. no_restore_performed={no_restore_performed}",
                recovery_restore_validation_status = status.recovery_restore_validation_status,
                recovery_status = status.recovery_status,
                recovery_snapshot_status = status.recovery_snapshot_status,
                recovery_plan_ready = status.recovery_plan_ready,
                restore_allowed = status.restore_allowed,
                no_restore_performed = status.no_restore_performed,
            )
        }

        fn production_audit_ledger_status_summary_text(
            status: &cortex_core::write_production_audit_ledger::ProductionAuditLedgerState,
        ) -> String {
            format!(
                "Read-only production audit ledger status. mcp_executable_write_tools=false. production_audit_ledger_status={production_audit_ledger_status:?}. production_audit_write_available={production_audit_write_available}. tamper_evidence_required={tamper_evidence_required}. append_only_required={append_only_required}. external_export_required={external_export_required}. primary_blocker={primary_blocker:?}",
                production_audit_ledger_status = status.production_audit_ledger_status,
                production_audit_write_available = status.production_audit_write_available,
                tamper_evidence_required = status.tamper_evidence_required,
                append_only_required = status.append_only_required,
                external_export_required = status.external_export_required,
                primary_blocker = status.primary_blocker,
            )
        }

        fn patch_application_status_summary_text(
            status: &cortex_core::write_patch_application::PatchApplicationState,
        ) -> String {
            format!(
                "Read-only patch application status. mcp_executable_write_tools=false. patch_application_status={patch_application_status:?}. apply_available={apply_available}. no_patch_applied={no_patch_applied}. primary_blocker={primary_blocker:?}",
                patch_application_status = status.patch_application_status,
                apply_available = status.apply_available,
                no_patch_applied = status.no_patch_applied,
                primary_blocker = status.primary_blocker,
            )
        }

        fn write_readiness_decision_summary_text(
            status: &cortex_core::write_readiness_decision::WriteReadinessDecision,
        ) -> String {
            format!(
                "Read-only write readiness decision. mcp_executable_write_tools=false. write_readiness_status={write_readiness_status:?}. enablement_allowed={enablement_allowed}. validation_chain_status={validation_chain_status:?}. explicit_enablement_status={explicit_enablement_status:?}. execute_real_allowed={execute_real_allowed}. repo_root_execution_allowed={repo_root_execution_allowed}. proof_health_status={proof_health_status}. next_required_human_decision={next_required_human_decision:?}",
                write_readiness_status = status.write_readiness_status,
                enablement_allowed = status.enablement_allowed,
                validation_chain_status = status.validation_chain_status,
                explicit_enablement_status = status.explicit_enablement_status,
                execute_real_allowed = status.execute_real_allowed,
                repo_root_execution_allowed = status.repo_root_execution_allowed,
                proof_health_status = status.proof_health_status,
                next_required_human_decision = status.next_required_human_decision,
            )
        }

        fn write_readiness_freeze_summary_text(
            status: &cortex_core::write_readiness_freeze::WriteReadinessFreeze,
        ) -> String {
            format!(
                "Read-only write readiness freeze status. mcp_executable_write_tools=false. write_readiness_status={write_readiness_status:?}. enablement_allowed={enablement_allowed}. execute_real_disabled={execute_real_disabled}. repo_root_execution_disabled={repo_root_execution_disabled}. final_write_decision_required={final_write_decision_required}. future_enablement_requires_new_approval={future_enablement_requires_new_approval}. proof_health_status={proof_health_status}. recommended_next_decision={recommended_next_decision:?}",
                write_readiness_status = status.write_readiness_status,
                enablement_allowed = status.enablement_allowed,
                execute_real_disabled = status.execute_real_disabled,
                repo_root_execution_disabled = status.repo_root_execution_disabled,
                final_write_decision_required = status.final_write_decision_required,
                future_enablement_requires_new_approval =
                    status.future_enablement_requires_new_approval,
                proof_health_status = status.proof_health_status,
                recommended_next_decision = status.recommended_next_decision,
            )
        }

        fn architecture_next_summary_text(
            status: &cortex_core::architecture_next::ArchitectureNextPlan,
        ) -> String {
            format!(
                "Read-only architecture-next status. mcp_executable_write_tools=false. architecture_next_status={architecture_next_status:?}. continuous_architecture_work_allowed={continuous_architecture_work_allowed}. irreversible_actions_blocked={irreversible_actions_blocked}. release_actions_blocked={release_actions_blocked}. live_provider_actions_blocked={live_provider_actions_blocked}. production_write_actions_blocked={production_write_actions_blocked}. proof_health_status={proof_health_status}. next_safe_work_count={next_safe_work_count}. blocked_irreversible_work_count={blocked_irreversible_work_count}",
                architecture_next_status = status.architecture_next_status,
                continuous_architecture_work_allowed = status.continuous_architecture_work_allowed,
                irreversible_actions_blocked = status.irreversible_actions_blocked,
                release_actions_blocked = status.release_actions_blocked,
                live_provider_actions_blocked = status.live_provider_actions_blocked,
                production_write_actions_blocked = status.production_write_actions_blocked,
                proof_health_status = status.proof_health_status,
                next_safe_work_count = status.next_safe_work_items.len(),
                blocked_irreversible_work_count = status.blocked_irreversible_work_items.len(),
            )
        }

        fn approval_validation_chain_summary_text(
            status: &cortex_core::write_approval_validation::ApprovalValidationChain,
        ) -> String {
            format!(
                "Read-only approval validation chain. mcp_executable_write_tools=false. validation_status={validation_status:?}. token_valid={token_valid}. signature_valid={signature_valid}. production_execution_allowed={production_execution_allowed}. no_token_issued={no_token_issued}. no_signature_created={no_signature_created}",
                validation_status = status.validation_status,
                token_valid = status.token_valid,
                signature_valid = status.signature_valid,
                production_execution_allowed = status.production_execution_allowed,
                no_token_issued = status.no_token_issued,
                no_signature_created = status.no_signature_created,
            )
        }

        fn validation_chain_status_summary_text(
            status: &cortex_core::write_validation_chain::ValidationChainState,
        ) -> String {
            format!(
                "Read-only validation chain status. mcp_executable_write_tools=false. validation_chain_status={validation_chain_status:?}. validation_passed={validation_passed}. repo_mutation_detected={repo_mutation_detected}. no_write_performed={no_write_performed}. primary_blocker={primary_blocker:?}",
                validation_chain_status = status.validation_chain_status,
                validation_passed = status.validation_passed,
                repo_mutation_detected = status.repo_mutation_detected,
                no_write_performed = status.no_write_performed,
                primary_blocker = status.primary_blocker,
            )
        }

        fn explicit_enablement_status_summary_text(
            status: &cortex_core::write_explicit_enablement::ExplicitEnablementState,
        ) -> String {
            format!(
                "Read-only explicit enablement status. mcp_executable_write_tools=false. explicit_enablement_status={explicit_enablement_status:?}. enablement_allowed={enablement_allowed}. execute_real_allowed={execute_real_allowed}. repo_root_execution_allowed={repo_root_execution_allowed}. primary_blocker={primary_blocker:?}",
                explicit_enablement_status = status.explicit_enablement_status,
                enablement_allowed = status.enablement_allowed,
                execute_real_allowed = status.execute_real_allowed,
                repo_root_execution_allowed = status.repo_root_execution_allowed,
                primary_blocker = status.primary_blocker,
            )
        }

        fn write_approval_preview_summary_text(
            issue_decision: &cortex_core::write_approval::WriteApprovalIssueDecision,
        ) -> String {
            format!(
                "Preview-only approval boundary. mcp_executable_write_tools=false. issued={issued}. fixture_only={fixture_only}. production_allowed=false. production_approval_available=false. denial_reason={denial_reason:?}",
                issued = issue_decision.issued,
                fixture_only = issue_decision.fixture_only,
                denial_reason = issue_decision.denial_reason,
            )
        }

        fn write_audit_status_summary_text(summary: &WriteAuditStorageSummary) -> String {
            format!(
                "Read-only write audit status. mcp_executable_write_tools=false. total_events={total_events}. preview_event_count={preview_event_count}. fixture_event_count={fixture_event_count}. production_event_insert_available=false. retained_limit={retained_limit}",
                total_events = summary.total_events,
                preview_event_count = summary.preview_event_count,
                fixture_event_count = summary.fixture_event_count,
                retained_limit = summary.retained_limit,
            )
        }

        fn write_recovery_preview_summary_text(
            packet: &cortex_core::write_recovery::WriteRecoveryPacket,
        ) -> String {
            format!(
                "Preview-only recovery boundary. mcp_executable_write_tools=false. production_recovery_supported=false. repo_mutation_detected={repo_mutation_detected}. file_count={file_count}",
                repo_mutation_detected = packet.repo_mutation_detected,
                file_count = packet.files.len(),
            )
        }

        fn write_preflight_preview_summary_text(
            preflight: &cortex_core::write_preflight::WritePreflightDecision,
        ) -> String {
            format!(
                "Write preflight preview: status={:?} fixture_available={} production_available={} blockers={}",
                preflight.status,
                preflight.fixture_available,
                preflight.production_available,
                preflight.blockers.len(),
            )
        }

        fn write_confirmation_preview_summary_text(
            confirmation: &cortex_core::write_confirmation::WriteConfirmationDecision,
        ) -> String {
            format!(
                "Write confirmation preview: fixture_drill_allowed={} production_execution_allowed={} blockers={}",
                confirmation.fixture_drill_allowed,
                confirmation.production_execution_allowed,
                confirmation.blockers.len(),
            )
        }

        fn write_recovery_drill_status_summary_text(summary: &WriteAuditStorageSummary) -> String {
            format!(
                "Write recovery drill status: fixture_only_proof_available preview_events={} fixture_events={} next_blocker=explicit user-approved limited executor enablement",
                summary.preview_event_count, summary.fixture_event_count,
            )
        }

        fn repo_executor_status_summary_text(
            status: &cortex_core::write_repo_executor::RepoExecutorStatus,
        ) -> String {
            format!(
                "Repo executor status: design_status={design_status:?} gate_status={gate_status:?} execution_enabled={execution_enabled} repo_root_mutation_allowed={repo_root_mutation_allowed} mcp_metadata_only={mcp_metadata_only}",
                design_status = status.design.design_status,
                gate_status = status.design.status,
                execution_enabled = status.policy.execution_enabled,
                repo_root_mutation_allowed = status.policy.repo_root_mutation_allowed,
                mcp_metadata_only = status.capabilities.mcp_metadata_only,
            )
        }

        fn repo_executor_preflight_summary_text(
            preflight: &RepoExecutorPreflightDecision,
        ) -> String {
            format!(
                "Repo executor preflight preview: status={status:?} preflight_status={preflight_status:?} tracked_status={tracked_status:?} repo_root_execution_enabled={repo_root_execution_enabled} blockers={blocker_count}",
                status = preflight.status,
                preflight_status = preflight.preflight_status,
                tracked_status = preflight.target_tracked_status,
                repo_root_execution_enabled = preflight.repo_root_execution_enabled,
                blocker_count = preflight.blockers.len(),
            )
        }

        fn repo_executor_approval_summary_text(
            decision: &cortex_core::write_repo_executor::RepoExecutorApprovalDecision,
        ) -> String {
            format!(
                "Repo executor approval preview: approval_status={approval_status:?} repo_execution_allowed={repo_execution_allowed} repo_root_execution_enabled={repo_root_execution_enabled} blockers={blocker_count}",
                approval_status = decision.approval_status,
                repo_execution_allowed = decision.repo_execution_allowed,
                repo_root_execution_enabled = decision.repo_root_execution_enabled,
                blocker_count = decision.blockers.len(),
            )
        }

        fn repo_executor_recovery_summary_text(
            recovery: &cortex_core::write_repo_executor::RepoExecutorRecoveryPlan,
        ) -> String {
            format!(
                "Repo executor recovery requirements: recovery_status={recovery_status:?} recovery_ready={recovery_ready} repo_root_execution_enabled={repo_root_execution_enabled} snapshot_creation={snapshot_creation} secret_reads={secret_reads} blockers={blocker_count}",
                recovery_status = recovery.recovery_status,
                recovery_ready = recovery.recovery_ready,
                repo_root_execution_enabled = recovery.repo_root_execution_enabled,
                snapshot_creation = recovery.creates_file_snapshots,
                secret_reads = recovery.reads_secret_files,
                blocker_count = recovery.blockers.len(),
            )
        }

        fn write_audit_summary_id(summary: &WriteAuditStorageSummary) -> String {
            hash_input(&format!(
                "write_audit_summary:total={} preview={} fixture={} oldest={:?} newest={:?} production_insert={}",
                summary.total_events,
                summary.preview_event_count,
                summary.fixture_event_count,
                summary.oldest_created_at,
                summary.newest_created_at,
                summary.production_event_insert_available,
            ))
        }

        fn write_recovery_packet_id(
            packet: &cortex_core::write_recovery::WriteRecoveryPacket,
        ) -> String {
            hash_input(&format!(
                "write_recovery_packet:plan_id={} execution_id={} repo_root_hash={} fixture_root={} files={} repo_mutation_detected={} production_supported={}",
                packet.plan_id,
                packet.execution_id,
                packet.repo_root_hash,
                packet.fixture_root,
                packet.files.len(),
                packet.repo_mutation_detected,
                packet.production_recovery_supported,
            ))
        }

        fn dirty_tree_status_from_decision(
            decision: &WriteExecutionDecision,
        ) -> WritePlanDirtyTreePolicyStatus {
            if decision.blockers.iter().any(|blocker| {
                blocker.code
                    == cortex_core::write_executor::WriteExecutionBlockerCode::DirtyTreeNotClean
            }) {
                WritePlanDirtyTreePolicyStatus::Dirty
            } else {
                WritePlanDirtyTreePolicyStatus::Unknown
            }
        }

        fn path_policy_status_from_decision(
            decision: &WriteExecutionDecision,
        ) -> cortex_core::write_plan::WritePlanPathPolicyStatus {
            if decision.blockers.iter().any(|blocker| {
                blocker.code == cortex_core::write_executor::WriteExecutionBlockerCode::UnsafePath
            }) {
                cortex_core::write_plan::WritePlanPathPolicyStatus::BlockedInvalidPath
            } else {
                cortex_core::write_plan::WritePlanPathPolicyStatus::Allowed
            }
        }

        fn sandbox_eligible_from_decision(decision: &WriteExecutionDecision) -> bool {
            !decision.blockers.iter().any(|blocker| {
                blocker.code
                    == cortex_core::write_executor::WriteExecutionBlockerCode::SandboxIneligible
            })
        }

        fn parse_resource_uri(uri: &str) -> Option<ResourceUri> {
            if let Some(path) = uri.strip_prefix("cortex://job/") {
                if let Some(job_id) = path.strip_suffix("/result") {
                    return Some(ResourceUri::JobResult(job_id.to_string()));
                }
                if let Some(job_id) = path.strip_suffix("/events") {
                    return Some(ResourceUri::JobEvents(job_id.to_string()));
                }
            }

            if let Some(path) = uri.strip_prefix("cortex://project/")
                && let Some(project_id) = path.strip_suffix("/brief")
            {
                return Some(ResourceUri::ProjectBrief(project_id.to_string()));
            }

            if let Some(invocation_id) = uri.strip_prefix("cortex://compact/tool-result/")
                && !invocation_id.is_empty()
            {
                return Some(ResourceUri::SnapshotToolResult(invocation_id.to_string()));
            }

            if let Some(encoded_path) = uri.strip_prefix("cortex://project/file-preview/") {
                return dynamic_resource_decode(encoded_path).map(ResourceUri::ProjectFilePreview);
            }

            if let Some(encoded_path) = uri.strip_prefix("cortex://project/dir-list/") {
                return dynamic_resource_decode(encoded_path).map(ResourceUri::ProjectDirList);
            }

            if let Some(encoded_query) = uri.strip_prefix("cortex://project/search/") {
                return dynamic_resource_decode(encoded_query).map(ResourceUri::ProjectSearch);
            }

            if uri == "cortex://git/status" {
                return Some(ResourceUri::GitStatus);
            }

            if uri == "cortex://git/diff-summary" {
                return Some(ResourceUri::GitDiffSummary);
            }

            if uri == "cortex://providers/health" {
                return Some(ResourceUri::ProviderHealth);
            }

            if uri == "cortex://capabilities/local-readonly-tools" {
                return Some(ResourceUri::CapabilitiesLocalReadonlyTools);
            }

            if uri == "cortex://tools/capabilities" {
                return Some(ResourceUri::ToolsCapabilities);
            }

            if uri == "cortex://tools/audit/recent" {
                return Some(ResourceUri::ToolAuditRecent);
            }

            if let Some(project_id) = uri.strip_prefix("cortex://tools/audit/")
                && !project_id.is_empty()
                && project_id != "recent"
            {
                return Some(ResourceUri::ToolAuditProject(project_id.to_string()));
            }

            if uri == "cortex://cli-engines/configured" {
                return Some(ResourceUri::CliEnginesConfigured);
            }

            if uri == "cortex://cli-engines/audit/recent" {
                return Some(ResourceUri::CliEngineAuditRecent);
            }

            if uri == "cortex://cli-engines/validation/recent" {
                return Some(ResourceUri::CliEngineValidationRecent);
            }

            if let Some(engine_id) = uri.strip_prefix("cortex://cli-engines/validation/")
                && !engine_id.is_empty()
                && engine_id != "recent"
            {
                return Some(ResourceUri::CliEngineValidation(engine_id.to_string()));
            }

            if let Some(engine_id) = uri.strip_prefix("cortex://cli-engines/audit/")
                && !engine_id.is_empty()
                && engine_id != "recent"
            {
                return Some(ResourceUri::CliEngineAudit(engine_id.to_string()));
            }

            if let Some(path) = uri.strip_prefix("cortex://arena/")
                && let Some(run_id) = path.strip_suffix("/tool-events")
                && !run_id.is_empty()
            {
                return Some(ResourceUri::ArenaToolEvents(run_id.to_string()));
            }

            if let Some(run_id) = uri.strip_prefix("cortex://arena/cli-engine/")
                && !run_id.is_empty()
            {
                return Some(ResourceUri::ArenaCliEngine(run_id.to_string()));
            }

            if let Some(path) = uri.strip_prefix("cortex://council/")
                && let Some(plan_id) = path.strip_suffix("/summary")
            {
                return Some(ResourceUri::CouncilSummary(plan_id.to_string()));
            }

            if let Some(path) = uri.strip_prefix("cortex://council/")
                && let Some(plan_id) = path.strip_suffix("/tool-audit")
                && !plan_id.is_empty()
            {
                return Some(ResourceUri::CouncilToolAudit(plan_id.to_string()));
            }

            None
        }

        fn read_local_readonly_capabilities_resource(uri: &str) -> Result<Value, String> {
            let tools = local_readonly_tools();
            let payload: Vec<Value> = tools
                .into_iter()
                .map(|tool| {
                    serde_json::json!({
                        "tool_id": tool.tool_id,
                        "description": tool.description,
                        "input_schema": tool.input_schema,
                        "output_schema": tool.output_schema,
                        "safety_class": tool.safety_class,
                    })
                })
                .collect();
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_dynamic_tool_resource(
            uri: &str,
            tool_id: &str,
            args: serde_json::Value,
        ) -> Result<Value, String> {
            let compact = execute_dynamic_tool_impl(tool_id, &args);
            if compact
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or("error")
                != "ok"
            {
                return Err(compact
                    .get("summary")
                    .and_then(|value| value.as_str())
                    .unwrap_or("dynamic resource read failed")
                    .to_string());
            }

            let mut notes = Vec::new();
            if compact
                .get("truncated")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
            {
                notes.push("Preview capped to compact resource limits.".to_string());
            }
            if compact.to_string().contains("[REDACTED_SECRET_LINE]") {
                notes.push("Secret-like content was redacted.".to_string());
            }

            let payload = serde_json::json!({
                "uri": uri,
                "compact_result": compact,
                "notes": notes,
            });
            let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            let mut content = serde_json::json!({
                "uri": uri,
                "mimeType": "application/json",
                "text": text,
            });
            if let Some(size) = payload["compact_result"]["byte_count"].as_u64() {
                content["size"] = serde_json::json!(size);
            }

            Ok(serde_json::json!({ "contents": [content] }))
        }

        fn read_dynamic_tool_snapshot_resource(
            db: &Database,
            invocation_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let row = db
                .get_dynamic_tool_invocation(invocation_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("snapshot not found: {}", invocation_id))?;

            let compact_json = row
                .compact_result_json
                .ok_or_else(|| format!("snapshot payload missing: {}", invocation_id))?;
            let compact: serde_json::Value =
                serde_json::from_str(&compact_json).map_err(|e| e.to_string())?;
            let snapshot_uri = row
                .snapshot_resource_uri
                .clone()
                .unwrap_or_else(|| uri.to_string());

            let payload = serde_json::json!({
                "uri": uri,
                "invocation_id": invocation_id,
                "snapshot": true,
                "read_mode": "snapshot",
                "read_stability_note": "Read from persisted compact snapshot envelope; does not recompute live project state.",
                "resource_mode": row.resource_mode,
                "source_bytes": row.source_byte_count.unwrap_or(0),
                "response_bytes": row.response_byte_count.unwrap_or(0),
                "compact_json_bytes": compact_json.len(),
                "snapshot_uri": snapshot_uri,
                "live_uri": row.live_resource_uri,
                "compact_result": compact,
                "notes": [
                    "Snapshot compact resource is stable and reflects tools/call capture time."
                ],
            });
            let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            let mut content = serde_json::json!({
                "uri": uri,
                "mimeType": "application/json",
                "text": text,
            });
            if let Some(size) = row.response_byte_count
                && size > 0
            {
                content["size"] = serde_json::json!(size);
            }

            Ok(serde_json::json!({ "contents": [content] }))
        }

        fn read_tool_audit_recent_resource(db: &Database, uri: &str) -> Result<Value, String> {
            let store = ToolInvocationStore::new(db.conn());
            let rows = store
                .list_recent(RESOURCE_TOOL_AUDIT_LIMIT as i64)
                .map_err(|e| e.to_string())?;
            Self::render_tool_audit_rows(uri, rows)
        }

        fn read_tool_audit_project_resource(
            db: &Database,
            project_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = ToolInvocationStore::new(db.conn());
            let rows = store
                .list_by_project(project_id, RESOURCE_TOOL_AUDIT_LIMIT as i64)
                .map_err(|e| e.to_string())?;
            Self::render_tool_audit_rows(uri, rows)
        }

        fn read_council_tool_audit_resource(
            db: &Database,
            plan_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = ToolInvocationStore::new(db.conn());
            let rows = store
                .list_by_plan(plan_id, RESOURCE_TOOL_AUDIT_LIMIT as i64)
                .map_err(|e| e.to_string())?;
            Self::render_tool_audit_rows(uri, rows)
        }

        fn configured_cli_engine_ids() -> Vec<String> {
            let config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
                .unwrap_or_else(|_| "config/default-cli-engines.json".to_string());
            let path = std::path::Path::new(&config_path);
            if !path.exists() {
                return Vec::new();
            }
            let Ok(registry) =
                cortex_core::cli_engine_registry::CliEngineRegistry::load_from_path(path)
            else {
                return Vec::new();
            };
            registry
                .list()
                .iter()
                .map(|engine| engine.engine_id.clone())
                .collect()
        }

        fn read_cli_engines_configured_resource(uri: &str) -> Result<Value, String> {
            let config_path = std::env::var("CORTEX_CLI_ENGINE_CONFIG_PATH")
                .unwrap_or_else(|_| "config/default-cli-engines.json".to_string());
            let path = std::path::Path::new(&config_path);

            let payload = if path.exists() {
                cortex_core::cli_engine_registry::CliEngineRegistry::load_from_path(path)
                    .map(|registry| {
                        registry
                            .list()
                            .iter()
                            .map(|engine| {
                                serde_json::json!({
                                    "engine_id": engine.engine_id,
                                    "kind": format!("{:?}", engine.kind),
                                    "display_name": engine.display_name,
                                    "enabled": engine.enabled,
                                    "supports_stdin": engine.supports_stdin,
                                    "supports_json_output": engine.supports_json_output,
                                    "timeout_ms": engine.timeout_ms,
                                    "max_output_chars": engine.max_output_chars,
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_cli_engine_audit_recent_resource(
            db: &Database,
            uri: &str,
        ) -> Result<Value, String> {
            let store = CliEngineInvocationStore::new(db.conn());
            let rows = store
                .list_cli_engine_invocations(None, RESOURCE_CLI_ENGINE_AUDIT_LIMIT as i64)
                .map_err(|e| e.to_string())?;
            Self::render_cli_engine_audit_rows(uri, rows)
        }

        fn read_cli_engine_audit_resource(
            db: &Database,
            engine_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = CliEngineInvocationStore::new(db.conn());
            let rows = store
                .list_cli_engine_invocations(
                    Some(engine_id),
                    RESOURCE_CLI_ENGINE_AUDIT_LIMIT as i64,
                )
                .map_err(|e| e.to_string())?;
            Self::render_cli_engine_audit_rows(uri, rows)
        }

        fn read_cli_engine_validation_recent_resource(
            db: &Database,
            uri: &str,
        ) -> Result<Value, String> {
            let store = CliEngineValidationStore::new(db.conn());
            let rows = store
                .list_cli_engine_validations(RESOURCE_CLI_ENGINE_AUDIT_LIMIT as i64)
                .map_err(|e| e.to_string())?;
            let payload = rows
                .into_iter()
                .map(|row| {
                    let metadata = serde_json::from_str::<serde_json::Value>(&row.metadata_json)
                        .unwrap_or_else(|_| serde_json::json!({}));
                    serde_json::json!({
                        "validation_id": row.validation_id,
                        "engine_id": row.engine_id,
                        "validation_level": row.validation_level,
                        "probe_status": row.probe_status,
                        "prompt_status": row.prompt_status,
                        "mutation_guard_status": row.mutation_guard_status,
                        "executable_available": row.executable_available,
                        "version": row.version,
                        "latency_ms": row.latency_ms,
                        "metadata": metadata,
                        "created_at": row.created_at,
                    })
                })
                .collect::<Vec<_>>();
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_cli_engine_validation_resource(
            db: &Database,
            engine_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = CliEngineValidationStore::new(db.conn());
            let row = store
                .latest_cli_engine_validation(engine_id)
                .map_err(|e| e.to_string())?;
            let payload = if let Some(row) = row {
                let metadata = serde_json::from_str::<serde_json::Value>(&row.metadata_json)
                    .unwrap_or_else(|_| serde_json::json!({}));
                serde_json::json!({
                    "engine_id": engine_id,
                    "validation": {
                        "validation_id": row.validation_id,
                        "validation_level": row.validation_level,
                        "probe_status": row.probe_status,
                        "prompt_status": row.prompt_status,
                        "mutation_guard_status": row.mutation_guard_status,
                        "executable_available": row.executable_available,
                        "version": row.version,
                        "latency_ms": row.latency_ms,
                        "metadata": metadata,
                        "created_at": row.created_at,
                    }
                })
            } else {
                serde_json::json!({
                    "engine_id": engine_id,
                    "validation": serde_json::Value::Null,
                })
            };

            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_arena_cli_engine_resource(
            db: &Database,
            run_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let arena = ArenaStore::new(db.conn());
            let report = arena
                .run_report(run_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("arena run not found: {run_id}"))?;

            let overall_score =
                serde_json::from_str::<serde_json::Value>(&report.run.metadata_json)
                    .ok()
                    .and_then(|metadata| metadata.get("overall_score").cloned())
                    .unwrap_or(serde_json::Value::Null);

            let payload = serde_json::json!({
                "run_id": report.run.arena_run_id,
                "suite_id": report.run.suite_id,
                "partner_id": report.judgments.first().map(|judgment| judgment.partner_id.clone()),
                "run_state": report.run.status,
                "judgment_count": report.judgments.len(),
                "overall_score": overall_score,
            });

            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn render_cli_engine_audit_rows(
            uri: &str,
            rows: Vec<cortex_storage::db::CliEngineInvocationRow>,
        ) -> Result<Value, String> {
            let payload = rows
                .into_iter()
                .map(|row| {
                    let output_preview_raw =
                        Self::redact_sensitive_text(row.output_preview.as_deref().unwrap_or(""));
                    let stderr_preview_raw =
                        Self::redact_sensitive_text(row.stderr_preview.as_deref().unwrap_or(""));
                    let (output_preview, output_truncated) =
                        Self::cap_text(&output_preview_raw, RESOURCE_TEXT_PREVIEW_LIMIT);
                    let (stderr_preview, stderr_truncated) =
                        Self::cap_text(&stderr_preview_raw, RESOURCE_TEXT_PREVIEW_LIMIT);
                    serde_json::json!({
                        "invocation_id": row.invocation_id,
                        "engine_id": row.engine_id,
                        "kind": row.kind,
                        "status": row.status,
                        "input_hash": row.input_hash,
                        "output_hash": row.output_hash,
                        "output_preview": output_preview,
                        "output_preview_truncated": output_truncated,
                        "stderr_preview": stderr_preview,
                        "stderr_preview_truncated": stderr_truncated,
                        "latency_ms": row.latency_ms,
                        "exit_code": row.exit_code,
                        "metadata_present": row.metadata_json != "{}",
                        "created_at": row.created_at,
                    })
                })
                .collect::<Vec<_>>();
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn render_tool_audit_rows(
            uri: &str,
            rows: Vec<cortex_storage::db::ToolInvocationRow>,
        ) -> Result<Value, String> {
            let payload: Vec<Value> = rows
                .into_iter()
                .map(|row| {
                    let sanitized_preview =
                        Self::redact_sensitive_text(row.output_preview.as_deref().unwrap_or(""));
                    let (preview, preview_truncated) =
                        Self::cap_text(&sanitized_preview, RESOURCE_TEXT_PREVIEW_LIMIT);
                    serde_json::json!({
                        "invocation_id": row.invocation_id,
                        "project_id": row.project_id,
                        "tool_id": row.tool_id,
                        "caller": row.caller,
                        "status": row.status,
                        "policy_decision": row.policy_decision,
                        "input_hash": row.input_hash,
                        "latency_ms": row.latency_ms,
                        "output_hash": row.output_hash,
                        "output_preview": preview,
                        "output_preview_truncated": preview_truncated,
                        "metadata_hash": hash_input(&row.metadata_json),
                        "created_at": row.created_at,
                    })
                })
                .collect();
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_arena_tool_events_resource(
            db: &Database,
            run_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let arena = ArenaStore::new(db.conn());
            let events = arena
                .list_arena_tool_events(run_id)
                .map_err(|e| e.to_string())?;
            let payload: Vec<Value> = events
                .into_iter()
                .take(RESOURCE_TOOL_AUDIT_LIMIT)
                .map(|event| {
                    let payload_value = event
                        .payload_json
                        .as_deref()
                        .and_then(|text| serde_json::from_str::<Value>(text).ok())
                        .unwrap_or(Value::Null);
                    let status = payload_value
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown");
                    let audit_id = payload_value
                        .get("audit_id")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let raw_preview = payload_value
                        .get("output_preview")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let sanitized_preview = Self::redact_sensitive_text(raw_preview);
                    let (output_preview, output_preview_truncated) =
                        Self::cap_text(&sanitized_preview, RESOURCE_TEXT_PREVIEW_LIMIT);
                    serde_json::json!({
                        "arena_tool_event_id": event.arena_tool_event_id,
                        "arena_run_id": event.arena_run_id,
                        "arena_case_id": event.arena_case_id,
                        "partner_id": event.partner_id,
                        "tool_id": event.tool_id,
                        "tool_name": event.tool_name,
                        "args_hash": event.args_hash,
                        "result_hash": event.result_hash,
                        "allowed": event.allowed,
                        "latency_ms": event.latency_ms,
                        "event_type": event.event_type,
                        "status": status,
                        "audit_id": audit_id,
                        "payload_hash": event.payload_json.as_deref().map(hash_input),
                        "output_preview": output_preview,
                        "output_preview_truncated": output_preview_truncated,
                        "created_at": event.created_at,
                    })
                })
                .collect();

            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_council_summary_resource(
            db: &Database,
            plan_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let council = CouncilStore::new(db.conn());
            let plan = council
                .get_plan(plan_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("plan not found: {plan_id}"))?;
            let assignments = council
                .list_assignments(plan_id)
                .map_err(|e| e.to_string())?;
            let outputs = council.list_outputs(plan_id).map_err(|e| e.to_string())?;
            let synthesis = council
                .latest_synthesis(plan_id)
                .map_err(|e| e.to_string())?;
            let payload = serde_json::json!({
                "plan": {
                    "plan_id": plan.plan_id,
                    "status": plan.status,
                    "role": plan.role,
                    "complexity": plan.complexity,
                    "strategy": plan.synthesis_strategy,
                    "created_at": plan.created_at,
                    "updated_at": plan.updated_at,
                },
                "assignments": assignments
                    .iter()
                    .take(RESOURCE_COUNCIL_ASSIGNMENT_LIMIT)
                    .map(|a| serde_json::json!({
                        "assignment_id": a.assignment_id,
                        "partner_id": a.partner_id,
                        "status": a.status,
                        "job_id": a.job_id,
                    }))
                    .collect::<Vec<_>>(),
                "outputs": outputs
                    .iter()
                    .take(RESOURCE_COUNCIL_OUTPUT_LIMIT)
                    .map(|o| serde_json::json!({
                        "output_id": o.output_id,
                        "assignment_id": o.assignment_id,
                        "status": o.status,
                        "confidence": o.confidence,
                    }))
                    .collect::<Vec<_>>(),
                "synthesis": synthesis.map(|s| serde_json::json!({
                    "synthesis_id": s.synthesis_id,
                    "status": s.status,
                    "confidence": s.confidence,
                    "needs_frontier": s.needs_frontier,
                })),
                "truncated": {
                    "assignments": assignments.len() > RESOURCE_COUNCIL_ASSIGNMENT_LIMIT,
                    "outputs": outputs.len() > RESOURCE_COUNCIL_OUTPUT_LIMIT,
                }
            });
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn read_job_result_resource(
            db: &Database,
            job_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = JobStore::new(db.conn());
            let job = store
                .get_job(job_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("job not found: {}", job_id))?;
            let result = ResultStore::new(db.conn())
                .get_result_by_job_id(job_id)
                .map_err(|e| e.to_string())?;

            let payload = match result {
                Some(result) => serde_json::json!({
                    "job_id": result.job_id,
                    "result_id": result.result_id,
                    "state": job.state,
                    "output_hash": hash_input(&result.compact_output),
                    "output_chars": result.compact_output.chars().count(),
                    "full_output_available": result.full_output.is_some(),
                    "output_mode": result.output_mode,
                    "token_estimate": result.token_estimate,
                    "provider_chain": Self::normalize_provider_chain(
                        result.provider_chain.as_str(),
                        job.provider_id.as_deref(),
                        job.model_id.as_deref(),
                        job.state.as_str(),
                    ),
                    "created_at": result.created_at,
                }),
                None => serde_json::json!({
                    "job_id": job.job_id,
                    "state": job.state,
                    "message": job.compact_summary.unwrap_or_else(|| "No result available".to_string()),
                }),
            };

            let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text,
                }]
            }))
        }

        fn read_job_events_resource(
            db: &Database,
            job_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let store = JobStore::new(db.conn());
            let events = store
                .list_job_events(job_id, RESOURCE_EVENTS_LIMIT)
                .map_err(|e| e.to_string())?;
            if events.is_empty() {
                return Err(format!("no events found for job: {}", job_id));
            }

            let payload: Vec<Value> = events
                .into_iter()
                .map(|event| {
                    let (message_preview, message_truncated) =
                        Self::cap_text(&event.compact_message, RESOURCE_TEXT_PREVIEW_LIMIT);
                    serde_json::json!({
                        "event_id": event.event_id,
                        "job_id": event.job_id,
                        "timestamp": event.timestamp,
                        "event_type": event.event_type,
                        "message_preview": message_preview,
                        "message_truncated": message_truncated,
                        "message_hash": hash_input(&event.compact_message),
                        "metadata_present": event.metadata_json.is_some(),
                    })
                })
                .collect();

            let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": text,
                }]
            }))
        }

        fn read_project_brief_resource(
            db: &Database,
            project_id: &str,
            uri: &str,
        ) -> Result<Value, String> {
            let brief = JobStore::new(db.conn())
                .project_brief(project_id, 10, RESOURCE_PROJECT_BRIEF_LIMIT)
                .map_err(|e| e.to_string())?;
            if brief.is_empty() {
                return Err(format!("project brief not found: {}", project_id));
            }

            let (brief_preview, truncated) = Self::cap_text(&brief, RESOURCE_BRIEF_PREVIEW_LIMIT);

            Ok(serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&serde_json::json!({
                        "project_id": project_id,
                        "brief_hash": hash_input(&brief),
                        "brief_preview": brief_preview,
                        "brief_preview_truncated": truncated,
                    })).map_err(|e| e.to_string())?,
                }]
            }))
        }

        fn normalize_provider_chain(
            provider_chain: &str,
            provider_id: Option<&str>,
            model_id: Option<&str>,
            state: &str,
        ) -> Value {
            let parsed = serde_json::from_str::<Value>(provider_chain).ok();
            let Some(Value::Array(entries)) = parsed else {
                return Value::Array(vec![]);
            };

            Value::Array(
                entries
                    .into_iter()
                    .filter_map(|entry| {
                        Self::normalize_provider_chain_entry(entry, provider_id, model_id, state)
                    })
                    .collect(),
            )
        }

        fn normalize_provider_chain_entry(
            entry: Value,
            provider_id: Option<&str>,
            model_id: Option<&str>,
            state: &str,
        ) -> Option<Value> {
            match entry {
                Value::Object(mut object) => {
                    object
                        .entry("provider".to_string())
                        .or_insert_with(|| serde_json::json!(provider_id.unwrap_or("")));
                    object
                        .entry("model".to_string())
                        .or_insert_with(|| serde_json::json!(model_id.unwrap_or("")));
                    object
                        .entry("status".to_string())
                        .or_insert_with(|| serde_json::json!(state));
                    object
                        .entry("latency_ms".to_string())
                        .or_insert(Value::Null);
                    Some(Value::Object(object))
                }
                Value::String(provider) => Some(serde_json::json!({
                    "provider": provider,
                    "model": model_id.unwrap_or(""),
                    "status": state,
                    "latency_ms": Value::Null,
                })),
                _ => None,
            }
        }
    }

    enum ResourceUri {
        JobResult(String),
        JobEvents(String),
        ProjectBrief(String),
        SnapshotToolResult(String),
        ProjectFilePreview(String),
        ProjectDirList(String),
        ProjectSearch(String),
        GitStatus,
        GitDiffSummary,
        ProviderHealth,
        CapabilitiesLocalReadonlyTools,
        ToolsCapabilities,
        ToolAuditRecent,
        ToolAuditProject(String),
        CliEnginesConfigured,
        CliEngineAuditRecent,
        CliEngineValidationRecent,
        CliEngineValidation(String),
        CliEngineAudit(String),
        ArenaToolEvents(String),
        ArenaCliEngine(String),
        CouncilSummary(String),
        CouncilToolAudit(String),
    }

    fn recover_on_init_enabled() -> bool {
        std::env::var("CORTEX_MCP_RECOVER_ON_INIT")
            .map(|value| {
                !matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
            })
            .unwrap_or(true)
    }

    fn dynamic_resource_encode(value: &str) -> String {
        let mut encoded = String::new();
        for byte in value.as_bytes() {
            let ch = *byte as char;
            if ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-') {
                encoded.push(ch);
            } else {
                let _ = write!(&mut encoded, "%{:02X}", byte);
            }
        }
        encoded
    }

    fn dynamic_resource_decode(value: &str) -> Option<String> {
        let bytes = value.as_bytes();
        let mut decoded = Vec::with_capacity(bytes.len());
        let mut index = 0usize;
        while index < bytes.len() {
            if bytes[index] == b'%' {
                if index + 2 >= bytes.len() {
                    return None;
                }
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
                decoded.push(u8::from_str_radix(hex, 16).ok()?);
                index += 3;
            } else {
                decoded.push(bytes[index]);
                index += 1;
            }
        }
        String::from_utf8(decoded).ok()
    }

    fn dynamic_project_file_preview_uri(path: &str) -> String {
        format!(
            "cortex://project/file-preview/{}",
            dynamic_resource_encode(path.trim())
        )
    }

    fn dynamic_project_dir_list_uri(path: &str) -> String {
        let trimmed = if path.trim().is_empty() {
            "."
        } else {
            path.trim()
        };
        format!(
            "cortex://project/dir-list/{}",
            dynamic_resource_encode(trimmed)
        )
    }

    fn dynamic_project_search_uri(query: &str) -> String {
        format!(
            "cortex://project/search/{}",
            dynamic_resource_encode(query.trim())
        )
    }

    fn dynamic_snapshot_resource_uri(invocation_id: &str) -> String {
        format!("cortex://compact/tool-result/{}", invocation_id)
    }

    fn dynamic_compact_output_schema() -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "tool_id": { "type": "string" },
                "status": { "type": "string" },
                "kind": { "type": "string" },
                "summary": { "type": "string" },
                "preview_lines": {
                    "type": "array",
                    "items": { "type": "string" },
                },
                "preview_text": { "type": ["string", "null"] },
                "item_count": { "type": "integer" },
                "omitted_count": { "type": "integer" },
                "byte_count": { "type": "integer" },
                "source_byte_count": { "type": "integer" },
                "response_byte_count": { "type": "integer" },
                "token_estimate": { "type": "integer" },
                "truncated": { "type": "boolean" },
                "resource_ref": { "type": ["string", "null"] },
                "resource_uri": { "type": ["string", "null"] },
                "resource_mode": { "type": "string", "enum": ["live", "snapshot", "metadata_only"] },
                "resource_stability_note": { "type": "string" },
                "safety": { "type": "object" },
                "compression": { "type": "object" },
                "machine_data": { "type": "object" }
            },
            "required": [
                "tool_id",
                "status",
                "kind",
                "summary",
                "preview_lines",
                "item_count",
                "omitted_count",
                "byte_count",
                "source_byte_count",
                "response_byte_count",
                "token_estimate",
                "truncated",
                "resource_mode",
                "resource_stability_note",
                "safety",
                "compression",
                "machine_data"
            ]
        })
    }

    const DYNAMIC_TOOL_IDS: [&str; 6] = [
        "project.git.status",
        "project.files.read",
        "project.files.list",
        "project.search_text",
        "project.git.diff_summary",
        "cortex.provider.health",
    ];

    fn public_tool_name(tool_name: &str) -> String {
        tool_name.replace('.', "_")
    }

    fn advertise_tool_name(mut tool: serde_json::Value) -> serde_json::Value {
        if let Some(tool_object) = tool.as_object_mut()
            && let Some(name) = tool_object.get("name").and_then(|value| value.as_str())
        {
            tool_object.insert(
                "name".to_string(),
                serde_json::json!(public_tool_name(name)),
            );
        }
        tool
    }

    fn resolve_mcp_tool_name(name: &str) -> Option<String> {
        mcp_tools()
            .into_iter()
            .map(|tool| tool.tool_id.0)
            .chain(DYNAMIC_TOOL_IDS.into_iter().map(str::to_string))
            .find(|tool_name| name == tool_name || name == public_tool_name(tool_name))
    }

    fn dynamic_mcp_tools() -> Vec<serde_json::Value> {
        let output_schema = dynamic_compact_output_schema();
        vec![
            serde_json::json!({
                "name": "project.git.status",
                "description": "Run git status --short under project root. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "required": [],
                },
                "outputSchema": output_schema.clone(),
            }),
            serde_json::json!({
                "name": "project.files.read",
                "description": "Read a file under project root. Denies .env and sensitive files.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path relative to project root" },
                    },
                    "required": ["path"],
                },
                "outputSchema": output_schema.clone(),
            }),
            serde_json::json!({
                "name": "project.files.list",
                "description": "List files under project root. Read-only. Capped at 50 entries.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Directory path" },
                    },
                },
                "outputSchema": output_schema.clone(),
            }),
            serde_json::json!({
                "name": "project.search_text",
                "description": "Search text in project files. Read-only. Capped at 20 matches.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Search query" },
                    },
                    "required": ["query"],
                },
                "outputSchema": output_schema.clone(),
            }),
            serde_json::json!({
                "name": "project.git.diff_summary",
                "description": "Return compact git diff summary. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                },
                "outputSchema": output_schema.clone(),
            }),
            serde_json::json!({
                "name": "cortex.provider.health",
                "description": "Show provider health summary from probe history. Read-only.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                },
                "outputSchema": output_schema,
            }),
        ]
    }

    fn persist_dynamic_snapshot(
        db: &Database,
        tool_id: &str,
        args: &serde_json::Value,
        live_result: &serde_json::Value,
    ) -> Result<(String, serde_json::Value), String> {
        let invocation_id = uuid::Uuid::new_v4().to_string();
        let snapshot_uri = dynamic_snapshot_resource_uri(&invocation_id);
        let mut snapshot_result = live_result.clone();
        snapshot_result["resource_mode"] = serde_json::json!("snapshot");
        snapshot_result["resource_stability_note"] =
            serde_json::json!(cortex_core::types::CompactResourceMode::Snapshot.stability_note());
        snapshot_result["resource_ref"] =
            serde_json::json!(format!("snapshot:tool-result:{}", invocation_id));
        snapshot_result["resource_uri"] = serde_json::json!(snapshot_uri.clone());
        snapshot_result["response_byte_count"] = serde_json::json!(0);
        for _ in 0..2 {
            let size = serde_json::to_vec(&snapshot_result)
                .map(|bytes| bytes.len() as u64)
                .unwrap_or(0);
            snapshot_result["response_byte_count"] = serde_json::json!(size);
        }

        let compact_json = serde_json::to_string(&snapshot_result).map_err(|e| e.to_string())?;
        let args_json = serde_json::to_string(args).unwrap_or_else(|_| "{}".to_string());
        let summary_preview = live_result
            .get("summary")
            .and_then(|value| value.as_str())
            .unwrap_or("compact tool result");
        let status = live_result
            .get("status")
            .and_then(|value| value.as_str())
            .unwrap_or("error");
        let error_kind = live_result
            .get("machine_data")
            .and_then(|value| value.get("error"))
            .and_then(|value| value.as_str());

        db.insert_dynamic_tool_invocation(
            &invocation_id,
            tool_id,
            status,
            "mcp",
            Some(&hash_input(&args_json)),
            Some(&ContextFitter::compact_result(&args_json, 240)),
            Some(&hash_input(&compact_json)),
            Some(&ContextFitter::compact_result(summary_preview, 240)),
            Some((args_json.len() as i64 / 4).max(1)),
            live_result
                .get("token_estimate")
                .and_then(|v| v.as_u64())
                .map(|v| v as i64),
            None,
            live_result
                .get("truncated")
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            error_kind,
            Some(&compact_json),
            snapshot_result
                .get("source_byte_count")
                .and_then(|value| value.as_u64())
                .map(|value| value as i64),
            snapshot_result
                .get("response_byte_count")
                .and_then(|value| value.as_u64())
                .map(|value| value as i64),
            snapshot_result
                .get("resource_mode")
                .and_then(|value| value.as_str()),
            snapshot_result
                .get("resource_stability_note")
                .and_then(|value| value.as_str()),
            live_result
                .get("resource_uri")
                .and_then(|value| value.as_str()),
            Some(&snapshot_uri),
            &chrono::Utc::now().to_rfc3339(),
        )
        .map_err(|e| e.to_string())?;

        // Prune snapshots if we exceed retention limit
        let retention_limit = std::env::var("CORTEX_COMPACT_SNAPSHOT_RETENTION")
            .ok()
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(150);
        let _ = db.prune_dynamic_tool_snapshots(retention_limit);

        Ok((snapshot_uri, snapshot_result))
    }

    fn try_dynamic_tool(
        id: serde_json::Value,
        name: &str,
        args: &serde_json::Value,
        db_path: Option<std::path::PathBuf>,
    ) -> Option<McpResponse> {
        if !DYNAMIC_TOOL_IDS.contains(&name) {
            return None;
        }

        let result = execute_dynamic_tool_impl(name, args);
        let compact_json = serde_json::to_string_pretty(&result).unwrap_or_default();
        let summary = result
            .get("summary")
            .and_then(|value| value.as_str())
            .unwrap_or("compact tool result");
        let backed_resource_uri = result
            .get("resource_uri")
            .and_then(|value| value.as_str())
            .filter(|uri| CortexHandlers::parse_resource_uri(uri).is_some())
            .map(str::to_string);
        let snapshot_uri = backed_resource_uri.as_ref().and_then(|_| {
            let resolved_db_path = db_path.clone().unwrap_or_else(CortexHandlers::db_path);
            if let Some(parent) = resolved_db_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            Database::open(&resolved_db_path).ok().and_then(|db| {
                if db.migrate().is_err() {
                    return None;
                }
                persist_dynamic_snapshot(&db, name, args, &result)
                    .ok()
                    .map(|(uri, _)| uri)
            })
        });
        let mut content = vec![serde_json::json!({
            "type": "text",
            "text": summary,
        })];
        if let Some(uri) = snapshot_uri.as_deref() {
            content.push(serde_json::json!({
                "type": "resource_link",
                "uri": uri,
                "name": format!("snapshot:{}", name),
                "description": "Stable snapshot compact envelope captured at tools/call time.",
                "mimeType": "application/json",
            }));
        }
        if let Some(uri) = backed_resource_uri.as_deref() {
            content.push(serde_json::json!({
                "type": "resource_link",
                "uri": uri,
                "name": result
                    .get("resource_ref")
                    .and_then(|value| value.as_str())
                    .unwrap_or(name),
                "description": summary,
                "mimeType": "application/json",
            }));
        }
        content.push(serde_json::json!({
            "type": "text",
            "text": compact_json,
        }));
        let mut resource_links = Vec::new();
        if let Some(uri) = snapshot_uri.as_deref() {
            resource_links.push(serde_json::json!({
                "uri": uri,
                "name": format!("snapshot:{}", name),
                "description": "Stable snapshot compact envelope captured at tools/call time.",
                "mimeType": "application/json",
            }));
        }
        if let Some(uri) = backed_resource_uri.as_deref() {
            resource_links.push(serde_json::json!({
                "uri": uri,
                "name": name,
                "description": summary,
                "mimeType": "application/json",
            }));
        }
        let compact_ref_name = result
            .get("resource_ref")
            .and_then(|value| value.as_str())
            .unwrap_or(name);
        let compact_ref_mode = if snapshot_uri.is_some() {
            serde_json::json!("snapshot")
        } else if backed_resource_uri.is_some() {
            serde_json::json!("live")
        } else {
            serde_json::json!("metadata_only")
        };
        let compact_ref_note = if snapshot_uri.is_some() {
            cortex_core::types::CompactResourceMode::Snapshot
                .stability_note()
                .to_string()
        } else if backed_resource_uri.is_some() {
            result
                .get("resource_stability_note")
                .and_then(|value| value.as_str())
                .unwrap_or("Live compact resource recomputes from current safe state when read.")
                .to_string()
        } else {
            cortex_core::types::CompactResourceMode::MetadataOnly
                .stability_note()
                .to_string()
        };
        let compact_uri = snapshot_uri
            .as_deref()
            .or(backed_resource_uri.as_deref())
            .map(str::to_string);
        let compact_readable = compact_uri.is_some();
        let compact_ref = serde_json::json!({
            "name": compact_ref_name,
            "uri": compact_uri,
            "snapshot_uri": snapshot_uri.clone(),
            "live_uri": backed_resource_uri.clone(),
            "readable": compact_readable,
            "mode": compact_ref_mode,
            "stability_note": compact_ref_note,
        });
        Some(McpResponse::success(
            id,
            serde_json::json!({
                "content": content,
                "structuredContent": &result,
                "compact_result": &result,
                "resource_links": resource_links,
                "compact_ref": compact_ref,
            }),
        ))
    }

    fn dynamic_token_estimate(text: &str) -> u64 {
        if text.trim().is_empty() {
            1
        } else {
            ((text.chars().count() as u64) / 4).max(1)
        }
    }

    fn dynamic_cap(text: &str, max_chars: usize) -> (String, bool) {
        let capped: String = text.chars().take(max_chars).collect();
        let truncated = text.chars().count() > max_chars;
        (capped, truncated)
    }

    fn dynamic_sensitive_path(path: &str) -> bool {
        let lower = path.to_lowercase();
        lower == ".env"
            || lower.starts_with(".env.")
            || lower.contains("/.env")
            || lower.contains("..")
            || lower.contains("id_rsa")
            || lower.contains(".pem")
            || lower.contains(".key")
            || lower.contains(".npmrc")
            || lower.contains(".netrc")
    }

    fn dynamic_line_looks_secret(line: &str) -> bool {
        let lower = line.to_ascii_lowercase();
        let upper = line.to_ascii_uppercase();
        lower.contains("secret_should_not_appear")
            || upper.contains("PRIVATE KEY")
            || upper.contains("API_KEY=")
            || upper.contains("TOKEN=")
            || lower.contains(&format!("{}{}", "sk", "-")) && line.len() > 20
            || lower.contains(&format!("{}{}", "gsk", "_")) && line.len() > 20
            || lower.contains(&format!("{}{}", "csk", "_")) && line.len() > 20
            || lower.contains(&format!("{}{}", "ghp", "_")) && line.len() > 20
    }

    fn dynamic_redact(text: &str) -> (String, bool) {
        let mut redacted = false;
        let lines = text
            .lines()
            .map(|line| {
                if dynamic_line_looks_secret(line) {
                    redacted = true;
                    "[REDACTED_SECRET_LINE]".to_string()
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>();
        let mut output = lines.join("\n");
        if text.ends_with('\n') {
            output.push('\n');
        }
        (output, redacted)
    }

    #[allow(clippy::too_many_arguments)]
    fn dynamic_compact_result(
        tool_id: &str,
        status: &str,
        kind: ToolResultKind,
        summary: String,
        preview_lines: Vec<String>,
        preview_text: Option<String>,
        item_count: u64,
        omitted_count: u64,
        byte_count: u64,
        truncated: bool,
        resource_ref: Option<String>,
        resource_uri: Option<String>,
        machine_data: serde_json::Value,
    ) -> serde_json::Value {
        let token_basis = serde_json::json!({
            "summary": summary,
            "preview_lines": preview_lines,
            "preview_text": preview_text,
            "machine_data": machine_data,
        })
        .to_string();
        let compact = CompactToolResult {
            tool_id: tool_id.to_string(),
            status: status.to_string(),
            kind,
            summary,
            preview_lines,
            preview_text,
            item_count,
            omitted_count,
            byte_count,
            source_byte_count: byte_count,
            response_byte_count: 0,
            token_estimate: dynamic_token_estimate(&token_basis),
            truncated,
            resource_ref,
            resource_uri,
            resource_mode: cortex_core::types::CompactResourceMode::MetadataOnly,
            resource_stability_note: String::new(),
            safety: ToolResultSafety::default(),
            compression: ToolResultCompression::default(),
            machine_data,
        }
        .apply_default_resource_semantics();
        serde_json::to_value(compact).unwrap_or_else(|_| serde_json::json!({}))
    }

    fn dynamic_error(
        tool_id: &str,
        status: &str,
        message: &str,
        error_kind: &str,
    ) -> serde_json::Value {
        dynamic_compact_result(
            tool_id,
            status,
            ToolResultKind::Error,
            message.to_string(),
            Vec::new(),
            Some(message.to_string()),
            0,
            0,
            message.len() as u64,
            false,
            None,
            None,
            serde_json::json!({ "error": error_kind }),
        )
    }

    fn dynamic_preview_lines(
        text: &str,
        line_limit: usize,
        char_limit: usize,
    ) -> (Vec<String>, String, bool) {
        let mut preview_lines = Vec::new();
        let mut used = 0usize;
        let mut truncated = false;
        for (index, line) in text.lines().enumerate() {
            if index >= line_limit || used >= char_limit {
                truncated = true;
                break;
            }
            let remaining = char_limit.saturating_sub(used);
            let (capped, line_truncated) = dynamic_cap(line, remaining);
            used += capped.chars().count() + 1;
            preview_lines.push(capped);
            truncated |= line_truncated;
            if line_truncated {
                break;
            }
        }
        if text.lines().count() > preview_lines.len() {
            truncated = true;
        }
        (preview_lines.clone(), preview_lines.join("\n"), truncated)
    }

    fn execute_dynamic_tool_impl(tool_id: &str, args: &serde_json::Value) -> serde_json::Value {
        use std::process::Command;
        match tool_id {
            "project.git.status" => {
                let out = Command::new("git").args(["status", "--short"]).output();
                match out {
                    Ok(o) => {
                        let text = String::from_utf8_lossy(&o.stdout).to_string();
                        let (redacted, secret_redacted) = dynamic_redact(&text);
                        let lines = redacted.lines().map(str::to_string).collect::<Vec<_>>();
                        let summary = if lines.is_empty() {
                            "Git working tree is clean".to_string()
                        } else {
                            format!("Git working tree has {} status entries", lines.len())
                        };
                        dynamic_compact_result(
                            tool_id,
                            "ok",
                            ToolResultKind::GitStatus,
                            summary,
                            lines.clone(),
                            Some(redacted),
                            lines.len() as u64,
                            0,
                            text.len() as u64,
                            secret_redacted,
                            Some("git:status".into()),
                            Some("cortex://git/status".into()),
                            serde_json::json!({ "status_lines": lines }),
                        )
                    }
                    Err(e) => dynamic_error(
                        tool_id,
                        "error",
                        &format!("Git status failed: {}", e),
                        "command_error",
                    ),
                }
            }
            "project.files.read" => {
                let path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("README.md");
                if dynamic_sensitive_path(path) {
                    return dynamic_error(
                        tool_id,
                        "denied",
                        "Request denied: sensitive file",
                        "sensitive_file",
                    );
                }
                match std::fs::read_to_string(path) {
                    Ok(content) => {
                        let byte_count = content.len() as u64;
                        let line_count = content.lines().count() as u64;
                        let (redacted, secret_redacted) = dynamic_redact(&content);
                        let (preview_lines, preview_text, preview_truncated) =
                            dynamic_preview_lines(&redacted, 32, 2000);
                        let omitted_count = line_count.saturating_sub(preview_lines.len() as u64);
                        dynamic_compact_result(
                            tool_id,
                            "ok",
                            ToolResultKind::FilePreview,
                            format!(
                                "Previewed {} lines from {} ({} bytes){}",
                                preview_lines.len(),
                                path,
                                byte_count,
                                if omitted_count > 0 {
                                    "; remainder omitted"
                                } else {
                                    ""
                                }
                            ),
                            preview_lines.clone(),
                            Some(preview_text),
                            line_count,
                            omitted_count,
                            byte_count,
                            preview_truncated || omitted_count > 0 || secret_redacted,
                            Some(format!("project:{}", path)),
                            Some(dynamic_project_file_preview_uri(path)),
                            serde_json::json!({
                                "path": path,
                                "line_count": line_count,
                                "preview_line_count": preview_lines.len(),
                                "redacted": secret_redacted,
                            }),
                        )
                    }
                    Err(e) => dynamic_error(
                        tool_id,
                        "error",
                        &format!("Read failed: {}", e),
                        "read_error",
                    ),
                }
            }
            "project.files.list" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
                if dynamic_sensitive_path(path) {
                    return dynamic_error(
                        tool_id,
                        "denied",
                        "Request denied: sensitive path",
                        "sensitive_file",
                    );
                }
                let mut entries: Vec<String> = std::fs::read_dir(path)
                    .map(|rd| {
                        rd.filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                entries.sort();
                let preview_entries = entries.iter().take(50).cloned().collect::<Vec<_>>();
                let omitted_count = entries.len().saturating_sub(preview_entries.len()) as u64;
                dynamic_compact_result(
                    tool_id,
                    "ok",
                    ToolResultKind::FileList,
                    format!("{} directory entries under {}", entries.len(), path),
                    preview_entries.clone(),
                    Some(preview_entries.join("\n")),
                    entries.len() as u64,
                    omitted_count,
                    entries.join("\n").len() as u64,
                    omitted_count > 0,
                    Some(format!("project:{}", path)),
                    Some(dynamic_project_dir_list_uri(path)),
                    serde_json::json!({ "path": path, "entries": preview_entries, "count": entries.len() }),
                )
            }
            "project.search_text" => {
                let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let mut matches = vec![];
                let mut match_count = 0u64;
                let mut scanned_bytes = 0u64;
                if let Ok(entries) = std::fs::read_dir(".") {
                    for e in entries.flatten().take(80) {
                        if let Ok(content) = std::fs::read_to_string(e.path()) {
                            scanned_bytes += content.len() as u64;
                            for (i, line) in content.lines().enumerate() {
                                if line.to_lowercase().contains(&query.to_lowercase()) {
                                    match_count += 1;
                                    if matches.len() < 12 {
                                        let (redacted, _) = dynamic_redact(line);
                                        let (snippet, _) = dynamic_cap(&redacted, 160);
                                        matches.push(serde_json::json!({"path": e.file_name().to_string_lossy(), "line": i+1, "snippet": snippet}));
                                    }
                                }
                            }
                        }
                    }
                }
                let preview_lines = matches
                    .iter()
                    .map(|entry| {
                        format!(
                            "{}:{}: {}",
                            entry
                                .get("path")
                                .and_then(|value| value.as_str())
                                .unwrap_or(""),
                            entry
                                .get("line")
                                .and_then(|value| value.as_u64())
                                .unwrap_or(0),
                            entry
                                .get("snippet")
                                .and_then(|value| value.as_str())
                                .unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>();
                let omitted_count = match_count.saturating_sub(matches.len() as u64);
                dynamic_compact_result(
                    tool_id,
                    "ok",
                    ToolResultKind::SearchHits,
                    format!("Found {} hits for {:?}", match_count, query),
                    preview_lines.clone(),
                    Some(preview_lines.join("\n")),
                    match_count,
                    omitted_count,
                    scanned_bytes,
                    omitted_count > 0,
                    Some(format!("search:{}", query)),
                    Some(dynamic_project_search_uri(query)),
                    serde_json::json!({ "query": query, "hits": matches }),
                )
            }
            "project.git.diff_summary" => {
                let out = Command::new("git").args(["diff", "--stat"]).output();
                match out {
                    Ok(o) => {
                        let text = String::from_utf8_lossy(&o.stdout).to_string();
                        let (redacted, secret_redacted) = dynamic_redact(&text);
                        let preview_lines =
                            redacted.lines().map(str::to_string).collect::<Vec<_>>();
                        dynamic_compact_result(
                            tool_id,
                            "ok",
                            ToolResultKind::GitDiffSummary,
                            if preview_lines.is_empty() {
                                "No unstaged git diff".to_string()
                            } else {
                                format!("Git diff summary has {} lines", preview_lines.len())
                            },
                            preview_lines.clone(),
                            Some(redacted),
                            preview_lines.len() as u64,
                            0,
                            text.len() as u64,
                            secret_redacted,
                            Some("git:diff-summary".into()),
                            Some("cortex://git/diff-summary".into()),
                            serde_json::json!({ "diffstat": preview_lines }),
                        )
                    }
                    Err(e) => dynamic_error(
                        tool_id,
                        "error",
                        &format!("Git diff failed: {}", e),
                        "command_error",
                    ),
                }
            }
            "cortex.provider.health" => {
                let providers = ["ollama", "groq", "cerebras", "gemini", "openrouter"];
                let preview_lines = providers
                    .iter()
                    .map(|provider| format!("{} | health=configured_metadata", provider))
                    .collect::<Vec<_>>();
                dynamic_compact_result(
                    tool_id,
                    "ok",
                    ToolResultKind::ProviderHealth,
                    format!(
                        "Provider health metadata available for {} providers",
                        providers.len()
                    ),
                    preview_lines.clone(),
                    Some(preview_lines.join("\n")),
                    providers.len() as u64,
                    0,
                    preview_lines.join("\n").len() as u64,
                    false,
                    Some("provider:health".into()),
                    Some("cortex://providers/health".into()),
                    serde_json::json!({ "providers": providers }),
                )
            }
            _ => dynamic_error(tool_id, "error", "Unknown tool", "tool_not_found"),
        }
    }

    #[cfg(test)]
    mod tests {
        use std::sync::{Mutex, OnceLock};

        use tempfile::tempdir;

        use super::*;

        const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

        fn env_lock() -> &'static Mutex<()> {
            static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
            LOCK.get_or_init(|| Mutex::new(()))
        }

        fn initialize_request() -> McpRequest {
            McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(1),
                method: "initialize".to_string(),
                params: serde_json::json!({}),
            }
        }

        fn resource_request(id: i64, method: &str, uri: Option<&str>) -> McpRequest {
            McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(id),
                method: method.to_string(),
                params: uri
                    .map(|value| serde_json::json!({ "uri": value }))
                    .unwrap_or_else(|| serde_json::json!({})),
            }
        }

        fn tool_call_request(id: i64, name: &str, arguments: Value) -> McpRequest {
            McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(id),
                method: "tools/call".to_string(),
                params: serde_json::json!({
                    "name": name,
                    "arguments": arguments,
                }),
            }
        }

        fn listed_tool_name(name: &str) -> String {
            public_tool_name(name)
        }

        fn listed_names_contain(names: &[&str], name: &str) -> bool {
            let listed_name = listed_tool_name(name);
            names.contains(&listed_name.as_str())
        }

        fn workspace_root() -> std::path::PathBuf {
            let mut dir = std::env::current_dir().unwrap();
            loop {
                if dir.join("AGENTS.md").exists() && dir.join("Cargo.toml").exists() {
                    return dir;
                }
                if !dir.pop() {
                    return std::env::current_dir().unwrap();
                }
            }
        }

        fn with_workspace_root<T>(f: impl FnOnce() -> T) -> T {
            let _guard = env_lock().lock().unwrap();
            let original = std::env::current_dir().unwrap();
            std::env::set_current_dir(workspace_root()).unwrap();
            let result = f();
            std::env::set_current_dir(original).unwrap();
            result
        }

        fn with_current_dir<T>(path: &std::path::Path, f: impl FnOnce() -> T) -> T {
            let _guard = env_lock().lock().unwrap();
            let original = std::env::current_dir().unwrap();
            std::env::set_current_dir(path).unwrap();
            let result = f();
            std::env::set_current_dir(original).unwrap();
            result
        }

        fn init_repo_executor_test_repo() -> tempfile::TempDir {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            std::process::Command::new("git")
                .current_dir(dir.path())
                .args(["init", "-q"])
                .status()
                .unwrap();
            std::process::Command::new("git")
                .current_dir(dir.path())
                .args(["add", "README.md"])
                .status()
                .unwrap();
            std::process::Command::new("git")
                .current_dir(dir.path())
                .args([
                    "-c",
                    "user.name=cortex",
                    "-c",
                    "user.email=cortex@example.com",
                    "commit",
                    "-qm",
                    "init",
                ])
                .status()
                .unwrap();
            dir
        }

        #[test]
        fn test_dynamic_tools_list_includes_compact_readonly_tools() {
            let handlers = CortexHandlers::new();
            let request = McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(10),
                method: "tools/list".to_string(),
                params: serde_json::json!({}),
            };

            let response = handlers.handle(&request);
            let result = response.result.unwrap();
            let tools = result["tools"].as_array().unwrap();

            assert!(
                tools
                    .iter()
                    .any(|tool| tool["name"] == listed_tool_name("project.git.status"))
            );
            assert!(
                tools
                    .iter()
                    .any(|tool| tool["name"] == listed_tool_name("project.files.read"))
            );
            let dynamic_tools = tools
                .iter()
                .filter(|tool| {
                    tool["name"]
                        .as_str()
                        .and_then(resolve_mcp_tool_name)
                        .is_some_and(|name| {
                            name.starts_with("project.") || name.starts_with("cortex.provider")
                        })
                })
                .collect::<Vec<_>>();
            assert!(tools.iter().all(|tool| {
                tool["name"]
                    .as_str()
                    .is_some_and(|name| !name.contains('.'))
            }));
            assert!(
                dynamic_tools
                    .iter()
                    .all(|tool| tool["outputSchema"].is_object())
            );
            assert!(dynamic_tools.iter().all(|tool| {
                tool["outputSchema"]["required"]
                    .as_array()
                    .is_some_and(|required| required.iter().any(|field| field == "summary"))
            }));
        }

        #[test]
        fn test_tools_list_includes_write_plan_dry_run_tool() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(12),
                method: "tools/list".to_string(),
                params: serde_json::json!({}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let write_plan_tool = tools
                .iter()
                .find(|tool| tool["name"] == listed_tool_name("cortex.write_plan_dry_run"))
                .unwrap();
            assert!(
                write_plan_tool["description"]
                    .as_str()
                    .unwrap()
                    .contains("Dry-run only")
            );
        }

        #[test]
        fn test_tools_list_includes_write_executor_decision_dry_run_tool() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(52),
                method: "tools/list".to_string(),
                params: serde_json::json!({}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();
            let decision_tool = tools
                .iter()
                .find(|tool| {
                    tool["name"] == listed_tool_name("cortex.write_executor_decision_dry_run")
                })
                .unwrap();
            assert!(
                decision_tool["description"]
                    .as_str()
                    .unwrap()
                    .contains("Dry-run only")
            );
            assert!(!listed_names_contain(
                &names,
                "cortex.write_executor_fixture_apply"
            ));
            assert!(!listed_names_contain(
                &names,
                "cortex.write_executor_fixture_rollback"
            ));
            assert!(!listed_names_contain(
                &names,
                "cortex.write_executor_production_check"
            ));
        }

        #[test]
        fn test_write_safety_metadata_tools_list_includes_preview_tools() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(521),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.write_fixture_executor_status"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.write_production_guard_status"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.write_approval_preview"
            ));
            assert!(listed_names_contain(&names, "cortex.write_audit_status"));
            assert!(listed_names_contain(
                &names,
                "cortex.write_recovery_preview"
            ));
            assert!(!names.contains(&"cortex.write_approval_issue"));
            assert!(!names.contains(&"cortex.write_recovery_packet"));
            assert!(!names.contains(&"cortex.write_executor_fixture_apply"));
            assert!(!names.contains(&"cortex.write_executor_fixture_rollback"));
            assert!(!names.contains(&"cortex.write_fixture_apply"));
            assert!(!names.contains(&"cortex.write_fixture_rollback"));
            assert!(!names.contains(&"cortex.write_production_guard"));
        }

        #[test]
        fn test_write_preflight_metadata_tools_list_includes_preview_tools() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(621),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.write_preflight_preview"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.write_confirmation_preview"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.write_recovery_drill_status"
            ));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
            assert!(!names.contains(&"cortex.confirm_write"));
            assert!(!names.contains(&"cortex.rollback_repo_write"));
            assert!(!names.iter().any(|name| name.contains("write_now")));
            assert!(!names.iter().any(|name| name.contains("commit")));
            assert!(!names.iter().any(|name| name.contains("save")));
        }

        #[test]
        fn test_execute_real_status_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(681),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(&names, "cortex.execute_real_status"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
            assert!(!names.contains(&"cortex.confirm_write"));
            assert!(!names.contains(&"cortex.rollback_repo_write"));
        }

        #[test]
        fn test_approval_issuer_status_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(682),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.approval_issuer_status"
            ));
            assert!(!names.contains(&"cortex.issue_production_approval"));
            assert!(!names.contains(&"cortex.sign_approval"));
            assert!(!names.contains(&"cortex.verify_and_execute"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_signing_policy_status_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(683),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(&names, "cortex.signing_policy_status"));
            assert!(!names.contains(&"cortex.issue_production_approval"));
            assert!(!names.contains(&"cortex.sign_approval"));
            assert!(!names.contains(&"cortex.verify_and_execute"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_recovery_boundary_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(6831),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.recovery_snapshot_status"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.recovery_restore_validation"
            ));
            assert!(!names.contains(&"cortex.capture_repo_snapshot"));
            assert!(!names.contains(&"cortex.restore_repo_snapshot"));
            assert!(!names.contains(&"cortex.rollback_repo_write"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_production_audit_boundary_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(6832),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.production_audit_ledger_status"
            ));
            assert!(!names.contains(&"cortex.write_production_audit_event"));
            assert!(!names.contains(&"cortex.export_production_audit_ledger"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_patch_application_boundary_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(6833),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.patch_application_status"
            ));
            assert!(!names.contains(&"cortex.apply_reviewed_patch"));
            assert!(!names.contains(&"cortex.write_patch_set"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_write_readiness_boundary_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(6834),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.write_readiness_decision"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.write_readiness_freeze_status"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.architecture_next_status"
            ));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
            assert!(!names.contains(&"cortex.confirm_write"));
        }

        #[test]
        fn test_approval_validation_chain_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(684),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.approval_validation_chain"
            ));
            assert!(!names.contains(&"cortex.issue_production_approval"));
            assert!(!names.contains(&"cortex.sign_approval"));
            assert!(!names.contains(&"cortex.verify_and_execute"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_validation_chain_status_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(685),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.validation_chain_status"
            ));
            assert!(!names.contains(&"cortex.run_validation_for_write"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_explicit_enablement_status_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(686),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(
                &names,
                "cortex.explicit_enablement_status"
            ));
            assert!(!names.contains(&"cortex.enable_writes"));
            assert!(!names.contains(&"cortex.enable_execute_real"));
            assert!(!names.contains(&"cortex.authorize_repo_root_execution"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
        }

        #[test]
        fn test_repo_executor_boundary_tools_list_is_metadata_only() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&McpRequest {
                jsonrpc: "2.0".to_string(),
                id: serde_json::json!(701),
                method: "tools/list".to_string(),
                params: serde_json::json!({"include_hidden": true}),
            });

            let tools = response.result.unwrap()["tools"]
                .as_array()
                .unwrap()
                .clone();
            let names = tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .collect::<Vec<_>>();

            assert!(listed_names_contain(&names, "cortex.repo_executor_status"));
            assert!(listed_names_contain(
                &names,
                "cortex.repo_executor_preflight_preview"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.repo_executor_approval_preview"
            ));
            assert!(listed_names_contain(
                &names,
                "cortex.repo_executor_recovery_requirements"
            ));
            assert!(listed_names_contain(&names, "cortex.execute_real_status"));
            assert!(!names.contains(&"cortex.repo_executor_attempt"));
            assert!(!names.contains(&"cortex.execute_real"));
            assert!(!names.contains(&"cortex.repo_write_execute"));
            assert!(!names.contains(&"cortex.apply_repo_patch"));
            assert!(!names.contains(&"cortex.confirm_write"));
            assert!(!names.contains(&"cortex.rollback_repo_write"));
            assert!(
                !names
                    .iter()
                    .any(|name| name.contains("repo_executor_apply"))
            );
        }

        #[test]
        fn test_repo_executor_boundary_status_returns_design_gated_metadata() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                702,
                "cortex.repo_executor_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_root_mutation_allowed"], false);
            assert_eq!(payload["status"]["design"]["design_status"], "ready");
            assert_eq!(payload["status"]["design"]["status"], "disabled_by_default");
            assert_eq!(payload["status"]["capabilities"]["mcp_metadata_only"], true);
        }

        #[test]
        fn test_execute_real_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                703,
                "cortex.execute_real_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["execute_real_status"], "disabled");
            assert_eq!(payload["execute_real_available"], false);
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_root_mutation_allowed"], false);
            assert_eq!(payload["write_tools_enabled"], false);
            assert_eq!(payload["primary_reason"], "repo_root_executor_design_gated");
            assert_eq!(payload["no_action_control"], true);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(payload["status"]["execute_real_status"], "disabled");
            assert_eq!(
                payload["structuredContent"]["execute_real_status"],
                "disabled"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
        }

        #[test]
        fn test_tools_call_accepts_safe_alias_for_advertised_tool() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7031,
                &listed_tool_name("cortex.write_plan_dry_run"),
                serde_json::json!({
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "safe alias dry run"
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["execution_enabled"], false);
            assert_eq!(payload["write_tools_enabled"], false);
        }

        #[test]
        fn test_tools_call_accepts_safe_alias_for_dynamic_tool() {
            with_workspace_root(|| {
                let handlers = CortexHandlers::new();
                let response = handlers.handle(&tool_call_request(
                    7032,
                    &listed_tool_name("project.git.status"),
                    serde_json::json!({}),
                ));

                assert!(response.error.is_none());
                let payload = response.result.unwrap();
                assert_eq!(payload["structuredContent"]["kind"], "git_status");
            });
        }

        #[test]
        fn test_approval_issuer_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                704,
                "cortex.approval_issuer_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["approval_issuer_status"], "draft_only");
            assert_eq!(payload["approval_issuer_available"], false);
            assert_eq!(payload["production_token_issuance_available"], false);
            assert_eq!(payload["primary_blocker"], "production_issuer_not_enabled");
            assert_eq!(payload["no_token_issued"], true);
            assert_eq!(payload["no_signature_created"], true);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(payload["status"]["approval_issuer_status"], "draft_only");
            assert_eq!(
                payload["structuredContent"]["approval_issuer_status"],
                "draft_only"
            );
            assert!(blocker_values.contains(&"signing_key_not_configured"));
        }

        #[test]
        fn test_signing_policy_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                705,
                "cortex.signing_policy_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["signing_policy_status"], "modeled_not_configured");
            assert_eq!(payload["signing_available"], false);
            assert_eq!(payload["signature_required"], true);
            assert_eq!(payload["key_source_required"], true);
            assert_eq!(payload["operator_identity_required"], true);
            assert_eq!(payload["timestamp_required"], true);
            assert_eq!(payload["proof_binding_required"], true);
            assert_eq!(payload["production_signature_available"], false);
            assert_eq!(payload["private_key_material_configured"], false);
            assert_eq!(payload["key_files_read"], false);
            assert_eq!(payload["primary_blocker"], "signing_key_not_configured");
            assert_eq!(payload["no_signature_created"], true);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(
                payload["status"]["signing_policy_status"],
                "modeled_not_configured"
            );
            assert_eq!(
                payload["structuredContent"]["signing_policy_status"],
                "modeled_not_configured"
            );
            assert!(blocker_values.contains(&"signature_verification_rules_missing"));
            assert!(payload["status"].get("key_id").is_none());
            assert!(payload["status"].get("fingerprint").is_none());
            assert!(payload["status"].get("signature").is_none());
        }

        #[test]
        fn test_recovery_snapshot_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7051,
                "cortex.recovery_snapshot_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let snapshot_types = payload["required_snapshot_types"].as_array().unwrap();
            let snapshot_type_values = snapshot_types
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["recovery_snapshot_status"], "modeled_not_enabled");
            assert_eq!(payload["snapshot_capture_available"], false);
            assert_eq!(payload["restore_available"], false);
            assert_eq!(payload["repo_root_snapshot_allowed"], false);
            assert_eq!(payload["primary_blocker"], "snapshot_capture_not_enabled");
            assert_eq!(payload["no_snapshot_captured"], true);
            assert_eq!(payload["target_files_copied"], false);
            assert_eq!(payload["repo_mutation_detected"], false);
            assert_eq!(payload["no_restore_performed"], true);
            assert_eq!(
                payload["status"]["recovery_snapshot_status"],
                "modeled_not_enabled"
            );
            assert_eq!(
                payload["structuredContent"]["recovery_snapshot_status"],
                "modeled_not_enabled"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(snapshot_type_values.contains(&"clean_tree_reference"));
            assert!(snapshot_type_values.contains(&"audit_checkpoint"));
        }

        #[test]
        fn test_recovery_restore_validation_returns_metadata_only_boundary() {
            let repo = init_repo_executor_test_repo();
            let handlers = CortexHandlers::new();
            let preflight = build_repo_executor_preflight(
                repo.path(),
                &build_dry_run_write_plan(
                    repo.path(),
                    WritePlanRequest {
                        requested_by: "test.mcp_recovery_restore_validation".to_string(),
                        operation_kind: WritePlanOperationKind::Replace,
                        target_path_display: "README.md".to_string(),
                        summary: "mcp recovery restore validation".to_string(),
                        proposed_text: Some("hello from mcp recovery validation\n".to_string()),
                        max_preview_lines: DEFAULT_DIFF_PREVIEW_MAX_LINES,
                        dirty_tree_policy_status: detect_repo_executor_dirty_tree_status(
                            repo.path(),
                        ),
                    },
                ),
                RepoExecutorOperation::ReplaceFile,
            );
            let recovery_plan = build_repo_executor_recovery_plan(&preflight);
            let snapshot_status = build_recovery_snapshot_state();

            let response = handlers.handle(&tool_call_request(
                7052,
                "cortex.recovery_restore_validation",
                serde_json::json!({
                    "preflight_json": serde_json::to_string(&preflight).unwrap(),
                    "recovery_plan_json": serde_json::to_string(&recovery_plan).unwrap(),
                    "snapshot_status_json": serde_json::to_string(&snapshot_status).unwrap(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(
                payload["recovery_restore_validation_status"],
                "blocked_by_design"
            );
            assert_eq!(payload["recovery_status"], "required_not_enabled");
            assert_eq!(payload["recovery_snapshot_status"], "modeled_not_enabled");
            assert_eq!(payload["snapshot_capture_available"], false);
            assert_eq!(payload["restore_available"], false);
            assert_eq!(payload["repo_root_snapshot_allowed"], false);
            assert_eq!(payload["recovery_plan_ready"], false);
            assert_eq!(payload["restore_allowed"], false);
            assert_eq!(payload["no_restore_performed"], true);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(
                payload["status"]["recovery_restore_validation_status"],
                "blocked_by_design"
            );
            assert_eq!(
                payload["structuredContent"]["recovery_restore_validation_status"],
                "blocked_by_design"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
        }

        #[test]
        fn test_production_audit_ledger_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7053,
                "cortex.production_audit_ledger_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let event_kinds = payload["required_event_kinds"].as_array().unwrap();
            let event_kind_values = event_kinds
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(
                payload["production_audit_ledger_status"],
                "modeled_not_enabled"
            );
            assert_eq!(payload["production_audit_write_available"], false);
            assert_eq!(payload["tamper_evidence_required"], true);
            assert_eq!(payload["append_only_required"], true);
            assert_eq!(payload["external_export_required"], true);
            assert_eq!(payload["primary_blocker"], "write_path_not_enabled");
            assert_eq!(payload["no_production_audit_written"], true);
            assert_eq!(payload["existing_audit_paths_are_non_production"], true);
            assert_eq!(payload["repo_mutation_detected"], false);
            assert_eq!(
                payload["status"]["production_audit_ledger_status"],
                "modeled_not_enabled"
            );
            assert_eq!(
                payload["structuredContent"]["production_audit_ledger_status"],
                "modeled_not_enabled"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(event_kind_values.contains(&"preflight"));
            assert!(event_kind_values.contains(&"execution_denied"));
            assert!(payload["status"].get("audit_event_id").is_none());
            assert!(payload["status"].get("ledger_path").is_none());
            assert!(payload["status"].get("export_path").is_none());
        }

        #[test]
        fn test_patch_application_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7054,
                "cortex.patch_application_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let formats = payload["supported_patch_formats"].as_array().unwrap();
            let format_values = formats
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let checks = payload["required_checks"].as_array().unwrap();
            let check_values = checks
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["patch_application_status"], "design_only");
            assert_eq!(payload["apply_available"], false);
            assert_eq!(payload["no_patch_applied"], true);
            assert_eq!(payload["primary_blocker"], "apply_not_enabled");
            assert_eq!(payload["repo_mutation_detected"], false);
            assert_eq!(payload["status"]["patch_application_status"], "design_only");
            assert_eq!(
                payload["structuredContent"]["patch_application_status"],
                "design_only"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(format_values.contains(&"unified_diff"));
            assert!(format_values.contains(&"structured_file_ops"));
            assert!(check_values.contains(&"path_policy"));
            assert!(check_values.contains(&"audit_ledger_available"));
            assert!(payload["status"].get("apply_result").is_none());
            assert!(payload["status"].get("patch_path").is_none());
            assert!(payload["status"].get("target_path").is_none());
        }

        #[test]
        fn test_write_readiness_decision_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let request = tool_call_request(
                7055,
                "cortex.write_readiness_decision",
                serde_json::json!({}),
            );
            let proof_health = serde_json::json!({
                "status": "pass",
                "write_tools_enabled": false,
                "mcp_executable_write_tools": false,
                "approval_validation_status": "blocked_by_design",
            });
            let response = handlers
                .handle_cortex_write_readiness_decision_with_proof_health(&request, &proof_health);

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["remaining_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["write_readiness_status"], "not_ready");
            assert_eq!(payload["enablement_allowed"], false);
            assert_eq!(payload["execute_real_status"], "disabled");
            assert_eq!(payload["repo_executor_design_status"], "ready");
            assert_eq!(payload["repo_executor_gate_status"], "disabled_by_default");
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_root_mutation_allowed"], false);
            assert_eq!(payload["approval_issuer_status"], "draft_only");
            assert_eq!(payload["signing_policy_status"], "modeled_not_configured");
            assert_eq!(payload["validation_chain_status"], "blocked_by_design");
            assert_eq!(payload["explicit_enablement_status"], "missing");
            assert_eq!(payload["execute_real_allowed"], false);
            assert_eq!(payload["repo_root_execution_allowed"], false);
            assert_eq!(payload["recovery_snapshot_status"], "modeled_not_enabled");
            assert_eq!(
                payload["production_audit_ledger_status"],
                "modeled_not_enabled"
            );
            assert_eq!(payload["patch_application_status"], "design_only");
            assert_eq!(payload["proof_health_status"], "pass");
            assert_eq!(payload["proof_health_write_tools_enabled"], false);
            assert_eq!(payload["proof_health_mcp_executable_write_tools"], false);
            assert_eq!(
                payload["next_required_human_decision"],
                "approve_next_architecture_batch_or_stop"
            );
            assert_eq!(payload["status"]["write_readiness_status"], "not_ready");
            assert_eq!(payload["status"]["explicit_enablement_status"], "missing");
            assert_eq!(
                payload["structuredContent"]["write_readiness_status"],
                "not_ready"
            );
            assert_eq!(
                payload["structuredContent"]["explicit_enablement_status"],
                "missing"
            );
            assert!(blocker_values.contains(&"patch_application_design_only"));
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(!blocker_values.contains(&"proof_health_unavailable"));
            assert!(payload["status"].get("approval_token").is_none());
            assert!(payload["status"].get("signature").is_none());
            assert!(payload["status"].get("apply_result").is_none());
        }

        #[test]
        fn test_write_readiness_freeze_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let request = tool_call_request(
                7056,
                "cortex.write_readiness_freeze_status",
                serde_json::json!({}),
            );
            let proof_health = serde_json::json!({
                "status": "pass",
                "write_tools_enabled": false,
                "mcp_executable_write_tools": false,
                "approval_validation_status": "blocked_by_design",
            });
            let response = handlers.handle_cortex_write_readiness_freeze_status_with_proof_health(
                &request,
                &proof_health,
            );

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let decision_options = payload["human_decision_options"].as_array().unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["write_readiness_status"], "not_ready");
            assert_eq!(payload["enablement_allowed"], false);
            assert_eq!(payload["execute_real_disabled"], true);
            assert_eq!(payload["repo_root_execution_disabled"], true);
            assert_eq!(payload["approval_issuer_draft_only"], true);
            assert_eq!(payload["signing_policy_not_configured"], true);
            assert_eq!(payload["validation_chain_blocked_by_design"], true);
            assert_eq!(payload["recovery_snapshot_not_enabled"], true);
            assert_eq!(payload["production_audit_ledger_not_enabled"], true);
            assert_eq!(payload["patch_application_design_only"], true);
            assert_eq!(payload["explicit_enablement_missing"], true);
            assert_eq!(payload["final_write_decision_required"], true);
            assert_eq!(payload["future_enablement_requires_new_approval"], true);
            assert_eq!(payload["proof_health_status"], "pass");
            assert_eq!(payload["proof_health_write_tools_enabled"], false);
            assert_eq!(payload["proof_health_mcp_executable_write_tools"], false);
            assert_eq!(
                payload["recommended_next_decision"],
                "stop_or_authorize_future_enablement_design"
            );
            assert_eq!(decision_options.len(), 2);
            assert_eq!(decision_options[0]["decision"], "stop");
            assert_eq!(
                decision_options[1]["decision"],
                "proceed_to_future_enablement_design"
            );
            assert_eq!(payload["status"]["write_readiness_status"], "not_ready");
            assert_eq!(
                payload["structuredContent"]["write_readiness_status"],
                "not_ready"
            );
            assert!(blocker_values.contains(&"patch_application_design_only"));
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(!blocker_values.contains(&"proof_health_unavailable"));
            assert!(payload["status"].get("approval_token").is_none());
            assert!(payload["status"].get("signature").is_none());
            assert!(payload["status"].get("apply_result").is_none());
        }

        #[test]
        fn test_architecture_next_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let request = tool_call_request(
                7057,
                "cortex.architecture_next_status",
                serde_json::json!({}),
            );
            let proof_health = serde_json::json!({
                "status": "pass",
                "write_tools_enabled": false,
                "mcp_executable_write_tools": false,
            });
            let response = handlers
                .handle_cortex_architecture_next_status_with_proof_health(&request, &proof_health);

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let safe_items = payload["next_safe_work_items"].as_array().unwrap();
            let blocked_items = payload["blocked_irreversible_work_items"]
                .as_array()
                .unwrap();
            let labels = safe_items
                .iter()
                .filter_map(|item| item["label"].as_str())
                .collect::<Vec<_>>();
            let blocked_labels = blocked_items
                .iter()
                .filter_map(|item| item["label"].as_str())
                .collect::<Vec<_>>();

            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(
                payload["architecture_next_status"],
                "ready_for_continuous_architecture_work"
            );
            assert_eq!(payload["continuous_architecture_work_allowed"], true);
            assert_eq!(payload["irreversible_actions_blocked"], true);
            assert_eq!(payload["release_actions_blocked"], true);
            assert_eq!(payload["live_provider_actions_blocked"], true);
            assert_eq!(payload["production_write_actions_blocked"], true);
            assert_eq!(payload["proof_health_status"], "pass");
            assert_eq!(payload["write_readiness_status"], "not_ready");
            assert_eq!(payload["write_readiness_freeze_status"], "frozen");
            assert_eq!(
                payload["structuredContent"]["architecture_next_status"],
                "ready_for_continuous_architecture_work"
            );
            assert!(labels.contains(&"Refresh frozen-state docs"));
            assert!(labels.contains(&"Extend metadata-only MCP visibility"));
            assert!(blocked_labels.contains(&"Enable production writes"));
            assert!(blocked_labels.contains(&"Expose write-capable MCP tools"));
            assert!(payload["status"].get("approval_token").is_none());
            assert!(payload["status"].get("apply_result").is_none());
        }

        #[test]
        fn test_approval_validation_chain_returns_metadata_only_boundary() {
            let repo = init_repo_executor_test_repo();
            let handlers = CortexHandlers::new();
            let preflight = build_repo_executor_preflight(
                repo.path(),
                &build_dry_run_write_plan(
                    repo.path(),
                    WritePlanRequest {
                        requested_by: "test.mcp_approval_validation".to_string(),
                        operation_kind: WritePlanOperationKind::Replace,
                        target_path_display: "README.md".to_string(),
                        summary: "mcp approval validation".to_string(),
                        proposed_text: Some("hello from mcp approval validation\n".to_string()),
                        max_preview_lines: DEFAULT_DIFF_PREVIEW_MAX_LINES,
                        dirty_tree_policy_status: detect_repo_executor_dirty_tree_status(
                            repo.path(),
                        ),
                    },
                ),
                RepoExecutorOperation::ReplaceFile,
            );
            let ceremony =
                cortex_core::write_operator_approval::build_operator_approval_ceremony(&preflight);
            let issuer = build_approval_issuer_state();
            let signing = build_signing_policy_state();
            let recovery = build_repo_executor_recovery_plan(&preflight);
            let proof_health = serde_json::json!({
                "execute_real_status": "disabled",
                "mcp_execute_real_metadata_only": true,
            });

            let response = handlers.handle(&tool_call_request(
                706,
                "cortex.approval_validation_chain",
                serde_json::json!({
                    "preflight_json": serde_json::to_string(&preflight).unwrap(),
                    "ceremony_json": serde_json::to_string(&ceremony).unwrap(),
                    "issuer_json": serde_json::to_string(&issuer).unwrap(),
                    "signing_json": serde_json::to_string(&signing).unwrap(),
                    "recovery_json": serde_json::to_string(&recovery).unwrap(),
                    "proof_health_json": serde_json::to_string(&proof_health).unwrap(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["validation_status"], "blocked_by_design");
            assert_eq!(payload["token_valid"], false);
            assert_eq!(payload["signature_valid"], false);
            assert_eq!(payload["production_execution_allowed"], false);
            assert_eq!(payload["no_token_issued"], true);
            assert_eq!(payload["no_signature_created"], true);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(payload["status"]["validation_status"], "blocked_by_design");
            assert_eq!(
                payload["structuredContent"]["validation_status"],
                "blocked_by_design"
            );
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
        }

        #[test]
        fn test_validation_chain_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7061,
                "cortex.validation_chain_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let checks = payload["required_checks"].as_array().unwrap();
            let check_values = checks
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["validation_chain_status"], "blocked_by_design");
            assert_eq!(payload["validation_passed"], false);
            assert_eq!(payload["repo_mutation_detected"], false);
            assert_eq!(payload["no_write_performed"], true);
            assert_eq!(
                payload["status"]["validation_chain_status"],
                "blocked_by_design"
            );
            assert_eq!(
                payload["structuredContent"]["validation_chain_status"],
                "blocked_by_design"
            );
            assert!(check_values.contains(&"clean_worktree"));
            assert!(check_values.contains(&"dry_run_plan_matches_patch"));
            assert!(blocker_values.contains(&"validation_execution_blocked_by_design"));
            assert!(blocker_values.contains(&"approval_token_missing"));
        }

        #[test]
        fn test_explicit_enablement_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();
            let response = handlers.handle(&tool_call_request(
                7062,
                "cortex.explicit_enablement_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let prerequisites = payload["required_prerequisites"].as_array().unwrap();
            let prerequisite_values = prerequisites
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            let blockers = payload["required_blockers"].as_array().unwrap();
            let blocker_values = blockers
                .iter()
                .filter_map(|item| item.as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["explicit_enablement_status"], "missing");
            assert_eq!(payload["enablement_allowed"], false);
            assert_eq!(payload["execute_real_allowed"], false);
            assert_eq!(payload["repo_root_execution_allowed"], false);
            assert_eq!(payload["execute_real_status"], "disabled");
            assert_eq!(payload["repo_executor_design_status"], "ready");
            assert_eq!(payload["repo_executor_gate_status"], "disabled_by_default");
            assert_eq!(payload["approval_issuer_status"], "draft_only");
            assert_eq!(payload["signing_policy_status"], "modeled_not_configured");
            assert_eq!(payload["validation_chain_status"], "blocked_by_design");
            assert_eq!(payload["recovery_snapshot_status"], "modeled_not_enabled");
            assert_eq!(
                payload["production_audit_ledger_status"],
                "modeled_not_enabled"
            );
            assert_eq!(payload["patch_application_status"], "design_only");
            assert_eq!(payload["status"]["explicit_enablement_status"], "missing");
            assert_eq!(
                payload["structuredContent"]["explicit_enablement_status"],
                "missing"
            );
            assert!(prerequisite_values.contains(&"execute_real_available"));
            assert!(prerequisite_values.contains(&"human_enablement_approval_recorded"));
            assert!(blocker_values.contains(&"explicit_enablement_missing"));
            assert!(blocker_values.contains(&"validation_chain_still_blocked"));
        }

        #[test]
        fn test_repo_executor_boundary_preflight_preview_returns_blocked_design() {
            let repo = init_repo_executor_test_repo();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                703,
                "cortex.repo_executor_preflight_preview",
                serde_json::json!({
                    "project_root": repo.path().to_string_lossy(),
                    "target": "README.md",
                    "operation": "replace_file",
                    "proposed_text": "hello from repo executor\n",
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_root_mutation_allowed"], false);
            assert_eq!(payload["production_execution_enabled"], false);
            assert_eq!(payload["preflight"]["status"], "blocked");
            assert_eq!(
                payload["preflight"]["preflight_status"],
                "blocked_by_design"
            );
            assert_eq!(payload["preflight"]["target_tracked_status"], "tracked");
            assert_eq!(payload["preflight"]["repo_root_mutation_allowed"], false);
        }

        #[test]
        fn test_repo_executor_boundary_approval_preview_returns_modeled_only_gate() {
            let repo = init_repo_executor_test_repo();
            let handlers = CortexHandlers::new();
            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                repo.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.repo_executor_boundary".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "repo executor boundary approval preview".to_string(),
                    proposed_text: Some("repo executor candidate\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_repo_executor::detect_repo_executor_dirty_tree_status(
                            repo.path(),
                        ),
                },
            );
            let preflight = cortex_core::write_repo_executor::build_repo_executor_preflight(
                repo.path(),
                &plan,
                cortex_core::write_repo_executor::RepoExecutorOperation::ReplaceFile,
            );
            let approval = cortex_core::write_repo_executor::RepoExecutorApprovalArtifact {
                approval_id: Some("repo-root-approval".to_string()),
                scope: cortex_core::write_repo_executor::RepoExecutorApprovalScope::RepoRoot,
                approved: true,
                product_gate_present: true,
                note: Some("fake repo-root approval".to_string()),
            };

            let response = handlers.handle(&tool_call_request(
                704,
                "cortex.repo_executor_approval_preview",
                serde_json::json!({
                    "preflight_json": serde_json::to_string(&preflight).unwrap(),
                    "approval_json": serde_json::to_string(&approval).unwrap(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["approval"]["blockers"].as_array().unwrap();
            let codes = blockers
                .iter()
                .filter_map(|item| item["code"].as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_execution_allowed"], false);
            assert_eq!(payload["approval"]["approval_status"], "modeled");
            assert_eq!(payload["approval"]["repo_execution_allowed"], false);
            assert!(codes.contains(&"repo_root_executor_not_enabled"));
        }

        #[test]
        fn test_repo_executor_boundary_recovery_requirements_remain_metadata_only() {
            let repo = init_repo_executor_test_repo();
            let handlers = CortexHandlers::new();
            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                repo.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.repo_executor_boundary.recovery".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "repo executor boundary recovery preview".to_string(),
                    proposed_text: Some("repo executor candidate\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_repo_executor::detect_repo_executor_dirty_tree_status(
                            repo.path(),
                        ),
                },
            );
            let preflight = cortex_core::write_repo_executor::build_repo_executor_preflight(
                repo.path(),
                &plan,
                cortex_core::write_repo_executor::RepoExecutorOperation::ReplaceFile,
            );

            let response = handlers.handle(&tool_call_request(
                705,
                "cortex.repo_executor_recovery_requirements",
                serde_json::json!({
                    "preflight_json": serde_json::to_string(&preflight).unwrap(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["repo_root_execution_enabled"], false);
            assert_eq!(payload["repo_root_mutation_allowed"], false);
            assert_eq!(
                payload["recovery"]["recovery_status"],
                "required_not_enabled"
            );
            assert_eq!(payload["recovery"]["recovery_ready"], false);
            assert_eq!(payload["recovery"]["creates_file_snapshots"], false);
            assert_eq!(payload["recovery"]["reads_secret_files"], false);
        }

        #[test]
        fn test_write_executor_decision_dry_run_returns_non_executable_boundary() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                53,
                "cortex.write_executor_decision_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview executor boundary",
                    "proposed_text": "hello from executor\n",
                    "mode": "fixture_only"
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["execution_enabled"], false);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["executor_mode"], "fixture_only");
            assert_eq!(payload["executor_state"], "planned");
            assert_eq!(payload["fixture_execution_enabled"], true);
            assert_eq!(payload["production_execution_enabled"], false);
            assert_eq!(payload["repo_mutation_allowed"], false);
            assert_eq!(payload["decision"]["mode"], "fixture_only");
            assert_eq!(payload["decision"]["state"], "planned");
            assert_eq!(
                payload["plan"]["requested_by"],
                "mcp.cortex.write_executor_decision_dry_run"
            );
        }

        #[test]
        fn test_write_executor_decision_dry_run_reports_production_guard() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                54,
                "cortex.write_executor_decision_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview production guard",
                    "proposed_text": "hello from executor\n",
                    "mode": "production_check"
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["decision"]["blockers"].as_array().unwrap();
            let codes = blockers
                .iter()
                .filter_map(|item| item["code"].as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["production_execution_enabled"], false);
            assert_eq!(payload["decision"]["state"], "blocked");
            assert!(codes.contains(&"production_executor_not_implemented"));
            assert!(codes.contains(&"write_tools_disabled"));
        }

        #[test]
        fn test_write_fixture_executor_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                541,
                "cortex.write_fixture_executor_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["cli_apply_available"], true);
            assert_eq!(payload["cli_rollback_available"], true);
            assert_eq!(payload["temp_fixture_root_only"], true);
            assert_eq!(payload["repo_root_write_allowed"], false);
            assert_eq!(payload["production_execution_allowed"], false);
            assert_eq!(payload["status"]["repo_root_write_allowed"], false);
        }

        #[test]
        fn test_write_production_guard_status_returns_metadata_only_boundary() {
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                542,
                "cortex.write_production_guard_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let blockers = payload["blockers"].as_array().unwrap();
            let codes = blockers
                .iter()
                .filter_map(|item| item["code"].as_str())
                .collect::<Vec<_>>();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_execute_real_available"], false);
            assert_eq!(payload["repo_root_write_allowed"], false);
            assert_eq!(payload["production_executor_status"], "not_implemented");
            assert_eq!(payload["production_attempt_result"], "blocked");
            assert!(codes.contains(&"production_executor_not_implemented"));
        }

        #[test]
        fn test_write_safety_metadata_approval_preview_returns_fixture_only_boundary() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();
            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                dir.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.write_approval_preview".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "preview approval boundary".to_string(),
                    proposed_text: Some("hello from approval preview\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_plan::WritePlanDirtyTreePolicyStatus::Clean,
                },
            );
            let decision = cortex_core::write_executor::build_write_execution_decision(
                &plan,
                cortex_core::write_executor::WriteExecutorMode::FixtureOnly,
            );

            let response = handlers.handle(&tool_call_request(
                522,
                "cortex.write_approval_preview",
                serde_json::json!({
                    "decision_json": serde_json::to_string(&decision).unwrap(),
                    "scope": "fixture_only",
                    "ttl_seconds": 300,
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_allowed"], false);
            assert_eq!(payload["production_approval_available"], false);
            assert_eq!(payload["fixture_only"], true);
            assert_eq!(payload["decision"]["issued"], true);
            assert_eq!(payload["decision"]["token"]["fixture_only"], true);
        }

        #[test]
        fn test_write_safety_metadata_audit_status_returns_non_executable_summary() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            db.insert_write_audit_event(&cortex_storage::db::WriteAuditEventRecord {
                event_id: "audit-1".to_string(),
                plan_id: "plan-1".to_string(),
                execution_id: Some("execution-1".to_string()),
                approval_token_id: None,
                event_kind: "fixture_apply".to_string(),
                event_scope: "fixture".to_string(),
                redacted_summary: "fixture-only apply metadata recorded".to_string(),
                detail_hash: hash_input("audit-1"),
                repo_context_hash: Some(hash_input("repo-context-1")),
                production_allowed: false,
                fixture_only: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
            drop(db);

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&tool_call_request(
                523,
                "cortex.write_audit_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_event_insert_available"], false);
            assert_eq!(payload["summary"]["total_events"], 1);
            assert_eq!(payload["summary"]["fixture_event_count"], 1);
        }

        #[test]
        fn test_write_safety_metadata_recovery_preview_returns_production_unsupported_packet() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let fixture_root = tempdir().unwrap();
            let handlers = CortexHandlers::new();
            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                dir.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.write_recovery_preview".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "preview recovery boundary".to_string(),
                    proposed_text: Some("hello from recovery preview\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_plan::WritePlanDirtyTreePolicyStatus::Clean,
                },
            );
            let execution = cortex_core::write_executor::execute_write_plan_in_fixture(
                &plan,
                fixture_root.path(),
            );

            let response = handlers.handle(&tool_call_request(
                524,
                "cortex.write_recovery_preview",
                serde_json::json!({
                    "execution_json": serde_json::to_string(&execution).unwrap(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_recovery_supported"], false);
            assert_eq!(payload["packet"]["repo_mutation_detected"], false);
            assert_eq!(payload["packet"]["production_recovery_supported"], false);
        }

        #[test]
        fn test_write_preflight_metadata_preview_returns_non_executable_boundary() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let fixture_root = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            db.insert_write_audit_event(&cortex_storage::db::WriteAuditEventRecord {
                event_id: "audit-preflight-1".to_string(),
                plan_id: "plan-preflight-1".to_string(),
                execution_id: Some("execution-preflight-1".to_string()),
                approval_token_id: None,
                event_kind: "fixture_apply".to_string(),
                event_scope: "fixture".to_string(),
                redacted_summary: "fixture-only apply metadata recorded".to_string(),
                detail_hash: hash_input("audit-preflight-1"),
                repo_context_hash: Some(hash_input("repo-context-preflight-1")),
                production_allowed: false,
                fixture_only: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
            drop(db);

            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                dir.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.write_preflight_preview".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "preview preflight boundary".to_string(),
                    proposed_text: Some("hello from preflight preview\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_plan::WritePlanDirtyTreePolicyStatus::Clean,
                },
            );
            let decision = cortex_core::write_executor::build_write_execution_decision(
                &plan,
                cortex_core::write_executor::WriteExecutorMode::FixtureOnly,
            );
            let approval = cortex_core::write_approval::issue_write_approval_token(
                &decision,
                cortex_core::write_approval::WriteApprovalIssueRequest::from_decision(
                    &decision,
                    cortex_core::write_approval::WriteApprovalScope::FixtureOnly,
                    300,
                    cortex_core::write_approval::WriteApprovalIssuerMode::FixtureOnly,
                    "test.mcp.write_preflight_preview",
                ),
            );
            let execution = cortex_core::write_executor::execute_write_plan_in_fixture(
                &plan,
                fixture_root.path(),
            );
            let recovery =
                cortex_core::write_recovery::build_write_recovery_packet(&execution).unwrap();
            let handlers = CortexHandlers::with_db_path(db_path);

            let response = handlers.handle(&tool_call_request(
                622,
                "cortex.write_preflight_preview",
                serde_json::json!({
                    "plan_json": serde_json::to_string(&plan).unwrap(),
                    "approval_json": serde_json::to_string(&approval).unwrap(),
                    "recovery_json": serde_json::to_string(&recovery).unwrap(),
                    "fixture_root": fixture_root.path().to_string_lossy(),
                    "repo_root": dir.path().to_string_lossy(),
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_execution_allowed"], false);
            assert_eq!(payload["repo_mutation_allowed"], false);
            assert_eq!(payload["preflight"]["fixture_available"], true);
            assert_eq!(payload["preflight"]["production_execution_allowed"], false);
            assert_eq!(payload["preflight"]["repo_mutation_allowed"], false);
        }

        #[test]
        fn test_write_preflight_metadata_confirmation_preview_stays_fixture_only() {
            let repo_root = tempdir().unwrap();
            let fixture_root = tempdir().unwrap();
            std::fs::write(repo_root.path().join("README.md"), "hello\n").unwrap();
            let plan = cortex_core::write_plan::build_dry_run_write_plan(
                repo_root.path(),
                cortex_core::write_plan::WritePlanRequest {
                    requested_by: "test.mcp.write_confirmation_preview".to_string(),
                    operation_kind: cortex_core::write_plan::WritePlanOperationKind::Replace,
                    target_path_display: "README.md".to_string(),
                    summary: "preview confirmation boundary".to_string(),
                    proposed_text: Some("hello from confirmation preview\n".to_string()),
                    max_preview_lines: 12,
                    dirty_tree_policy_status:
                        cortex_core::write_plan::WritePlanDirtyTreePolicyStatus::Clean,
                },
            );
            let mut preflight_request =
                cortex_core::write_preflight::WritePreflightRequest::from_plan(
                    &plan,
                    Some(fixture_root.path()),
                );
            preflight_request.decision_id = Some("decision-1".to_string());
            preflight_request.approval_token_id = Some("approval-1".to_string());
            preflight_request.audit_summary_id = Some("audit-1".to_string());
            preflight_request.recovery_packet_id = Some("recovery-1".to_string());
            let preflight =
                cortex_core::write_preflight::build_write_preflight_decision(&preflight_request);
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                623,
                "cortex.write_confirmation_preview",
                serde_json::json!({
                    "preflight_json": serde_json::to_string(&preflight).unwrap(),
                    "phrase": cortex_core::write_confirmation::WRITE_CONFIRMATION_FIXTURE_DRILL_PHRASE,
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["fixture_drill_allowed"], true);
            assert_eq!(payload["production_execution_allowed"], false);
            assert_eq!(payload["repo_mutation_allowed"], false);
            assert_eq!(payload["confirmation"]["fixture_drill_allowed"], true);
            assert_eq!(
                payload["confirmation"]["production_execution_allowed"],
                false
            );
        }

        #[test]
        fn test_write_preflight_metadata_recovery_drill_status_is_preview_only() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            db.insert_write_audit_event(&cortex_storage::db::WriteAuditEventRecord {
                event_id: "audit-drill-1".to_string(),
                plan_id: "plan-drill-1".to_string(),
                execution_id: Some("execution-drill-1".to_string()),
                approval_token_id: None,
                event_kind: "fixture_apply".to_string(),
                event_scope: "fixture".to_string(),
                redacted_summary: "fixture-only apply metadata recorded".to_string(),
                detail_hash: hash_input("audit-drill-1"),
                repo_context_hash: Some(hash_input("repo-context-drill-1")),
                production_allowed: false,
                fixture_only: true,
                created_at: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
            drop(db);

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&tool_call_request(
                624,
                "cortex.write_recovery_drill_status",
                serde_json::json!({}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["mcp_executable_write_tools"], false);
            assert_eq!(payload["production_execution_allowed"], false);
            assert_eq!(payload["repo_mutation_allowed"], false);
            assert_eq!(
                payload["status"]["recovery_drill_status"],
                "fixture_only_proof_available"
            );
            assert_eq!(payload["status"]["production_execution_allowed"], false);
            assert_eq!(payload["status"]["repo_mutation_allowed"], false);
        }

        #[test]
        fn test_write_plan_dry_run_returns_non_executable_plan() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                43,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview README update"
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["dry_run_only"], true);
            assert_eq!(payload["execution_enabled"], false);
            assert_eq!(payload["write_tools_enabled"], false);
            assert_eq!(payload["sandbox_eligible"], false);
            assert_eq!(payload["sandbox_execution_enabled"], false);
            assert_eq!(payload["production_execution_enabled"], false);
            assert_eq!(payload["approval_issue_preview_available"], true);
            assert_eq!(payload["audit_ledger_preview_available"], true);
            assert_eq!(payload["rollback_preview_available"], true);
            assert_eq!(payload["approval_required"], "dry_run_plan");
            assert_eq!(payload["path_policy_status"], "allowed");
            assert_eq!(payload["plan"]["execution_enabled"], false);
            assert_eq!(
                payload["plan"]["requested_by"],
                "mcp.cortex.write_plan_dry_run"
            );
        }

        #[test]
        fn test_write_plan_dry_run_returns_preview_rollback_approval_and_audit_fields() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                45,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview README update",
                    "proposed_text": "hello from mcp\n",
                    "max_preview_lines": 4
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["execution_enabled"], false);
            assert_eq!(payload["sandbox_eligible"], true);
            assert_eq!(payload["sandbox_execution_enabled"], false);
            assert_eq!(payload["production_execution_enabled"], false);
            assert_eq!(payload["approval_issue_preview_available"], true);
            assert_eq!(payload["audit_ledger_preview_available"], true);
            assert_eq!(payload["rollback_preview_available"], true);
            assert_eq!(
                payload["plan"]["operations"][0]["preview_mode"],
                "replace_preview"
            );
            assert_eq!(
                payload["plan"]["operations"][0]["diff_preview_truncated"],
                true
            );
            assert_eq!(
                payload["plan"]["operations"][0]["diff_preview_max_lines"],
                4
            );
            assert_eq!(
                payload["plan"]["rollback_manifest"]["rollback_execution_enabled"],
                false
            );
            assert_eq!(
                payload["plan"]["approval_request"]["execution_enabled"],
                false
            );
            assert_eq!(
                payload["plan"]["audit_summary"]["persistence_enabled"],
                false
            );
            assert_eq!(
                payload["plan"]["audit_summary"]["production_history_mutated"],
                false
            );
        }

        #[test]
        fn test_write_plan_dry_run_rejects_secret_like_proposed_text() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                46,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview README update",
                    "proposed_text": "OPENAI_API_KEY=sk-test-secret"
                }),
            ));

            assert!(response.result.is_none());
            assert!(response.error.is_some());
            assert!(
                response
                    .error
                    .unwrap()
                    .message
                    .contains("proposed_text looks like a secret")
            );
        }

        #[test]
        fn test_write_plan_dry_run_rejects_raw_sk_secret_token() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                47,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview README update",
                    "proposed_text": "note sk-1234567890abcdefghijklmnop"
                }),
            ));

            assert!(response.result.is_none());
            assert!(response.error.is_some());
            assert!(
                response
                    .error
                    .unwrap()
                    .message
                    .contains("proposed_text looks like a secret")
            );
        }

        #[test]
        fn test_write_plan_dry_run_rejects_raw_ai_za_secret_token() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                48,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": "README.md",
                    "kind": "replace",
                    "summary": "preview README update",
                    "proposed_text": "AIza1234567890abcdefghijklmnop"
                }),
            ));

            assert!(response.result.is_none());
            assert!(response.error.is_some());
            assert!(
                response
                    .error
                    .unwrap()
                    .message
                    .contains("proposed_text looks like a secret")
            );
        }

        #[test]
        fn test_write_plan_dry_run_blocks_sensitive_path() {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("README.md"), "hello\n").unwrap();
            let handlers = CortexHandlers::new();

            let response = handlers.handle(&tool_call_request(
                44,
                "cortex.write_plan_dry_run",
                serde_json::json!({
                    "project_root": dir.path().to_string_lossy(),
                    "path": ".env",
                    "kind": "replace",
                    "summary": "attempt blocked env write"
                }),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["execution_enabled"], false);
            assert_eq!(payload["path_policy_status"], "blocked_sensitive_path");
            assert!(
                payload["blocked_reason"]
                    .as_str()
                    .unwrap()
                    .to_ascii_lowercase()
                    .contains("sensitive")
            );
            assert_eq!(payload["plan"]["approval_required"], "release_mode_blocked");
        }

        #[test]
        fn test_dynamic_tool_git_status_returns_compact_content() {
            with_workspace_root(|| {
                let handlers = CortexHandlers::new();
                let request = tool_call_request(11, "project.git.status", serde_json::json!({}));

                let response = handlers.handle(&request);
                assert_eq!(response.id, serde_json::json!(11));
                let result = response.result.unwrap();
                let compact = &result["compact_result"];

                assert_eq!(compact["kind"], "git_status");
                assert_eq!(result["structuredContent"], result["compact_result"]);
                assert!(
                    compact["summary"]
                        .as_str()
                        .unwrap()
                        .contains("Git working tree")
                );
                assert!(compact["token_estimate"].as_u64().unwrap() > 0);
                assert_eq!(compact["safety"]["raw_output_stored"], false);
                assert!(
                    result["content"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("Git working tree")
                );
            });
        }

        #[test]
        fn test_dynamic_tool_file_read_caps_readme_preview() {
            with_workspace_root(|| {
                let handlers = CortexHandlers::new();
                let request = tool_call_request(
                    12,
                    "project.files.read",
                    serde_json::json!({"path": "README.md"}),
                );

                let response = handlers.handle(&request);
                let result = response.result.unwrap();
                let compact = &result["compact_result"];
                let preview_lines = compact["preview_lines"].as_array().unwrap();
                let content = result["content"].as_array().unwrap();

                assert_eq!(compact["kind"], "file_preview");
                assert!(preview_lines.len() <= 32);
                assert_eq!(compact["safety"]["raw_output_stored"], false);
                assert_eq!(result["structuredContent"], result["compact_result"]);
                assert_eq!(compact["resource_mode"], serde_json::json!("live"));
                assert!(
                    compact["resource_stability_note"]
                        .as_str()
                        .unwrap()
                        .contains("recomputes from current safe state")
                );
                assert!(compact["source_byte_count"].as_u64().unwrap() > 0);
                assert!(compact["response_byte_count"].as_u64().unwrap() > 0);
                assert!(content.iter().any(|item| {
                    item["type"] == "text"
                        && item["text"]
                            .as_str()
                            .is_some_and(|text| text.contains("Previewed"))
                }));
                assert!(content.iter().any(|item| {
                    item["type"] == "resource_link"
                        && item["uri"] == compact["resource_uri"]
                        && item["mimeType"] == "application/json"
                }));
                assert_eq!(result["compact_ref"]["readable"], serde_json::json!(true));
                assert_eq!(result["compact_ref"]["mode"], serde_json::json!("snapshot"));
                assert!(
                    result["compact_ref"]["snapshot_uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://compact/tool-result/")
                );
                assert_eq!(result["compact_ref"]["live_uri"], compact["resource_uri"]);
            });
        }

        #[test]
        fn test_dynamic_tool_file_read_env_is_denied() {
            with_workspace_root(|| {
                let handlers = CortexHandlers::new();
                let request = tool_call_request(
                    13,
                    "project.files.read",
                    serde_json::json!({"path": ".env"}),
                );

                let response = handlers.handle(&request);
                let result = response.result.unwrap();
                let compact = &result["compact_result"];

                assert_eq!(compact["status"], "denied");
                assert_eq!(compact["kind"], "error");
                assert_eq!(compact["safety"]["raw_output_stored"], false);
                assert_eq!(compact["resource_mode"], serde_json::json!("metadata_only"));
                assert!(
                    compact["resource_stability_note"]
                        .as_str()
                        .unwrap()
                        .contains("No readable resource")
                );
                assert_eq!(result["compact_ref"]["readable"], serde_json::json!(false));
                assert_eq!(
                    result["compact_ref"]["mode"],
                    serde_json::json!("metadata_only")
                );
            });
        }

        #[test]
        fn test_dynamic_tool_search_has_summary_and_no_huge_raw_output() {
            with_workspace_root(|| {
                let handlers = CortexHandlers::new();
                let request = tool_call_request(
                    14,
                    "project.search_text",
                    serde_json::json!({"query": "compact"}),
                );

                let response = handlers.handle(&request);
                let result = response.result.unwrap();
                let compact = &result["compact_result"];
                let content = result["content"].as_array().unwrap();
                let json_text = content
                    .iter()
                    .filter(|item| item["type"] == "text")
                    .filter_map(|item| item["text"].as_str())
                    .find(|text| text.contains("\"kind\""))
                    .unwrap();

                assert_eq!(compact["kind"], "search_hits");
                assert!(compact["summary"].as_str().unwrap().contains("Found"));
                assert!(json_text.len() < 20_000);
                assert!(!json_text.contains(SECRET_LITERAL));
                assert_eq!(compact["resource_mode"], serde_json::json!("live"));
                assert!(
                    compact["resource_stability_note"]
                        .as_str()
                        .unwrap()
                        .contains("recomputes from current safe state")
                );
                assert!(content.iter().any(|item| {
                    item["type"] == "resource_link"
                        && item["uri"] == compact["resource_uri"]
                        && item["mimeType"] == "application/json"
                }));
                assert_eq!(result["compact_ref"]["readable"], serde_json::json!(true));
                assert_eq!(result["compact_ref"]["mode"], serde_json::json!("snapshot"));
                assert!(
                    result["compact_ref"]["snapshot_uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://compact/tool-result/")
                );
                assert_eq!(result["compact_ref"]["live_uri"], compact["resource_uri"]);
            });
        }

        #[test]
        fn test_dynamic_file_resource_link_is_backed_by_resources_read() {
            with_workspace_root(|| {
                let dir = tempdir().unwrap();
                let db_path = dir.path().join("cortex.db");
                let handlers = CortexHandlers::with_db_path(db_path);
                let tool_response = handlers.handle(&tool_call_request(
                    15,
                    "project.files.read",
                    serde_json::json!({"path": "README.md"}),
                ));

                let tool_result = tool_response.result.unwrap();
                let uri = tool_result["content"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|item| item["type"] == "resource_link")
                    .and_then(|item| item["uri"].as_str())
                    .unwrap()
                    .to_string();

                let read_response =
                    handlers.handle(&resource_request(16, "resources/read", Some(&uri)));
                assert!(read_response.error.is_none());
                let content = &read_response.result.unwrap()["contents"][0];
                assert_eq!(content["uri"], serde_json::json!(uri.clone()));
                assert!(content["size"].as_u64().unwrap() > 0);

                let payload: serde_json::Value =
                    serde_json::from_str(content["text"].as_str().unwrap()).unwrap();
                assert_eq!(payload["uri"], serde_json::json!(uri));
                assert_eq!(payload["compact_result"]["kind"], "file_preview");
                assert!(matches!(
                    payload["compact_result"]["resource_mode"].as_str(),
                    Some("snapshot") | Some("live")
                ));
                assert!(
                    payload["compact_result"]["summary"]
                        .as_str()
                        .unwrap()
                        .contains("Previewed")
                );
            });
        }

        #[test]
        fn test_dynamic_tool_call_emits_snapshot_and_live_resource_links() {
            with_workspace_root(|| {
                let dir = tempdir().unwrap();
                let db_path = dir.path().join("cortex.db");
                let handlers = CortexHandlers::with_db_path(db_path);
                let tool_response = handlers.handle(&tool_call_request(
                    170,
                    "project.files.read",
                    serde_json::json!({"path": "README.md"}),
                ));

                let tool_result = tool_response.result.unwrap();
                let links = tool_result["resource_links"].as_array().unwrap();
                assert!(links.iter().any(|item| {
                    item["uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://compact/tool-result/")
                }));
                assert!(links.iter().any(|item| {
                    item["uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://project/file-preview/")
                }));
                assert_eq!(tool_result["compact_ref"]["mode"], "snapshot");
                assert!(
                    tool_result["compact_ref"]["snapshot_uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://compact/tool-result/")
                );
                assert!(
                    tool_result["compact_ref"]["live_uri"]
                        .as_str()
                        .unwrap()
                        .starts_with("cortex://project/file-preview/")
                );
            });
        }

        #[test]
        fn test_snapshot_resource_read_is_stable_after_file_change() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);
            std::fs::write(
                dir.path().join("README.md"),
                "Original snapshot line\nsecond line\n",
            )
            .unwrap();

            with_current_dir(dir.path(), || {
                let tool_response = handlers.handle(&tool_call_request(
                    171,
                    "project.files.read",
                    serde_json::json!({"path": "README.md"}),
                ));
                let tool_result = tool_response.result.unwrap();
                let links = tool_result["resource_links"].as_array().unwrap();
                let snapshot_uri = links
                    .iter()
                    .find_map(|item| {
                        let uri = item["uri"].as_str()?;
                        if uri.starts_with("cortex://compact/tool-result/") {
                            Some(uri.to_string())
                        } else {
                            None
                        }
                    })
                    .unwrap();
                let live_uri = tool_result["compact_ref"]["live_uri"]
                    .as_str()
                    .unwrap()
                    .to_string();

                let snapshot_before = handlers.handle(&resource_request(
                    172,
                    "resources/read",
                    Some(snapshot_uri.as_str()),
                ));
                let snapshot_before_text = snapshot_before.result.unwrap()["contents"][0]["text"]
                    .as_str()
                    .unwrap()
                    .to_string();
                let snapshot_payload: serde_json::Value =
                    serde_json::from_str(&snapshot_before_text).unwrap();
                assert_eq!(snapshot_payload["read_mode"], "snapshot");
                assert_eq!(snapshot_payload["resource_mode"], "snapshot");
                assert_eq!(snapshot_payload["snapshot_uri"], snapshot_uri);
                assert_eq!(snapshot_payload["live_uri"], live_uri);
                assert!(
                    snapshot_payload["read_stability_note"]
                        .as_str()
                        .unwrap()
                        .contains("persisted compact snapshot envelope")
                );
                assert!(snapshot_payload["compact_json_bytes"].as_u64().unwrap() > 0);

                std::fs::write(
                    dir.path().join("README.md"),
                    "UPDATED CONTENT AFTER SNAPSHOT\nnew line\nnew line\n",
                )
                .unwrap();

                let snapshot_after = handlers.handle(&resource_request(
                    173,
                    "resources/read",
                    Some(snapshot_uri.as_str()),
                ));
                let snapshot_after_text = snapshot_after.result.unwrap()["contents"][0]["text"]
                    .as_str()
                    .unwrap()
                    .to_string();
                assert_eq!(snapshot_before_text, snapshot_after_text);

                let live_read = handlers.handle(&resource_request(
                    174,
                    "resources/read",
                    Some(live_uri.as_str()),
                ));
                let live_payload: serde_json::Value = serde_json::from_str(
                    live_read.result.unwrap()["contents"][0]["text"]
                        .as_str()
                        .unwrap(),
                )
                .unwrap();
                assert_eq!(live_payload["compact_result"]["resource_mode"], "live");
                assert!(
                    live_payload["compact_result"]["preview_text"]
                        .as_str()
                        .unwrap()
                        .contains("UPDATED CONTENT AFTER SNAPSHOT")
                );
            });
        }

        #[test]
        fn test_dynamic_search_resource_link_is_backed_by_resources_read() {
            with_workspace_root(|| {
                let dir = tempdir().unwrap();
                let db_path = dir.path().join("cortex.db");
                let handlers = CortexHandlers::with_db_path(db_path);
                let tool_response = handlers.handle(&tool_call_request(
                    17,
                    "project.search_text",
                    serde_json::json!({"query": "compact"}),
                ));

                let tool_result = tool_response.result.unwrap();
                let uri = tool_result["content"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|item| item["type"] == "resource_link")
                    .and_then(|item| item["uri"].as_str())
                    .unwrap()
                    .to_string();

                let read_response =
                    handlers.handle(&resource_request(18, "resources/read", Some(&uri)));
                assert!(read_response.error.is_none());
                let content = &read_response.result.unwrap()["contents"][0];
                let payload: serde_json::Value =
                    serde_json::from_str(content["text"].as_str().unwrap()).unwrap();

                assert_eq!(payload["compact_result"]["kind"], "search_hits");
                assert!(
                    payload["compact_result"]["summary"]
                        .as_str()
                        .unwrap()
                        .contains("Found")
                );
                assert!(!content["text"].as_str().unwrap().contains(SECRET_LITERAL));
            });
        }

        #[test]
        fn test_dynamic_resource_read_denies_sensitive_and_path_traversal() {
            with_workspace_root(|| {
                let dir = tempdir().unwrap();
                let db_path = dir.path().join("cortex.db");
                let handlers = CortexHandlers::with_db_path(db_path);

                let denied_env = handlers.handle(&resource_request(
                    19,
                    "resources/read",
                    Some(&dynamic_project_file_preview_uri(".env")),
                ));
                assert!(denied_env.result.is_none());
                assert!(
                    denied_env
                        .error
                        .as_ref()
                        .unwrap()
                        .message
                        .to_ascii_lowercase()
                        .contains("denied")
                );

                let denied_traversal = handlers.handle(&resource_request(
                    20,
                    "resources/read",
                    Some(&dynamic_project_file_preview_uri("../README.md")),
                ));
                assert!(denied_traversal.result.is_none());
                assert!(
                    denied_traversal
                        .error
                        .as_ref()
                        .unwrap()
                        .message
                        .to_ascii_lowercase()
                        .contains("denied")
                );
            });
        }

        #[test]
        fn test_dynamic_resource_read_reports_truncation_note_when_capped() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let long_body = (0..96)
                .map(|index| format!("line {index} with a long compact resource preview body"))
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(dir.path().join("notes.txt"), long_body).unwrap();

            with_current_dir(dir.path(), || {
                let handlers = CortexHandlers::with_db_path(db_path.clone());
                let response = handlers.handle(&resource_request(
                    21,
                    "resources/read",
                    Some(&dynamic_project_file_preview_uri("notes.txt")),
                ));

                assert!(response.error.is_none());
                let content = &response.result.unwrap()["contents"][0];
                let payload: serde_json::Value =
                    serde_json::from_str(content["text"].as_str().unwrap()).unwrap();
                let notes = payload["notes"].as_array().unwrap();

                assert_eq!(
                    payload["compact_result"]["truncated"],
                    serde_json::json!(true)
                );
                assert!(notes.iter().any(|note| {
                    note.as_str().is_some_and(|value| {
                        value.contains("Preview capped to compact resource limits.")
                    })
                }));
            });
        }

        fn seed_queued_job(db_path: &std::path::Path) {
            let db = Database::open(db_path).unwrap();
            db.migrate().unwrap();
            JobStore::new(db.conn())
                .insert_job(
                    "job-1",
                    "proj",
                    "worker.answer_simple",
                    "hash",
                    "queued",
                    "normal",
                    None,
                    None,
                    None,
                    Some(&serde_json::json!({"input": "resume me"}).to_string()),
                )
                .unwrap();
        }

        fn seed_done_job_with_result(db_path: &std::path::Path) {
            let db = Database::open(db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let rstore = ResultStore::new(db.conn());

            store
                .insert_job(
                    "job-1",
                    "proj",
                    "worker.answer_simple",
                    "hash",
                    "done",
                    "normal",
                    Some("mock"),
                    Some("mock-model"),
                    Some("auto"),
                    Some(&serde_json::json!({"input": "summarize this"}).to_string()),
                )
                .unwrap();
            store
                .update_job_compact_summary("job-1", "completed successfully")
                .unwrap();
            store
                .insert_job_event("evt-1", "job-1", "queued", "Job created", None)
                .unwrap();
            store
                .insert_job_event("evt-2", "job-1", "done", "Job finished", None)
                .unwrap();
            rstore
                .insert_result(
                    "res-1",
                    "job-1",
                    "compact output",
                    Some("full output"),
                    "text",
                    Some(42),
                    &serde_json::json!([{
                        "provider": "mock",
                        "model": "mock-model",
                        "status": "done"
                    }])
                    .to_string(),
                )
                .unwrap();
            store.set_job_result_id("job-1", "res-1").unwrap();
        }

        fn seed_many_done_jobs(db_path: &std::path::Path, count: usize) {
            let db = Database::open(db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());

            for index in 0..count {
                let job_id = format!("job-{index}");
                let project_id = format!("proj-{index}");
                store
                    .insert_job(
                        &job_id,
                        &project_id,
                        "worker.answer_simple",
                        &format!("hash-{index}"),
                        "done",
                        "normal",
                        Some("mock"),
                        Some("mock-model"),
                        Some("auto"),
                        Some(&serde_json::json!({"input": format!("job {index}")}).to_string()),
                    )
                    .unwrap();
            }
        }

        fn seed_rate_limited_job(db_path: &std::path::Path, job_id: &str, state: &str) {
            let db = Database::open(db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let runtime = cortex_storage::db::RuntimeStore::new(db.conn());
            let cooldown = (chrono::Utc::now() + chrono::Duration::minutes(5)).to_rfc3339();

            runtime
                .upsert_provider_runtime(
                    "openrouter",
                    0,
                    0,
                    0,
                    0,
                    0,
                    Some(&cooldown),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();

            store
                .insert_job(
                    job_id,
                    "proj",
                    "worker.answer_simple",
                    "hash",
                    state,
                    "normal",
                    Some("openrouter"),
                    Some("google/gemini-2.5-flash-lite"),
                    Some("auto"),
                    Some(&serde_json::json!({"input": "defer me"}).to_string()),
                )
                .unwrap();
        }

        #[test]
        fn test_recover_on_init_defaults_true() {
            let _guard = env_lock().lock().unwrap();
            unsafe {
                std::env::remove_var("CORTEX_MCP_RECOVER_ON_INIT");
            }

            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_queued_job(&db_path);

            let handlers = CortexHandlers::with_db_path(db_path.clone());
            let response = handlers.handle(&initialize_request());
            assert!(response.error.is_none());

            let reopened = Database::open(&db_path).unwrap();
            let job = JobStore::new(reopened.conn())
                .get_job("job-1")
                .unwrap()
                .unwrap();
            assert_eq!(job.state, "done");
        }

        #[test]
        fn test_recover_on_init_can_be_disabled() {
            let _guard = env_lock().lock().unwrap();
            unsafe {
                std::env::set_var("CORTEX_MCP_RECOVER_ON_INIT", "false");
            }

            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_queued_job(&db_path);

            let handlers = CortexHandlers::with_db_path(db_path.clone());
            let response = handlers.handle(&initialize_request());
            assert!(response.error.is_none());

            let reopened = Database::open(&db_path).unwrap();
            let job = JobStore::new(reopened.conn())
                .get_job("job-1")
                .unwrap()
                .unwrap();
            assert_eq!(job.state, "queued");

            unsafe {
                std::env::remove_var("CORTEX_MCP_RECOVER_ON_INIT");
            }
        }

        #[test]
        fn test_initialize_advertises_resources_capability() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&initialize_request());

            assert!(response.error.is_none());
            let result = response.result.unwrap();
            assert!(
                result
                    .get("capabilities")
                    .and_then(|value| value.get("resources"))
                    .is_some()
            );
            assert!(
                result
                    .get("capabilities")
                    .and_then(|value| value.get("tools"))
                    .is_some()
            );
            assert!(
                result
                    .get("capabilities")
                    .and_then(|value| value.get("resourceTemplates"))
                    .is_none()
            );
        }

        #[test]
        fn test_resources_templates_list_returns_expected_templates() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);

            let response = handlers.handle(&resource_request(41, "resources/templates/list", None));
            assert!(response.error.is_none());

            let templates = response
                .result
                .unwrap()
                .get("resourceTemplates")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();

            assert!(templates.len() >= 4);

            let uri_templates: Vec<String> = templates
                .iter()
                .filter_map(|item| {
                    item.get("uriTemplate")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
                .collect();

            assert!(
                uri_templates.contains(&"cortex://compact/tool-result/{invocation_id}".to_string())
            );
            assert!(uri_templates.contains(&"cortex://project/file-preview/{path}".to_string()));
            assert!(uri_templates.contains(&"cortex://project/dir-list/{path}".to_string()));
            assert!(uri_templates.contains(&"cortex://project/search/{query}".to_string()));

            for item in templates {
                assert!(item.get("uriTemplate").and_then(|v| v.as_str()).is_some());
                assert!(item.get("name").and_then(|v| v.as_str()).is_some());
                assert!(item.get("title").and_then(|v| v.as_str()).is_some());
                assert!(item.get("description").and_then(|v| v.as_str()).is_some());
                assert_eq!(
                    item.get("mimeType").and_then(|v| v.as_str()),
                    Some("application/json")
                );
            }
        }

        #[test]
        fn test_resources_list_and_read_job_and_project_resources() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_done_job_with_result(&db_path);

            let handlers = CortexHandlers::with_db_path(db_path);

            let list_response = handlers.handle(&resource_request(2, "resources/list", None));
            assert!(list_response.error.is_none());
            let resources = list_response.result.unwrap()["resources"]
                .as_array()
                .unwrap()
                .clone();
            let uris: Vec<String> = resources
                .iter()
                .filter_map(|resource| resource["uri"].as_str().map(str::to_string))
                .collect();
            assert!(uris.contains(&"cortex://job/job-1/result".to_string()));
            assert!(uris.contains(&"cortex://job/job-1/events".to_string()));
            assert!(uris.contains(&"cortex://project/proj/brief".to_string()));
            assert!(uris.contains(&"cortex://capabilities/local-readonly-tools".to_string()));
            assert!(uris.contains(&"cortex://tools/audit/recent".to_string()));
            assert!(uris.contains(&"cortex://cli-engines/configured".to_string()));
            assert!(uris.contains(&"cortex://cli-engines/audit/recent".to_string()));
            assert!(uris.contains(&dynamic_project_file_preview_uri("README.md")));
            assert!(uris.contains(&dynamic_project_dir_list_uri(".")));
            assert!(uris.contains(&dynamic_project_search_uri(DYNAMIC_RESOURCE_EXAMPLE_QUERY)));
            assert!(uris.contains(&"cortex://git/status".to_string()));
            assert!(uris.contains(&"cortex://git/diff-summary".to_string()));
            assert!(uris.contains(&"cortex://providers/health".to_string()));

            let result_response = handlers.handle(&resource_request(
                3,
                "resources/read",
                Some("cortex://job/job-1/result"),
            ));
            assert!(result_response.error.is_none());
            let result_text = result_response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            let result_payload: serde_json::Value = serde_json::from_str(&result_text).unwrap();
            let provider_chain = result_payload["provider_chain"].as_array().unwrap();
            assert!(result_payload["output_hash"].as_str().is_some());
            assert_eq!(result_payload["output_chars"], 14);
            assert_eq!(result_payload["full_output_available"], true);
            assert_eq!(provider_chain.len(), 1);
            assert_eq!(provider_chain[0]["provider"], "mock");
            assert_eq!(provider_chain[0]["model"], "mock-model");
            assert_eq!(provider_chain[0]["status"], "done");
            assert!(provider_chain[0].get("latency_ms").is_some());

            let events_response = handlers.handle(&resource_request(
                4,
                "resources/read",
                Some("cortex://job/job-1/events"),
            ));
            assert!(events_response.error.is_none());
            let events_text = events_response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(events_text.contains("message_preview"));
            assert!(events_text.contains("message_hash"));

            let brief_response = handlers.handle(&resource_request(
                5,
                "resources/read",
                Some("cortex://project/proj/brief"),
            ));
            assert!(brief_response.error.is_none());
            let brief_text = brief_response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(brief_text.contains("brief_hash"));
            assert!(brief_text.contains("brief_preview"));

            let caps_response = handlers.handle(&resource_request(
                6,
                "resources/read",
                Some("cortex://capabilities/local-readonly-tools"),
            ));
            assert!(caps_response.error.is_none());
            let caps_text = caps_response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(caps_text.contains("project.read_file_excerpt"));

            let audit_response = handlers.handle(&resource_request(
                7,
                "resources/read",
                Some("cortex://tools/audit/recent"),
            ));
            assert!(audit_response.error.is_none());
            let audit_text = audit_response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert_eq!(audit_text, "[]");
        }

        #[test]
        fn test_resources_read_cli_engines_configured_and_audit() {
            let _guard = env_lock().lock().unwrap();
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let config_path = dir.path().join("cli-engines.json");

            std::fs::write(
                &config_path,
                serde_json::json!([{
                    "engine_id": "gemini_cli",
                    "kind": "gemini_cli",
                    "display_name": "Gemini CLI",
                    "executable": "gemini",
                    "args_template": [],
                    "env_var_names": ["PATH"],
                    "working_dir_policy": "project_root_only",
                    "timeout_ms": 120000,
                    "max_input_chars": 64000,
                    "max_output_chars": 8000,
                    "supports_stdin": true,
                    "supports_json_output": true,
                    "enabled": false,
                    "metadata_json": {}
                }])
                .to_string(),
            )
            .unwrap();

            unsafe {
                std::env::set_var("CORTEX_CLI_ENGINE_CONFIG_PATH", config_path.as_os_str());
            }

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let cli_store = CliEngineInvocationStore::new(db.conn());
            cli_store
                .insert_cli_engine_invocation(
                    "cli-inv-1",
                    "gemini_cli",
                    "gemini_cli",
                    "error",
                    Some("input-hash"),
                    Some("output-hash"),
                    Some("preview only"),
                    Some("stderr preview"),
                    25,
                    Some(1),
                    "{}",
                )
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);

            let configured = handlers.handle(&resource_request(
                8,
                "resources/read",
                Some("cortex://cli-engines/configured"),
            ));
            assert!(configured.error.is_none());
            let configured_text = configured.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(configured_text.contains("gemini_cli"));

            let audit = handlers.handle(&resource_request(
                9,
                "resources/read",
                Some("cortex://cli-engines/audit/recent"),
            ));
            assert!(audit.error.is_none());
            let audit_text = audit.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(audit_text.contains("gemini_cli"));
            assert!(!audit_text.contains("\"prompt\""));
            assert!(!audit_text.contains("\"output_text\""));

            let per_engine = handlers.handle(&resource_request(
                10,
                "resources/read",
                Some("cortex://cli-engines/audit/gemini_cli"),
            ));
            assert!(per_engine.error.is_none());

            let unknown_engine = handlers.handle(&resource_request(
                11,
                "resources/read",
                Some("cortex://cli-engines/audit/unknown_cli"),
            ));
            assert!(unknown_engine.error.is_none());
            let unknown_text = unknown_engine.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert_eq!(unknown_text, "[]");

            unsafe {
                std::env::remove_var("CORTEX_CLI_ENGINE_CONFIG_PATH");
            }
        }

        #[test]
        fn test_cli_engine_audit_resource_redacts_and_caps_sensitive_preview() {
            let _guard = env_lock().lock().unwrap();
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let cli_store = CliEngineInvocationStore::new(db.conn());
            cli_store
                .insert_cli_engine_invocation(
                    "cli-inv-secret",
                    "opencode_cli",
                    "opencode_cli",
                    "error",
                    Some("input-hash"),
                    Some("output-hash"),
                    Some(&format!("{} {}", SECRET_LITERAL, "x".repeat(400))),
                    Some(&format!("{} {}", SECRET_LITERAL, "y".repeat(400))),
                    19,
                    Some(1),
                    "{}",
                )
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                12,
                "resources/read",
                Some("cortex://cli-engines/audit/recent"),
            ));
            assert!(response.error.is_none());
            let text = response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(!text.contains(SECRET_LITERAL));
            assert!(text.contains("\"output_preview_truncated\": true"));
            assert!(text.contains("\"stderr_preview_truncated\": true"));
            assert!(!text.contains("prompt"));
        }

        #[test]
        fn test_resources_read_council_summary() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let council = CouncilStore::new(db.conn());
            council
                .insert_plan(
                    "plan-mcp-1",
                    "proj",
                    "hash",
                    "preview",
                    "review_diff",
                    "routine",
                    "balanced",
                    "standard",
                    "deterministic_merge",
                    "planned",
                    true,
                    "dry_run",
                    1,
                    "[]",
                    "{}",
                )
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                71,
                "resources/read",
                Some("cortex://council/plan-mcp-1/summary"),
            ));
            assert!(response.error.is_none());
            let text = response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(text.contains("plan-mcp-1"));
            assert!(text.contains("\"assignments\""));
            assert!(text.contains("\"outputs\""));
        }

        #[test]
        fn test_resources_read_unknown_uri_returns_error() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_done_job_with_result(&db_path);

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                6,
                "resources/read",
                Some("cortex://unknown/resource"),
            ));

            assert!(response.result.is_none());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32602);
            assert!(error.message.contains("Unknown resource"));
        }

        #[test]
        fn test_resources_list_is_capped() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_many_done_jobs(&db_path, RESOURCE_LIST_JOB_LIMIT + 4);

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(7, "resources/list", None));

            assert!(response.error.is_none());
            let resources = response.result.unwrap()["resources"]
                .as_array()
                .unwrap()
                .clone();
            assert_eq!(resources.len(), RESOURCE_LIST_MAX_ITEMS);
        }

        #[test]
        fn test_resources_read_events_is_capped() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_done_job_with_result(&db_path);

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            for index in 0..60 {
                store
                    .insert_job_event(
                        &format!("evt-extra-{index}"),
                        "job-1",
                        "progress",
                        &format!("event {index}"),
                        None,
                    )
                    .unwrap();
            }

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                8,
                "resources/read",
                Some("cortex://job/job-1/events"),
            ));

            assert!(response.error.is_none());
            let result = response.result.unwrap();
            let text = result["contents"][0]["text"].as_str().unwrap();
            let events: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(events.as_array().unwrap().len(), RESOURCE_EVENTS_LIMIT);
        }

        #[test]
        fn test_tool_audit_resources_do_not_leak_secret_literal() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let fixture_root = dir.path().join("fixture");
            std::fs::create_dir_all(&fixture_root).unwrap();
            std::fs::write(fixture_root.join("README.md"), "safe fixture").unwrap();
            std::fs::write(
                fixture_root.join(".env"),
                format!("TOKEN={SECRET_LITERAL}\n"),
            )
            .unwrap();

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();

            let tool_store = ToolInvocationStore::new(db.conn());
            let long_preview = format!("denied unsafe path {} {}", SECRET_LITERAL, "x".repeat(300));
            tool_store
                .insert_invocation(
                    "inv-proj-1",
                    "proj-secret",
                    "project.read_file_excerpt",
                    "arena_simulation",
                    "denied",
                    Some("hash-in"),
                    None,
                    Some(&long_preview),
                    "denied_by_policy",
                    5,
                    "{}",
                )
                .unwrap();
            tool_store
                .insert_invocation(
                    "inv-plan-1",
                    "plan-secret",
                    "project.read_file_excerpt",
                    "council_simulation",
                    "denied",
                    Some("hash-in"),
                    None,
                    Some(&long_preview),
                    "denied_by_policy",
                    5,
                    "{}",
                )
                .unwrap();

            let arena_store = ArenaStore::new(db.conn());
            arena_store
                .upsert_arena_run(
                    "run-secret",
                    "tool_use_readonly_v1",
                    "done",
                    None,
                    None,
                    "{}",
                )
                .unwrap();
            arena_store
                .insert_arena_tool_event(
                    "evt-secret-1",
                    "run-secret",
                    None,
                    Some("mock:arena-model"),
                    "project.read_file_excerpt",
                    Some("project.read_file_excerpt"),
                    Some("hash-in"),
                    None,
                    false,
                    7,
                    "tool_call_simulated",
                    Some(
                        &serde_json::json!({
                            "status": "denied",
                            "output_preview": format!("{} {}", SECRET_LITERAL, "y".repeat(300)),
                            "args_json": {"path": ".env"},
                            "output_json": {"raw": SECRET_LITERAL}
                        })
                        .to_string(),
                    ),
                )
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);

            let project_audit = handlers.handle(&resource_request(
                80,
                "resources/read",
                Some("cortex://tools/audit/proj-secret"),
            ));
            assert!(project_audit.error.is_none());
            let project_audit_text = project_audit.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(project_audit_text.contains("denied"));
            assert!(!project_audit_text.contains(SECRET_LITERAL));
            assert!(!project_audit_text.contains("args_json"));
            assert!(!project_audit_text.contains("output_json"));
            assert!(project_audit_text.contains("\"output_preview_truncated\": true"));

            let arena_events = handlers.handle(&resource_request(
                81,
                "resources/read",
                Some("cortex://arena/run-secret/tool-events"),
            ));
            assert!(arena_events.error.is_none());
            let arena_events_text = arena_events.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(arena_events_text.contains("denied"));
            assert!(!arena_events_text.contains(SECRET_LITERAL));
            assert!(!arena_events_text.contains("payload_json"));
            assert!(!arena_events_text.contains("args_json"));
            assert!(!arena_events_text.contains("output_json"));
            assert!(arena_events_text.contains("\"output_preview\""));
            assert!(arena_events_text.contains("\"output_preview_truncated\": true"));

            let council_audit = handlers.handle(&resource_request(
                82,
                "resources/read",
                Some("cortex://council/plan-secret/tool-audit"),
            ));
            assert!(council_audit.error.is_none());
            let council_audit_text = council_audit.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(council_audit_text.contains("denied"));
            assert!(!council_audit_text.contains(SECRET_LITERAL));
            assert!(!council_audit_text.contains("args_json"));
            assert!(!council_audit_text.contains("output_json"));
            assert!(council_audit_text.contains("\"output_preview_truncated\": true"));
        }

        #[test]
        fn test_resources_read_preserves_request_id_on_lookup_error() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                9,
                "resources/read",
                Some("cortex://job/missing/result"),
            ));

            assert!(response.result.is_none());
            assert_eq!(response.id, serde_json::json!(9));
            let error = response.error.unwrap();
            assert_eq!(error.code, -32603);
            assert!(error.message.contains("job not found"));
        }

        #[test]
        fn test_cli_engine_validation_resource_returns_null_when_missing() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);

            let response = handlers.handle(&resource_request(
                83,
                "resources/read",
                Some("cortex://cli-engines/validation/unknown_cli"),
            ));

            assert!(response.error.is_none());
            let text = response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(text.contains("\"engine_id\": \"unknown_cli\""));
            assert!(text.contains("\"validation\": null"));
        }

        #[test]
        fn test_cli_engine_validation_recent_reads_validation_rows() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            CliEngineValidationStore::new(db.conn())
                .insert_cli_engine_validation(
                    "val-mcp-1",
                    "gemini_cli",
                    "prompt_validated",
                    true,
                    Some("1.2.3"),
                    "ok",
                    "ok",
                    "not_run",
                    10,
                    "{}",
                )
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                84,
                "resources/read",
                Some("cortex://cli-engines/validation/recent"),
            ));

            assert!(response.error.is_none());
            let text = response.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(text.contains("\"validation_level\": \"prompt_validated\""));
            assert!(text.contains("\"engine_id\": \"gemini_cli\""));

            let single = handlers.handle(&resource_request(
                85,
                "resources/read",
                Some("cortex://cli-engines/validation/gemini_cli"),
            ));
            assert!(single.error.is_none());
            let single_text = single.result.unwrap()["contents"][0]["text"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(single_text.contains("\"validation_level\": \"prompt_validated\""));
            assert!(single_text.contains("\"validation\""));
        }

        #[test]
        fn test_resources_read_handles_empty_provider_chain_gracefully() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_done_job_with_result(&db_path);

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            ResultStore::new(db.conn())
                .update_provider_chain_by_job_id("job-1", "")
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&resource_request(
                7,
                "resources/read",
                Some("cortex://job/job-1/result"),
            ));

            assert!(response.error.is_none());
            let result = response.result.unwrap();
            let text = result["contents"][0]["text"].as_str().unwrap();
            let payload: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(payload["provider_chain"], serde_json::json!([]));
        }

        #[test]
        fn test_batch_empty_jobs_returns_clean_error() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);

            let response = handlers.handle(&tool_call_request(
                30,
                "cortex.batch",
                serde_json::json!({"jobs": []}),
            ));

            assert!(response.result.is_none());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32602);
            assert!(error.message.contains("cannot be empty"));
        }

        #[test]
        fn test_batch_size_cap_enforced() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);
            let jobs: Vec<Value> = (0..(BATCH_MAX_ITEMS + 1))
                .map(|index| {
                    serde_json::json!({
                        "tool": "worker.answer_simple",
                        "text": format!("job {index}"),
                    })
                })
                .collect();

            let response = handlers.handle(&tool_call_request(
                31,
                "cortex.batch",
                serde_json::json!({"jobs": jobs}),
            ));

            assert!(response.result.is_none());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32602);
            assert!(error.message.contains("exceeds cap"));
        }

        #[test]
        fn test_batch_creates_children_and_scopes_project() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path.clone());

            let response = handlers.handle(&tool_call_request(
                32,
                "cortex.batch",
                serde_json::json!({
                    "project_id": "batch-proj",
                    "jobs": [
                        {"tool": "worker.answer_simple", "text": "one"},
                        {"tool": "worker.answer_simple", "text": "two"}
                    ]
                }),
            ));

            assert!(response.error.is_none());
            let result = response.result.unwrap();
            let batch_id = result["batch_id"].as_str().unwrap().to_string();
            let child_job_ids = result["child_job_ids"].as_array().unwrap().clone();
            assert_eq!(child_job_ids.len(), 2);
            assert_eq!(result["total"], 2);
            assert_eq!(result["status"], "queued");

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let scoped = store.list_jobs_by_project("batch-proj", None, 20).unwrap();
            assert!(scoped.iter().any(|job| job.job_id == batch_id));
            let child_count = scoped
                .iter()
                .filter(|job| {
                    if job.job_id == batch_id {
                        return false;
                    }
                    job.metadata
                        .as_deref()
                        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                        .and_then(|json| {
                            json.get("batch_id")
                                .and_then(|value| value.as_str())
                                .map(str::to_string)
                        })
                        .map(|value| value == batch_id)
                        .unwrap_or(false)
                })
                .count();
            assert_eq!(child_count, 2);
        }

        #[test]
        fn test_batch_aggregation_is_compact_after_scheduler_drain() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path.clone());

            let submit = handlers.handle(&tool_call_request(
                33,
                "cortex.batch",
                serde_json::json!({
                    "project_id": "batch-proj",
                    "jobs": [
                        {"tool": "worker.answer_simple", "text": "alpha"},
                        {"tool": "worker.answer_simple", "text": "beta"}
                    ]
                }),
            ));
            assert!(submit.error.is_none());
            let batch_id = submit.result.as_ref().unwrap()["batch_id"]
                .as_str()
                .unwrap()
                .to_string();

            let mut payload = Value::Null;
            for _ in 0..40 {
                let status = handlers.handle(&tool_call_request(
                    34,
                    "cortex.batch",
                    serde_json::json!({"batch_id": batch_id}),
                ));
                assert!(status.error.is_none());
                payload = status.result.unwrap();
                if payload["status"] == "done" || payload["status"] == "failed" {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }

            assert_eq!(payload["done_count"], 2);
            assert_eq!(payload["failed_count"], 0);
            assert_eq!(payload["queued_count"], 0);
            assert_eq!(payload["status"], "done");
            assert!(payload["compact_summaries"].as_array().unwrap().len() <= BATCH_SUMMARY_LIMIT);
        }

        #[test]
        fn test_status_and_result_not_ready_include_poll_hints() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_queued_job(&db_path);

            let handlers = CortexHandlers::with_db_path(db_path.clone());
            let status = handlers.handle(&tool_call_request(
                35,
                "cortex.status",
                serde_json::json!({"job_id": "job-1"}),
            ));
            assert!(status.error.is_none());
            let status_payload = status.result.unwrap();
            assert_eq!(status_payload["poll_after_ms"], 250);
            assert_eq!(status_payload["do_not_retry"], true);

            let result = handlers.handle(&tool_call_request(
                36,
                "cortex.result",
                serde_json::json!({"job_id": "job-1"}),
            ));
            assert!(result.error.is_none());
            let result_payload = result.result.unwrap();
            assert_eq!(result_payload["status"], "not_ready");
            assert_eq!(result_payload["poll_after_ms"], 250);
            assert_eq!(result_payload["do_not_retry"], true);

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            JobStore::new(db.conn())
                .update_job_state("job-1", "waiting_rate_limit")
                .unwrap();

            let waiting_result = handlers.handle(&tool_call_request(
                360,
                "cortex.result",
                serde_json::json!({"job_id": "job-1"}),
            ));
            assert!(waiting_result.error.is_none());
            let waiting_payload = waiting_result.result.unwrap();
            assert_eq!(waiting_payload["status"], "not_ready");
            assert_eq!(waiting_payload["state"], "waiting_rate_limit");
            assert_eq!(waiting_payload["poll_after_ms"], 250);
        }

        #[test]
        fn test_batch_status_for_missing_batch_returns_error() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path);

            let response = handlers.handle(&tool_call_request(
                37,
                "cortex.batch",
                serde_json::json!({"batch_id": "missing-batch"}),
            ));

            assert!(response.result.is_none());
            let error = response.error.unwrap();
            assert_eq!(error.code, -32603);
            assert!(error.message.contains("batch not found"));
        }

        #[test]
        fn test_batch_compact_summaries_are_capped_to_batch_limit() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path.clone());
            let jobs: Vec<Value> = (0..BATCH_MAX_ITEMS)
                .map(|index| {
                    serde_json::json!({
                        "tool": "worker.answer_simple",
                        "text": format!("batch item {index}"),
                    })
                })
                .collect();

            let submit = handlers.handle(&tool_call_request(
                38,
                "cortex.batch",
                serde_json::json!({"project_id": "batch-cap", "jobs": jobs}),
            ));
            assert!(submit.error.is_none());
            let batch_id = submit.result.as_ref().unwrap()["batch_id"]
                .as_str()
                .unwrap()
                .to_string();

            let _ = CortexHandlers::run_scheduler_recovery(&db_path, 200).unwrap();

            let mut payload = Value::Null;
            for _ in 0..80 {
                let status = handlers.handle(&tool_call_request(
                    39,
                    "cortex.batch",
                    serde_json::json!({"batch_id": batch_id}),
                ));
                assert!(status.error.is_none());
                payload = status.result.unwrap();
                if payload["status"] == "done" || payload["status"] == "failed" {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }

            assert_eq!(payload["total"], BATCH_MAX_ITEMS);
            assert_eq!(
                payload["compact_summaries"].as_array().unwrap().len(),
                BATCH_SUMMARY_LIMIT
            );
        }

        #[test]
        fn test_run_scheduler_job_preserves_waiting_rate_limit_state() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_rate_limited_job(&db_path, "job-rate-limit", "waiting_rate_limit");

            CortexHandlers::run_scheduler_job(&db_path, "job-rate-limit").unwrap();

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let job = store.get_job("job-rate-limit").unwrap().unwrap();
            assert_eq!(job.state, "waiting_rate_limit");

            let deferred_events: Vec<_> = store
                .list_job_events("job-rate-limit", 20)
                .unwrap()
                .into_iter()
                .filter(|event| event.event_type == "deferred")
                .collect();
            assert!(!deferred_events.is_empty());
        }

        #[test]
        fn test_run_scheduler_job_keeps_queued_job_deferred_not_failed() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            seed_rate_limited_job(&db_path, "job-queued", "queued");

            CortexHandlers::run_scheduler_job(&db_path, "job-queued").unwrap();

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let job = store.get_job("job-queued").unwrap().unwrap();
            assert_eq!(job.state, "queued");
            assert_ne!(job.state, "failed");
        }

        #[test]
        fn test_failed_job_still_reports_failed_result() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            store
                .insert_job(
                    "job-failed",
                    "proj",
                    "worker.answer_simple",
                    "hash",
                    "failed",
                    "normal",
                    None,
                    None,
                    Some("auto"),
                    Some(&serde_json::json!({"input": "fail me"}).to_string()),
                )
                .unwrap();
            store
                .update_job_compact_summary("job-failed", "expected failure")
                .unwrap();

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&tool_call_request(
                40,
                "cortex.result",
                serde_json::json!({"job_id": "job-failed"}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["status"], "failed");
            assert_eq!(payload["state"], "failed");
        }

        #[test]
        fn test_submit_backpressure_returns_quick_queued_response_and_recovery_completes() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path.clone());

            let (tx, rx) = std::sync::mpsc::sync_channel::<String>(1);
            tx.send("already-full".to_string()).unwrap();
            *handlers.scheduler_tx.lock().unwrap() = Some(tx);

            let response = handlers.handle(&tool_call_request(
                41,
                "cortex.submit",
                serde_json::json!({"tool": "worker.answer_simple", "text": "backpressure submit"}),
            ));
            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            let job_id = payload["job_id"].as_str().unwrap().to_string();
            assert_eq!(payload["status"], "queued");
            assert_eq!(payload["dispatch"], "backpressure");
            assert_eq!(payload["poll_after_ms"], 500);
            assert_eq!(payload["do_not_retry"], true);

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let queued = store.get_job(&job_id).unwrap().unwrap();
            assert_eq!(queued.state, "queued");

            drop(rx);
            let report = CortexHandlers::run_scheduler_recovery(&db_path, 20).unwrap();
            assert!(report.completed >= 1);
        }

        #[test]
        fn test_batch_parent_first_survives_dispatch_backpressure() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let handlers = CortexHandlers::with_db_path(db_path.clone());

            let (tx, rx) = std::sync::mpsc::sync_channel::<String>(1);
            tx.send("already-full".to_string()).unwrap();
            *handlers.scheduler_tx.lock().unwrap() = Some(tx);

            let response = handlers.handle(&tool_call_request(
                42,
                "cortex.batch",
                serde_json::json!({
                    "project_id": "batch-safe",
                    "jobs": [
                        {"tool": "worker.answer_simple", "text": "safe one"},
                        {"tool": "worker.answer_simple", "text": "safe two"}
                    ]
                }),
            ));
            assert!(response.error.is_none());
            let batch = response.result.unwrap();
            let batch_id = batch["batch_id"].as_str().unwrap().to_string();

            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());
            let parent = store.get_job(&batch_id).unwrap().unwrap();
            assert_eq!(parent.tool_id, "worker.batch");

            let parent_meta: Value =
                serde_json::from_str(parent.metadata.as_deref().unwrap()).unwrap();
            let child_ids = parent_meta["child_job_ids"].as_array().unwrap();
            assert_eq!(child_ids.len(), 2);

            for child in child_ids {
                let child_id = child.as_str().unwrap();
                let row = store.get_job(child_id).unwrap().unwrap();
                let child_meta: Value =
                    serde_json::from_str(row.metadata.as_deref().unwrap()).unwrap();
                assert_eq!(child_meta["batch_id"], batch_id);
            }

            drop(rx);
        }

        #[test]
        fn test_batch_aggregate_reports_running_waiting_and_other_counts() {
            let dir = tempdir().unwrap();
            let db_path = dir.path().join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.migrate().unwrap();
            let store = JobStore::new(db.conn());

            store
                .insert_job(
                    "batch-root",
                    "proj",
                    "worker.batch",
                    "hash",
                    "batch_queued",
                    "normal",
                    None,
                    None,
                    Some("auto"),
                    Some(
                        &serde_json::json!({
                            "kind": "batch_parent",
                            "batch_id": "batch-root",
                            "project_id": "proj",
                            "child_job_ids": ["child-running", "child-waiting", "child-queued", "child-other", "child-failed"]
                        })
                        .to_string(),
                    ),
                )
                .unwrap();

            for (job_id, state) in [
                ("child-running", "running"),
                ("child-waiting", "waiting_rate_limit"),
                ("child-queued", "queued"),
                ("child-other", "retrying"),
                ("child-failed", "failed"),
            ] {
                store
                    .insert_job(
                        job_id,
                        "proj",
                        "worker.answer_simple",
                        "hash",
                        state,
                        "normal",
                        None,
                        None,
                        Some("auto"),
                        Some(&serde_json::json!({"input": job_id}).to_string()),
                    )
                    .unwrap();
            }

            let handlers = CortexHandlers::with_db_path(db_path);
            let response = handlers.handle(&tool_call_request(
                43,
                "cortex.batch",
                serde_json::json!({"batch_id": "batch-root"}),
            ));

            assert!(response.error.is_none());
            let payload = response.result.unwrap();
            assert_eq!(payload["running_count"], 1);
            assert_eq!(payload["waiting_rate_limit_count"], 1);
            assert_eq!(payload["queued_count"], 1);
            assert_eq!(payload["other_count"], 1);
            assert_eq!(payload["failed_count"], 1);
            assert_eq!(payload["status"], "running");
        }
    }
}
