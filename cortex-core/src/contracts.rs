use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::types::*;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolPolicy {
    pub read_only: bool,
    pub max_estimated_tokens: u64,
    pub requires_approval: bool,
    pub allowed_provider_classes: Vec<ProviderClass>,
    pub blocked_provider_classes: Vec<ProviderClass>,
    pub allow_local_only: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl Default for ToolPolicy {
    fn default() -> Self {
        Self {
            read_only: true,
            max_estimated_tokens: 4000,
            requires_approval: false,
            allowed_provider_classes: vec![],
            blocked_provider_classes: vec![],
            allow_local_only: false,
            tags: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolBudget {
    pub max_compact_output_chars: u64,
    pub max_tokens_per_call: u64,
    pub max_calls_per_day: u64,
    pub max_calls_per_session: u64,
}

impl Default for ToolBudget {
    fn default() -> Self {
        Self {
            max_compact_output_chars: 800,
            max_tokens_per_call: 4000,
            max_calls_per_day: 1000,
            max_calls_per_session: 200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ToolContract {
    pub tool_id: ToolId,
    pub display_name: String,
    pub description: String,
    pub policy: ToolPolicy,
    pub budget: ToolBudget,
    pub result_mode: OutputMode,
    pub input_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
}

impl ToolContract {
    pub fn to_mcp_tool(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.tool_id.0,
            "description": self.description,
            "inputSchema": self.input_schema,
        })
    }

    pub fn to_openai_function(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "function",
            "function": {
                "name": self.tool_id.0,
                "description": self.description,
                "parameters": self.input_schema,
            }
        })
    }

    pub fn to_human_docs(&self) -> String {
        let mut doc = format!("# {} ({})\n\n", self.display_name, self.tool_id.0);
        doc.push_str(&format!("{}\n\n", self.description));
        doc.push_str("## Policy\n");
        if self.policy.read_only {
            doc.push_str("- read-only\n");
        }
        if self.policy.allow_local_only {
            doc.push_str("- local-only\n");
        }
        doc.push_str(&format!(
            "- max tokens: {}\n",
            self.policy.max_estimated_tokens
        ));
        doc.push_str(&format!(
            "- max output: {} chars\n",
            self.budget.max_compact_output_chars
        ));
        doc
    }
}

pub struct SchemaForge;

impl SchemaForge {
    pub fn define(
        tool_id: &str,
        display_name: &str,
        description: &str,
        input_properties: serde_json::Value,
        output_properties: serde_json::Value,
    ) -> ToolContract {
        SchemaForge::define_with_required(
            tool_id,
            display_name,
            description,
            input_properties,
            output_properties,
            vec![],
        )
    }

    pub fn define_with_required(
        tool_id: &str,
        display_name: &str,
        description: &str,
        input_properties: serde_json::Value,
        output_properties: serde_json::Value,
        required: Vec<&str>,
    ) -> ToolContract {
        ToolContract {
            tool_id: ToolId::new(tool_id),
            display_name: display_name.to_string(),
            description: description.to_string(),
            policy: ToolPolicy::default(),
            budget: ToolBudget::default(),
            result_mode: OutputMode::Packet,
            input_schema: serde_json::json!({
                "type": "object",
                "properties": input_properties,
                "required": required,
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": output_properties,
            }),
        }
    }
}

pub fn builtin_tools() -> Vec<ToolContract> {
    vec![
        SchemaForge::define_with_required(
            "worker.answer_simple",
            "Answer Simple",
            "Answer a straightforward question with a compact response",
            serde_json::json!({
                "question": { "type": "string", "description": "The question to answer" },
                "context": { "type": "string", "description": "Optional context" }
            }),
            serde_json::json!({
                "answer": { "type": "string" },
                "confidence": { "type": "string", "enum": ["high", "medium", "low", "need_frontier"] }
            }),
            vec!["question"],
        ),
        SchemaForge::define_with_required(
            "worker.summarize_logs",
            "Summarize Logs",
            "Extract key patterns and errors from log output",
            serde_json::json!({
                "logs": { "type": "string", "description": "Log content to analyze" },
                "max_lines": { "type": "integer", "default": 50 }
            }),
            serde_json::json!({
                "root_cause": { "type": "string" },
                "errors": { "type": "array", "items": { "type": "string" } },
                "warnings": { "type": "array", "items": { "type": "string" } },
                "file": { "type": "string" },
                "confidence": { "type": "string" }
            }),
            vec!["logs"],
        ),
        SchemaForge::define_with_required(
            "worker.extract_errors",
            "Extract Errors",
            "Extract only error/warning lines and stack traces",
            serde_json::json!({
                "text": { "type": "string" },
                "max_errors": { "type": "integer", "default": 10 }
            }),
            serde_json::json!({
                "errors": { "type": "array", "items": { "type": "object" } }
            }),
            vec!["text"],
        ),
        SchemaForge::define_with_required(
            "worker.rank_files",
            "Rank Files",
            "Rank files by relevance to a given task description",
            serde_json::json!({
                "task": { "type": "string" },
                "files": { "type": "array", "items": { "type": "string" } }
            }),
            serde_json::json!({
                "rankings": { "type": "array", "items": { "type": "object" } }
            }),
            vec!["task", "files"],
        ),
        SchemaForge::define_with_required(
            "worker.review_diff_tiny",
            "Review Diff Tiny",
            "Review a small diff for obvious issues",
            serde_json::json!({
                "diff": { "type": "string", "description": "Diff content" },
                "max_issues": { "type": "integer", "default": 5 }
            }),
            serde_json::json!({
                "ok": { "type": "boolean" },
                "issues": { "type": "array", "items": { "type": "string" } },
                "severity": { "type": "string", "enum": ["none", "low", "medium", "high"] }
            }),
            vec!["diff"],
        ),
        SchemaForge::define_with_required(
            "worker.compress_context",
            "Compress Context",
            "Compress verbose context into a dense token-efficient form",
            serde_json::json!({
                "context": { "type": "string" },
                "target_tokens": { "type": "integer", "default": 500 }
            }),
            serde_json::json!({
                "compressed": { "type": "string" }
            }),
            vec!["context"],
        ),
    ]
}

pub fn mcp_tools() -> Vec<ToolContract> {
    vec![
        SchemaForge::define_with_required(
            "cortex.submit",
            "Submit Job",
            "Submit an async job to a worker. Returns job_id immediately. Worker completes in background.",
            serde_json::json!({
                "tool": { "type": "string", "description": "Worker tool name" },
                "text": { "type": "string", "description": "Input text" },
                "route_policy": { "type": "string", "default": "auto" },
                "project_id": { "type": "string", "description": "Project identifier", "default": "mcp-session" },
            }),
            serde_json::json!({
                "job_id": { "type": "string" },
                "status": { "type": "string" },
                "poll_after_ms": { "type": "integer" },
            }),
            vec!["tool", "text"],
        ),
        SchemaForge::define_with_required(
            "cortex.status",
            "Job Status",
            "Poll job status. Returns compact progress (<= 250 chars).",
            serde_json::json!({
                "job_id": { "type": "string", "description": "The job ID returned by cortex.submit" },
            }),
            serde_json::json!({
                "job_id": { "type": "string" },
                "state": { "type": "string" },
                "progress": { "type": "string" },
                "created_at": { "type": "string" },
            }),
            vec!["job_id"],
        ),
        SchemaForge::define_with_required(
            "cortex.result",
            "Job Result",
            "Get compact result. Returns not_ready if job still pending.",
            serde_json::json!({
                "job_id": { "type": "string" },
                "detail": { "type": "boolean", "default": false },
            }),
            serde_json::json!({
                "job_id": { "type": "string" },
                "output": { "type": "string" },
                "output_mode": { "type": "string" },
                "status": { "type": "string" },
            }),
            vec!["job_id"],
        ),
        SchemaForge::define_with_required(
            "cortex.run",
            "Run Sync",
            "Run a task synchronously and return result immediately.",
            serde_json::json!({
                "tool": { "type": "string" },
                "text": { "type": "string" },
                "project_id": { "type": "string", "default": "mcp-session" },
            }),
            serde_json::json!({
                "job_id": { "type": "string" },
                "output": { "type": "string" },
            }),
            vec!["tool", "text"],
        ),
        SchemaForge::define_with_required(
            "cortex.batch",
            "Batch Submit",
            "Submit a batch of jobs.",
            serde_json::json!({
                "jobs": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "tool": { "type": "string" },
                            "text": { "type": "string" },
                        },
                        "required": ["tool", "text"],
                    },
                },
            }),
            serde_json::json!({
                "batch_job_ids": { "type": "array", "items": { "type": "string" } },
                "count": { "type": "integer" },
                "status": { "type": "string" },
            }),
            vec!["jobs"],
        ),
        SchemaForge::define_with_required(
            "cortex.resume_context",
            "Resume Context",
            "Get recent job history from previous cortex-partner sessions. Survives restarts.",
            serde_json::json!({
                "project_id": { "type": "string", "description": "Project identifier" },
            }),
            serde_json::json!({
                "project_id": { "type": "string" },
                "recent_jobs": { "type": "array" },
                "message": { "type": "string" },
            }),
            vec!["project_id"],
        ),
        SchemaForge::define_with_required(
            "cortex.write_plan_dry_run",
            "Write Plan Dry Run",
            "Dry-run only. Returns a read-only write safety plan with diff preview, rollback metadata, approval requirements, and audit summary fields. Never writes files and blocks unsafe paths.",
            serde_json::json!({
                "path": { "type": "string", "description": "Target path to evaluate within the project root" },
                "kind": { "type": "string", "enum": ["replace", "patch", "create", "delete"], "default": "replace" },
                "summary": { "type": "string", "description": "Human summary of the requested write" },
                "proposed_text": { "type": "string", "description": "Optional in-memory proposed text for diff preview generation" },
                "max_preview_lines": { "type": "integer", "description": "Optional maximum number of diff preview lines to return", "default": 48, "minimum": 1 },
                "project_root": { "type": "string", "description": "Optional project root to evaluate against", "default": "." },
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "execution_enabled": { "type": "boolean" },
                "write_tools_enabled": { "type": "boolean" },
                "approval_required": { "type": "string" },
                "path_policy_status": { "type": "string" },
                "blocked_reason": { "type": ["string", "null"] },
                "safety_findings": { "type": "array" },
                "plan": { "type": "object", "description": "Includes diff preview, rollback manifest, approval request, and audit summary fields" },
            }),
            vec!["path", "summary"],
        ),
        SchemaForge::define_with_required(
            "cortex.write_executor_decision_dry_run",
            "Write Executor Decision Dry Run",
            "Dry-run only. Returns a read-only executor boundary decision built from a dry-run write plan. Never writes files and never exposes executable write tools over MCP.",
            serde_json::json!({
                "path": { "type": "string", "description": "Target path to evaluate within the project root" },
                "kind": { "type": "string", "enum": ["replace", "patch", "create", "delete"], "default": "replace" },
                "summary": { "type": "string", "description": "Human summary of the requested write" },
                "proposed_text": { "type": "string", "description": "Optional in-memory proposed text for diff preview generation" },
                "max_preview_lines": { "type": "integer", "description": "Optional maximum number of diff preview lines to return", "default": 48, "minimum": 1 },
                "project_root": { "type": "string", "description": "Optional project root to evaluate against", "default": "." },
                "mode": { "type": "string", "enum": ["disabled", "fixture_only", "production_check"], "default": "fixture_only", "description": "Executor decision mode to preview without enabling writes" },
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "execution_enabled": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "executor_mode": { "type": "string" },
                "executor_state": { "type": "string" },
                "fixture_execution_enabled": { "type": "boolean" },
                "production_execution_enabled": { "type": "boolean" },
                "repo_mutation_allowed": { "type": "boolean" },
                "blockers": { "type": "array" },
                "plan": { "type": "object", "description": "The dry-run write plan used to build the executor decision" },
                "decision": { "type": "object", "description": "The executor boundary decision preview" },
            }),
            vec!["path", "summary"],
        ),
        SchemaForge::define(
            "cortex.write_fixture_executor_status",
            "Write Fixture Executor Status",
            "Read-only. Returns the limited fixture executor status without exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "cli_apply_available": { "type": "boolean" },
                "cli_rollback_available": { "type": "boolean" },
                "temp_fixture_root_only": { "type": "boolean" },
                "repo_root_write_allowed": { "type": "boolean" },
                "production_execution_allowed": { "type": "boolean" },
                "status": { "type": "object", "description": "The limited fixture executor status" },
            }),
        ),
        SchemaForge::define(
            "cortex.write_production_guard_status",
            "Write Production Guard Status",
            "Read-only. Returns the hard production write-execution guard status without exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_execute_real_available": { "type": "boolean" },
                "repo_root_write_allowed": { "type": "boolean" },
                "production_executor_status": { "type": "string" },
                "production_attempt_result": { "type": "string" },
                "blockers": { "type": "array" },
                "status": { "type": "object", "description": "The hard production-execution guard status" },
            }),
        ),
        SchemaForge::define(
            "cortex.execute_real_status",
            "Execute Real Status",
            "Read-only. Returns the disabled Execute Real status and blockers without exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "execute_real_status": { "type": "string" },
                "execute_real_available": { "type": "boolean" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_root_mutation_allowed": { "type": "boolean" },
                "write_tools_enabled": { "type": "boolean" },
                "primary_reason": { "type": "string" },
                "required_blockers": { "type": "array" },
                "no_action_control": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "status": { "type": "object", "description": "The disabled Execute Real status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.approval_issuer_status",
            "Approval Issuer Status",
            "Read-only. Returns the draft-only production approval issuer status without exposing issuance, signing, or executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "approval_issuer_status": { "type": "string" },
                "approval_issuer_available": { "type": "boolean" },
                "production_token_issuance_available": { "type": "boolean" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "no_token_issued": { "type": "boolean" },
                "no_signature_created": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "status": { "type": "object", "description": "The draft-only production approval issuer status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.signing_policy_status",
            "Signing Policy Status",
            "Read-only. Returns the modeled-but-not-configured production signing policy status without exposing key material, signatures, or executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "signing_policy_status": { "type": "string" },
                "signing_available": { "type": "boolean" },
                "signature_required": { "type": "boolean" },
                "key_source_required": { "type": "boolean" },
                "operator_identity_required": { "type": "boolean" },
                "timestamp_required": { "type": "boolean" },
                "proof_binding_required": { "type": "boolean" },
                "production_signature_available": { "type": "boolean" },
                "private_key_material_configured": { "type": "boolean" },
                "key_files_read": { "type": "boolean" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "no_signature_created": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "status": { "type": "object", "description": "The modeled-but-not-configured production signing policy status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.recovery_snapshot_status",
            "Recovery Snapshot Status",
            "Read-only. Returns the modeled-but-disabled recovery snapshot status without exposing capture, restore, rollback, or executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "recovery_snapshot_status": { "type": "string" },
                "snapshot_capture_available": { "type": "boolean" },
                "restore_available": { "type": "boolean" },
                "repo_root_snapshot_allowed": { "type": "boolean" },
                "required_snapshot_types": { "type": "array" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "no_snapshot_captured": { "type": "boolean" },
                "target_files_copied": { "type": "boolean" },
                "repo_mutation_detected": { "type": "boolean" },
                "no_restore_performed": { "type": "boolean" },
                "status": { "type": "object", "description": "The modeled-but-disabled recovery snapshot status metadata" },
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.recovery_restore_validation",
            "Recovery Restore Validation",
            "Read-only. Validates recovery restore prerequisites from provided JSON status inputs without capturing snapshots, restoring repo files, rolling back writes, or exposing executable write tools over MCP.",
            serde_json::json!({
                "preflight_json": { "type": "string", "description": "Repo executor preflight JSON" },
                "recovery_plan_json": { "type": "string", "description": "Repo executor recovery plan JSON" },
                "snapshot_status_json": { "type": "string", "description": "Recovery snapshot status JSON" }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "recovery_restore_validation_status": { "type": "string" },
                "recovery_status": { "type": "string" },
                "recovery_snapshot_status": { "type": "string" },
                "snapshot_capture_available": { "type": "boolean" },
                "restore_available": { "type": "boolean" },
                "repo_root_snapshot_allowed": { "type": "boolean" },
                "recovery_plan_ready": { "type": "boolean" },
                "restore_allowed": { "type": "boolean" },
                "no_restore_performed": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "required_blockers": { "type": "array" },
                "status": { "type": "object", "description": "The recovery restore validation metadata" },
            }),
            vec![
                "preflight_json",
                "recovery_plan_json",
                "snapshot_status_json",
            ],
        ),
        SchemaForge::define(
            "cortex.production_audit_ledger_status",
            "Production Audit Ledger Status",
            "Read-only. Returns the modeled-but-disabled production audit ledger status without writing audit events, exporting ledger data, or exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_audit_ledger_status": { "type": "string" },
                "production_audit_write_available": { "type": "boolean" },
                "required_event_kinds": { "type": "array" },
                "tamper_evidence_required": { "type": "boolean" },
                "append_only_required": { "type": "boolean" },
                "external_export_required": { "type": "boolean" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "no_production_audit_written": { "type": "boolean" },
                "existing_audit_paths_are_non_production": { "type": "boolean" },
                "repo_mutation_detected": { "type": "boolean" },
                "status": { "type": "object", "description": "The modeled-but-disabled production audit ledger status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.patch_application_status",
            "Patch Application Status",
            "Read-only. Returns the design-only patch application status without applying patches, writing files, or exposing executable patch tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "patch_application_status": { "type": "string" },
                "apply_available": { "type": "boolean" },
                "no_patch_applied": { "type": "boolean" },
                "supported_patch_formats": { "type": "array" },
                "required_checks": { "type": "array" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "repo_mutation_detected": { "type": "boolean" },
                "status": { "type": "object", "description": "The design-only patch application status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.write_readiness_decision",
            "Write Readiness Decision",
            "Read-only. Returns the final not-ready write readiness decision without enabling writes, applying patches, or exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "write_readiness_status": { "type": "string" },
                "enablement_allowed": { "type": "boolean" },
                "execute_real_status": { "type": "string" },
                "repo_executor_design_status": { "type": "string" },
                "repo_executor_gate_status": { "type": "string" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_root_mutation_allowed": { "type": "boolean" },
                "approval_issuer_status": { "type": "string" },
                "signing_policy_status": { "type": "string" },
                "validation_chain_status": { "type": "string" },
                "recovery_snapshot_status": { "type": "string" },
                "production_audit_ledger_status": { "type": "string" },
                "patch_application_status": { "type": "string" },
                "proof_health_status": { "type": "string" },
                "proof_health_write_tools_enabled": { "type": "boolean" },
                "proof_health_mcp_executable_write_tools": { "type": "boolean" },
                "remaining_blockers": { "type": "array" },
                "next_required_human_decision": { "type": "string" },
                "status": { "type": "object", "description": "The write readiness decision metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.write_readiness_freeze_status",
            "Write Readiness Freeze Status",
            "Read-only. Returns the final write readiness freeze packet without enabling writes, applying patches, or exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "write_readiness_status": { "type": "string" },
                "enablement_allowed": { "type": "boolean" },
                "execute_real_disabled": { "type": "boolean" },
                "repo_root_execution_disabled": { "type": "boolean" },
                "approval_issuer_draft_only": { "type": "boolean" },
                "signing_policy_not_configured": { "type": "boolean" },
                "validation_chain_blocked_by_design": { "type": "boolean" },
                "recovery_snapshot_not_enabled": { "type": "boolean" },
                "production_audit_ledger_not_enabled": { "type": "boolean" },
                "patch_application_design_only": { "type": "boolean" },
                "explicit_enablement_missing": { "type": "boolean" },
                "final_write_decision_required": { "type": "boolean" },
                "future_enablement_requires_new_approval": { "type": "boolean" },
                "proof_health_status": { "type": "string" },
                "proof_health_write_tools_enabled": { "type": "boolean" },
                "proof_health_mcp_executable_write_tools": { "type": "boolean" },
                "blockers": { "type": "array" },
                "recommended_next_decision": { "type": "string" },
                "human_decision_options": { "type": "array" },
                "status": { "type": "object", "description": "The write readiness freeze metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.architecture_next_status",
            "Architecture Next Status",
            "Read-only. Returns the next safe architecture-only work plan without enabling writes, publishing releases, moving tags, calling live providers, or exposing executable write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "architecture_next_status": { "type": "string" },
                "continuous_architecture_work_allowed": { "type": "boolean" },
                "irreversible_actions_blocked": { "type": "boolean" },
                "release_actions_blocked": { "type": "boolean" },
                "live_provider_actions_blocked": { "type": "boolean" },
                "production_write_actions_blocked": { "type": "boolean" },
                "proof_health_status": { "type": "string" },
                "write_readiness_status": { "type": "string" },
                "write_readiness_freeze_status": { "type": "string" },
                "remaining_blockers": { "type": "array" },
                "next_safe_work_items": { "type": "array" },
                "blocked_irreversible_work_items": { "type": "array" },
                "docs_references": { "type": "array" },
                "status": { "type": "object", "description": "The architecture-next metadata" },
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.approval_validation_chain",
            "Approval Validation Chain",
            "Read-only. Validates the approval and signing chain from provided JSON status inputs without issuing tokens, signing approvals, executing writes, or exposing executable write tools over MCP.",
            serde_json::json!({
                "preflight_json": { "type": "string", "description": "Repo executor preflight JSON" },
                "ceremony_json": { "type": "string", "description": "Operator approval ceremony JSON" },
                "issuer_json": { "type": "string", "description": "Approval issuer status JSON" },
                "signing_json": { "type": "string", "description": "Signing policy status JSON" },
                "recovery_json": { "type": "string", "description": "Repo executor recovery plan JSON" },
                "proof_health_json": { "type": "string", "description": "Proof health JSON" }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "validation_status": { "type": "string" },
                "token_valid": { "type": "boolean" },
                "signature_valid": { "type": "boolean" },
                "production_execution_allowed": { "type": "boolean" },
                "no_token_issued": { "type": "boolean" },
                "no_signature_created": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "required_blockers": { "type": "array" },
                "status": { "type": "object", "description": "The approval validation chain metadata" },
            }),
            vec![
                "preflight_json",
                "ceremony_json",
                "issuer_json",
                "signing_json",
                "recovery_json",
                "proof_health_json",
            ],
        ),
        SchemaForge::define(
            "cortex.validation_chain_status",
            "Validation Chain Status",
            "Read-only. Returns the blocked-by-design validation-chain architecture status without running write validation, executing writes, or exposing executable validation tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "validation_chain_status": { "type": "string" },
                "validation_passed": { "type": "boolean" },
                "required_checks": { "type": "array" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "repo_mutation_detected": { "type": "boolean" },
                "no_write_performed": { "type": "boolean" },
                "status": { "type": "object", "description": "The validation-chain architecture status metadata" },
            }),
        ),
        SchemaForge::define(
            "cortex.explicit_enablement_status",
            "Explicit Enablement Status",
            "Read-only. Returns the explicit-enablement architecture status without enabling Execute Real, authorizing repo-root execution, or exposing executable enablement tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "explicit_enablement_status": { "type": "string" },
                "enablement_allowed": { "type": "boolean" },
                "execute_real_allowed": { "type": "boolean" },
                "repo_root_execution_allowed": { "type": "boolean" },
                "execute_real_status": { "type": "string" },
                "repo_executor_design_status": { "type": "string" },
                "repo_executor_gate_status": { "type": "string" },
                "approval_issuer_status": { "type": "string" },
                "signing_policy_status": { "type": "string" },
                "validation_chain_status": { "type": "string" },
                "recovery_snapshot_status": { "type": "string" },
                "production_audit_ledger_status": { "type": "string" },
                "patch_application_status": { "type": "string" },
                "required_prerequisites": { "type": "array" },
                "primary_blocker": { "type": "string" },
                "required_blockers": { "type": "array" },
                "status": { "type": "object", "description": "The explicit-enablement architecture status metadata" },
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.write_approval_preview",
            "Write Approval Preview",
            "Preview-only. Returns a fixture-only approval token decision from executor decision JSON. Never authorizes production writes and never persists approval state over MCP.",
            serde_json::json!({
                "decision_json": { "type": "string", "description": "Write executor decision JSON to preview for fixture-only approval issuance" },
                "scope": { "type": "string", "enum": ["fixture_only", "production"], "default": "fixture_only" },
                "ttl_seconds": { "type": "integer", "default": 300, "minimum": 1 },
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_allowed": { "type": "boolean" },
                "production_approval_available": { "type": "boolean" },
                "fixture_only": { "type": "boolean" },
                "decision": { "type": "object", "description": "The read-only approval issue decision preview" },
            }),
            vec!["decision_json"],
        ),
        SchemaForge::define(
            "cortex.write_audit_status",
            "Write Audit Status",
            "Read-only. Returns persistent preview and fixture write-audit ledger status without exposing executable write tools.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_event_insert_available": { "type": "boolean" },
                "summary": { "type": "object", "description": "Persistent write audit ledger summary" },
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.write_recovery_preview",
            "Write Recovery Preview",
            "Preview-only. Returns a fixture-only recovery packet from write execution JSON. Never performs rollback or production recovery over MCP.",
            serde_json::json!({
                "execution_json": { "type": "string", "description": "Fixture-only write execution JSON to preview as a recovery packet" },
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_recovery_supported": { "type": "boolean" },
                "packet": { "type": "object", "description": "Fixture-only recovery packet preview" },
            }),
            vec!["execution_json"],
        ),
        SchemaForge::define(
            "cortex.write_preflight_preview",
            "Write Preflight Preview",
            "Preview-only. Classifies limited executor preflight readiness from plan or decision metadata. Never executes writes, never enables production execution, and never mutates repo files.",
            serde_json::json!({
                "plan_json": { "type": "string", "description": "Optional write plan JSON to classify for limited executor preflight" },
                "decision_json": { "type": "string", "description": "Optional write executor decision JSON to classify for limited executor preflight" },
                "approval_json": { "type": "string", "description": "Optional write approval issue JSON to attach fixture-only approval metadata" },
                "recovery_json": { "type": "string", "description": "Optional write recovery packet JSON to attach fixture-only recovery metadata" },
                "fixture_root": { "type": "string", "description": "Optional explicit fixture root path used to classify fixture availability" },
                "repo_root": { "type": "string", "description": "Optional repo root used when decision_json is provided", "default": "." }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_execution_allowed": { "type": "boolean" },
                "repo_mutation_allowed": { "type": "boolean" },
                "preflight": { "type": "object", "description": "The limited executor preflight preview decision" }
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.write_confirmation_preview",
            "Write Confirmation Preview",
            "Preview-only. Evaluates staged confirmation from preflight JSON and an optional exact phrase. Never authorizes production execution and never mutates repo files.",
            serde_json::json!({
                "preflight_json": { "type": "string", "description": "Write preflight JSON to evaluate for staged confirmation" },
                "phrase": { "type": "string", "description": "Optional exact confirmation phrase for the fixture-only drill" }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_execution_allowed": { "type": "boolean" },
                "repo_mutation_allowed": { "type": "boolean" },
                "fixture_drill_allowed": { "type": "boolean" },
                "confirmation": { "type": "object", "description": "The staged confirmation preview decision" }
            }),
            vec!["preflight_json"],
        ),
        SchemaForge::define(
            "cortex.write_recovery_drill_status",
            "Write Recovery Drill Status",
            "Read-only. Reports fixture-only recovery drill readiness and audit counters without exposing executable write tools.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "production_execution_allowed": { "type": "boolean" },
                "repo_mutation_allowed": { "type": "boolean" },
                "status": { "type": "object", "description": "Fixture-only recovery drill status summary" }
            }),
        ),
        SchemaForge::define(
            "cortex.repo_executor_status",
            "Repo Executor Status",
            "Read-only. Returns the repo-root executor design gate status without exposing executable repo-root write tools over MCP.",
            serde_json::json!({}),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_root_mutation_allowed": { "type": "boolean" },
                "status": { "type": "object", "description": "Repo-root executor design-gate status" }
            }),
        ),
        SchemaForge::define_with_required(
            "cortex.repo_executor_preflight_preview",
            "Repo Executor Preflight Preview",
            "Preview-only. Returns the repo-root executor preflight design gate classification without enabling repo-root writes over MCP.",
            serde_json::json!({
                "target": { "type": "string", "description": "Target path to evaluate within the repo root" },
                "operation": { "type": "string", "enum": ["replace_file", "create_file"], "description": "Repo-root operation shape to preview" },
                "project_root": { "type": "string", "description": "Optional repo root to evaluate against", "default": "." },
                "proposed_text": { "type": "string", "description": "Optional in-memory text used to build the underlying dry-run write plan" },
                "max_preview_lines": { "type": "integer", "default": 48, "minimum": 1 }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_root_mutation_allowed": { "type": "boolean" },
                "production_execution_enabled": { "type": "boolean" },
                "preflight": { "type": "object", "description": "Repo-root executor preflight preview" }
            }),
            vec!["target", "operation"],
        ),
        SchemaForge::define_with_required(
            "cortex.repo_executor_approval_preview",
            "Repo Executor Approval Preview",
            "Preview-only. Returns the repo-root approval design gate decision from repo-root preflight JSON and an optional approval artifact. Never enables repo-root execution over MCP.",
            serde_json::json!({
                "preflight_json": { "type": "string", "description": "Repo-root executor preflight JSON to evaluate" },
                "approval_json": { "type": "string", "description": "Optional repo-root or fixture approval JSON to classify" }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_execution_allowed": { "type": "boolean" },
                "approval": { "type": "object", "description": "Repo-root approval preview decision" }
            }),
            vec!["preflight_json"],
        ),
        SchemaForge::define_with_required(
            "cortex.repo_executor_recovery_requirements",
            "Repo Executor Recovery Requirements",
            "Preview-only. Returns the repo-root recovery requirement model from repo-root preflight JSON. Never creates snapshots, never reads secret files, and never enables repo-root execution over MCP.",
            serde_json::json!({
                "preflight_json": { "type": "string", "description": "Repo-root executor preflight JSON to evaluate" }
            }),
            serde_json::json!({
                "dry_run_only": { "type": "boolean" },
                "mcp_executable_write_tools": { "type": "boolean" },
                "repo_root_execution_enabled": { "type": "boolean" },
                "repo_root_mutation_allowed": { "type": "boolean" },
                "recovery": { "type": "object", "description": "Repo-root recovery requirements preview" }
            }),
            vec!["preflight_json"],
        ),
    ]
}

pub fn advertised_mcp_tools() -> Vec<ToolContract> {
    const ADVERTISED_TOOL_IDS: [&str; 8] = [
        "cortex.submit",
        "cortex.status",
        "cortex.result",
        "cortex.run",
        "cortex.batch",
        "cortex.resume_context",
        "cortex.write_plan_dry_run",
        "cortex.write_executor_decision_dry_run",
    ];

    mcp_tools()
        .into_iter()
        .filter(|tool| ADVERTISED_TOOL_IDS.contains(&tool.tool_id.0.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn required_fields(tool: &ToolContract) -> Vec<String> {
        tool.input_schema["required"]
            .as_array()
            .expect("required must be an array")
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .expect("required entries must be strings")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn test_tool_to_mcp_schema() {
        let tool = &builtin_tools()[0];
        let mcp = tool.to_mcp_tool();
        assert_eq!(mcp["name"], "worker.answer_simple");
        assert!(mcp["inputSchema"]["properties"]["question"]["type"] == "string");
    }

    #[test]
    fn test_tool_to_openai_function() {
        let tool = &builtin_tools()[0];
        let func = tool.to_openai_function();
        assert_eq!(func["type"], "function");
        assert_eq!(func["function"]["name"], "worker.answer_simple");
    }

    #[test]
    fn test_tool_human_docs() {
        let tool = &builtin_tools()[0];
        let docs = tool.to_human_docs();
        assert!(docs.contains("Answer Simple"));
        assert!(docs.contains("read-only"));
    }

    #[test]
    fn test_all_builtin_tools_have_schemas() {
        let tools = builtin_tools();
        assert_eq!(tools.len(), 6);
        for tool in &tools {
            assert!(tool.input_schema.is_object());
            assert!(tool.output_schema.is_object());
        }
    }

    #[test]
    fn test_mcp_tools_count_and_names() {
        let tools = mcp_tools();
        let names: Vec<&str> = tools.iter().map(|t| t.tool_id.0.as_str()).collect();
        assert!(tools.len() >= 6);
        assert!(names.contains(&"cortex.submit"));
        assert!(names.contains(&"cortex.status"));
        assert!(names.contains(&"cortex.result"));
        assert!(names.contains(&"cortex.run"));
        assert!(names.contains(&"cortex.batch"));
        assert!(names.contains(&"cortex.resume_context"));
        assert!(names.contains(&"cortex.execute_real_status"));
        assert!(names.contains(&"cortex.approval_issuer_status"));
        assert!(names.contains(&"cortex.signing_policy_status"));
        assert!(names.contains(&"cortex.recovery_snapshot_status"));
        assert!(names.contains(&"cortex.recovery_restore_validation"));
        assert!(names.contains(&"cortex.production_audit_ledger_status"));
        assert!(names.contains(&"cortex.patch_application_status"));
        assert!(names.contains(&"cortex.write_readiness_decision"));
        assert!(names.contains(&"cortex.write_readiness_freeze_status"));
        assert!(names.contains(&"cortex.architecture_next_status"));
        assert!(names.contains(&"cortex.approval_validation_chain"));
        assert!(names.contains(&"cortex.validation_chain_status"));
        assert!(names.contains(&"cortex.explicit_enablement_status"));
        assert!(names.contains(&"cortex.repo_executor_status"));
        assert!(names.contains(&"cortex.repo_executor_preflight_preview"));
        assert!(names.contains(&"cortex.repo_executor_approval_preview"));
        assert!(names.contains(&"cortex.repo_executor_recovery_requirements"));
    }

    #[test]
    fn test_mcp_tools_have_required_fields() {
        let tools = mcp_tools();
        for tool in &tools {
            assert!(
                tool.input_schema.is_object(),
                "{} should define input schema",
                tool.tool_id.0
            );
            assert!(
                tool.output_schema.is_object(),
                "{} should define output schema",
                tool.tool_id.0
            );
            assert!(
                tool.input_schema["required"].is_array(),
                "{} should expose required array",
                tool.tool_id.0
            );
        }
    }

    #[test]
    fn test_advertised_mcp_tools_count_and_names() {
        let tools = advertised_mcp_tools();
        let names: Vec<&str> = tools.iter().map(|t| t.tool_id.0.as_str()).collect();

        assert_eq!(tools.len(), 8);
        assert_eq!(
            names,
            vec![
                "cortex.submit",
                "cortex.status",
                "cortex.result",
                "cortex.run",
                "cortex.batch",
                "cortex.resume_context",
                "cortex.write_plan_dry_run",
                "cortex.write_executor_decision_dry_run",
            ]
        );
    }

    #[test]
    fn test_builtin_tools_have_required_fields() {
        let tools = builtin_tools();
        for tool in &tools {
            let required = required_fields(tool);
            assert!(
                !required.is_empty(),
                "{} should require input",
                tool.tool_id.0
            );
        }
    }

    #[test]
    fn test_mcp_required_fields_specific() {
        let tools = mcp_tools();

        let required_of = |name: &str| {
            required_fields(
                tools
                    .iter()
                    .find(|tool| tool.tool_id.0 == name)
                    .expect("tool must exist"),
            )
        };

        assert_eq!(required_of("cortex.submit"), vec!["tool", "text"]);
        assert_eq!(required_of("cortex.status"), vec!["job_id"]);
        assert_eq!(required_of("cortex.result"), vec!["job_id"]);
        assert_eq!(required_of("cortex.run"), vec!["tool", "text"]);
        assert_eq!(required_of("cortex.batch"), vec!["jobs"]);
        assert_eq!(required_of("cortex.resume_context"), vec!["project_id"]);
        assert_eq!(
            required_of("cortex.repo_executor_preflight_preview"),
            vec!["target", "operation"]
        );
        assert_eq!(
            required_of("cortex.repo_executor_approval_preview"),
            vec!["preflight_json"]
        );
        assert_eq!(
            required_of("cortex.repo_executor_recovery_requirements"),
            vec!["preflight_json"]
        );
    }

    #[test]
    fn test_builtin_required_fields_specific() {
        let tools = builtin_tools();

        let required_of = |name: &str| {
            required_fields(
                tools
                    .iter()
                    .find(|tool| tool.tool_id.0 == name)
                    .expect("tool must exist"),
            )
        };

        assert_eq!(required_of("worker.answer_simple"), vec!["question"]);
        assert_eq!(required_of("worker.summarize_logs"), vec!["logs"]);
        assert_eq!(required_of("worker.extract_errors"), vec!["text"]);
        assert_eq!(required_of("worker.rank_files"), vec!["task", "files"]);
        assert_eq!(required_of("worker.review_diff_tiny"), vec!["diff"]);
        assert_eq!(required_of("worker.compress_context"), vec!["context"]);
    }
}
