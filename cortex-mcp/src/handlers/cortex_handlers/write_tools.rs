use super::*;

impl CortexHandlers {
    fn handle_cortex_write_plan_dry_run(
        &self,
        request: &McpRequest,
        args: &Value,
    ) -> McpResponse {
        let plan = match Self::build_mcp_write_plan(request, args, "mcp.cortex.write_plan_dry_run") {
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
            "fixture_only" => build_write_execution_decision(&plan, WriteExecutorMode::FixtureOnly),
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
        let decision_value = serde_json::to_value(&decision).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let recovery_plan_json = match args.get("recovery_plan_json").and_then(|value| value.as_str()) {
            Some(value) if !value.trim().is_empty() => value,
            _ => {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "recovery_plan_json is required",
                );
            }
        };
        let snapshot_status_json = match args.get("snapshot_status_json").and_then(|value| value.as_str()) {
            Some(value) if !value.trim().is_empty() => value,
            _ => {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "snapshot_status_json is required",
                );
            }
        };

        let preflight: RepoExecutorPreflightDecision = match serde_json::from_str(preflight_json) {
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

        let status = build_recovery_restore_validation(&preflight, &recovery_plan, &snapshot_status);
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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

    fn handle_cortex_production_audit_ledger_status(&self, request: &McpRequest) -> McpResponse {
        let status = build_production_audit_ledger_state();
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        self.handle_cortex_write_readiness_freeze_status_with_proof_health(request, &proof_health)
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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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

                Err(format!("proof health summary did not emit valid JSON: {error}"))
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
        let proof_health_json = match args.get("proof_health_json").and_then(|value| value.as_str()) {
            Some(value) if !value.trim().is_empty() => value,
            _ => {
                return McpResponse::error(
                    request.id.clone(),
                    -32602,
                    "proof_health_json is required",
                );
            }
        };

        let preflight: RepoExecutorPreflightDecision = match serde_json::from_str(preflight_json) {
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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let scope = match args.get("scope").and_then(|value| value.as_str()).unwrap_or("fixture_only") {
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
        let ttl_seconds = args.get("ttl_seconds").and_then(|value| value.as_i64()).unwrap_or(300);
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
        let issue_value = serde_json::to_value(&issue_decision).unwrap_or_else(|_| serde_json::json!({}));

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
        let summary = match self.with_db(|db| db.write_audit_summary().map_err(|error| error.to_string())) {
            Ok(summary) => summary,
            Err(mut response) => {
                response.id = request.id.clone();
                return response;
            }
        };
        let summary_value = serde_json::to_value(&summary).unwrap_or_else(|_| serde_json::json!({}));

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
        let packet_value = serde_json::to_value(&packet).unwrap_or_else(|_| serde_json::json!({}));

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
                match serde_json::from_str(decision_json.expect("decision_json checked above")) {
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
            preflight_request.approval_token_id = approval.token.as_ref().map(|token| token.token_id.clone());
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
            preflight_request.decision_id = preflight_request.decision_id.or(Some(recovery.execution_id.clone()));
            preflight_request.recovery_packet_id = Some(Self::write_recovery_packet_id(&recovery));
            preflight_request.recovery_fixture_only =
                !recovery.production_recovery_supported && !recovery.repo_mutation_detected;
        }

        let audit_summary = match self.with_db(|db| db.write_audit_summary().map_err(|error| error.to_string())) {
            Ok(summary) => summary,
            Err(mut response) => {
                response.id = request.id.clone();
                return response;
            }
        };
        preflight_request.audit_summary_id = Some(Self::write_audit_summary_id(&audit_summary));
        preflight_request.audit_fixture_only = !audit_summary.production_event_insert_available;

        let preflight = build_write_preflight_decision(&preflight_request);
        let preflight_value = serde_json::to_value(&preflight).unwrap_or_else(|_| serde_json::json!({}));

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

        let phrase = args.get("phrase").and_then(|value| value.as_str()).map(str::to_string);
        let confirmation = build_write_confirmation_preview(
            &preflight,
            WriteConfirmationRequest::from_preflight(
                &preflight,
                phrase,
                "mcp.cortex.write_confirmation_preview",
            ),
        );
        let confirmation_value = serde_json::to_value(&confirmation).unwrap_or_else(|_| serde_json::json!({}));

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
        let summary = match self.with_db(|db| db.write_audit_summary().map_err(|error| error.to_string())) {
            Ok(summary) => summary,
            Err(mut response) => {
                response.id = request.id.clone();
                return response;
            }
        };
        let summary_value = serde_json::to_value(&summary).unwrap_or_else(|_| serde_json::json!({}));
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
        let status_value = serde_json::to_value(&status).unwrap_or_else(|_| serde_json::json!({}));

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
        let preflight_value = serde_json::to_value(&preflight).unwrap_or_else(|_| serde_json::json!({}));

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
        let preflight: RepoExecutorPreflightDecision = match serde_json::from_str(preflight_json) {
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
        let decision_value = serde_json::to_value(&decision).unwrap_or_else(|_| serde_json::json!({}));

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
        let preflight: RepoExecutorPreflightDecision = match serde_json::from_str(preflight_json) {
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
        let recovery_value = serde_json::to_value(&recovery).unwrap_or_else(|_| serde_json::json!({}));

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
}