use super::*;

impl CortexHandlers {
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
        if let Err(error) = self.init_db() {
            return McpResponse::error(request.id.clone(), -32603, &error);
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
            mcp_tools().iter().map(|tool| tool.to_mcp_tool()).collect()
        } else {
            advertised_mcp_tools()
                .iter()
                .map(|tool| tool.to_mcp_tool())
                .collect()
        };
        tools.extend(dynamic_mcp_tools());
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

    fn handle_tools_call(&self, request: &McpRequest) -> McpResponse {
        let tool_name = request
            .params
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("unknown");

        let args = request
            .params
            .get("arguments")
            .cloned()
            .unwrap_or(Value::Null);

        match tool_name {
            "cortex.submit" => self.handle_cortex_submit(request, &args),
            "cortex.status" => self.handle_cortex_status(request, &args),
            "cortex.result" => self.handle_cortex_result(request, &args),
            "cortex.run" => self.handle_cortex_run(request, &args),
            "cortex.batch" => self.handle_cortex_batch(request, &args),
            "cortex.resume_context" => self.handle_cortex_resume_context(request, &args),
            "cortex.write_plan_dry_run" => self.handle_cortex_write_plan_dry_run(request, &args),
            "cortex.write_executor_decision_dry_run" => {
                self.handle_cortex_write_executor_decision_dry_run(request, &args)
            }
            "cortex.write_fixture_executor_status" => {
                self.handle_cortex_write_fixture_executor_status(request)
            }
            "cortex.write_production_guard_status" => {
                self.handle_cortex_write_production_guard_status(request)
            }
            "cortex.approval_issuer_status" => self.handle_cortex_approval_issuer_status(request),
            "cortex.approval_validation_chain" => {
                self.handle_cortex_approval_validation_chain(request, &args)
            }
            "cortex.validation_chain_status" => self.handle_cortex_validation_chain_status(request),
            "cortex.explicit_enablement_status" => {
                self.handle_cortex_explicit_enablement_status(request)
            }
            "cortex.signing_policy_status" => self.handle_cortex_signing_policy_status(request),
            "cortex.recovery_snapshot_status" => self.handle_cortex_recovery_snapshot_status(request),
            "cortex.recovery_restore_validation" => {
                self.handle_cortex_recovery_restore_validation(request, &args)
            }
            "cortex.production_audit_ledger_status" => {
                self.handle_cortex_production_audit_ledger_status(request)
            }
            "cortex.patch_application_status" => self.handle_cortex_patch_application_status(request),
            "cortex.write_readiness_decision" => self.handle_cortex_write_readiness_decision(request),
            "cortex.write_readiness_freeze_status" => {
                self.handle_cortex_write_readiness_freeze_status(request)
            }
            "cortex.architecture_next_status" => self.handle_cortex_architecture_next_status(request),
            "cortex.execute_real_status" => self.handle_cortex_execute_real_status(request),
            "cortex.write_approval_preview" => self.handle_cortex_write_approval_preview(request, &args),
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
                    tool_name,
                    &args,
                    Some(self.resolved_db_path()),
                ) {
                    result
                } else {
                    McpResponse::error(
                        request.id.clone(),
                        -32602,
                        &format!("Unknown tool: {}", tool_name),
                    )
                }
            }
        }
    }
}
