use super::*;

impl CortexHandlers {
    fn handle_resources_list(&self, request: &McpRequest) -> McpResponse {
        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
        }

        match self.with_db(|db| {
            let store = JobStore::new(db.conn());
            let jobs = store
                .list_jobs(None, RESOURCE_LIST_JOB_LIMIT)
                .map_err(|error| error.to_string())?;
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
                .map_err(|error| error.to_string())?;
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
            let runs = arena.list_runs(10).map_err(|error| error.to_string())?;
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
            let plans = council.list_plans(None, 10).map_err(|error| error.to_string())?;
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
            Ok(resources) => {
                McpResponse::success(request.id.clone(), serde_json::json!({ "resources": resources }))
            }
            Err(mut error) => {
                error.id = request.id.clone();
                error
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

        if let Err(error) = self.ensure_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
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
            ResourceUri::GitStatus => {
                Self::read_dynamic_tool_resource(uri, "project.git.status", serde_json::json!({}))
            }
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
            ResourceUri::ToolsCapabilities => Self::read_local_readonly_capabilities_resource(uri),
            ResourceUri::ToolAuditRecent => Self::read_tool_audit_recent_resource(db, uri),
            ResourceUri::ToolAuditProject(project_id) => {
                Self::read_tool_audit_project_resource(db, &project_id, uri)
            }
            ResourceUri::CliEnginesConfigured => Self::read_cli_engines_configured_resource(uri),
            ResourceUri::CliEngineAuditRecent => Self::read_cli_engine_audit_recent_resource(db, uri),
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
            Err(mut error) => {
                error.id = request.id.clone();
                error
            }
        }
    }
}
