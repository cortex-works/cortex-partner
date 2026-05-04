#![allow(dead_code)]

use cortex_core::{
    tool_broker::{
        ProjectRoot, ToolBrokerConfig, ToolExecutionStatus, ToolId, ToolRequest,
        execute_local_readonly_tool_request,
    },
    tool_call_contract::{
        PartnerToolCallDecision, PartnerToolCallRequest, PartnerToolCallResult,
        PartnerToolCallStatus, denied_partner_tool_result, evaluate_tool_id_for_contract,
        is_write_like_tool_id,
    },
    valve::hash_input,
};
use cortex_storage::db::Database;
use cortex_storage::db::ToolInvocationStore;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolInvocationPolicy {
    pub allowed_tools: Vec<String>,
    pub max_tool_calls: usize,
    pub max_output_chars: usize,
    pub require_project_root: bool,
    pub deny_shell: bool,
    pub deny_write: bool,
    pub audit_required: bool,
    pub allow_git_tools: bool,
}

impl Default for ToolInvocationPolicy {
    fn default() -> Self {
        Self {
            allowed_tools: vec![],
            max_tool_calls: 0,
            max_output_chars: 1200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        }
    }
}

pub struct ToolInvocationController<'a> {
    audit_store: ToolInvocationStore<'a>,
    broker_config: ToolBrokerConfig,
}

impl<'a> ToolInvocationController<'a> {
    pub fn new(db: &'a Database) -> Self {
        Self {
            audit_store: ToolInvocationStore::new(db.conn()),
            broker_config: ToolBrokerConfig::default(),
        }
    }

    pub fn evaluate_request(
        &self,
        request: &PartnerToolCallRequest,
        policy: &ToolInvocationPolicy,
    ) -> PartnerToolCallDecision {
        let base = evaluate_tool_id_for_contract(request);
        if !base.allowed {
            return base;
        }

        if policy.max_tool_calls == 0 {
            return PartnerToolCallDecision {
                call_id: request.call_id.clone(),
                allowed: false,
                reason: "max_tool_calls is zero".to_string(),
                policy_code: "DENY_MAX_TOOL_CALLS_ZERO".to_string(),
                capped: false,
                audit_required: policy.audit_required,
            };
        }

        if policy.require_project_root && request.project_root.trim().is_empty() {
            return PartnerToolCallDecision {
                call_id: request.call_id.clone(),
                allowed: false,
                reason: "project root is required".to_string(),
                policy_code: "DENY_MISSING_PROJECT_ROOT".to_string(),
                capped: false,
                audit_required: policy.audit_required,
            };
        }

        if !policy.allowed_tools.is_empty() && !policy.allowed_tools.contains(&request.tool_id) {
            return PartnerToolCallDecision {
                call_id: request.call_id.clone(),
                allowed: false,
                reason: "tool not allowed by policy".to_string(),
                policy_code: "DENY_TOOL_NOT_ALLOWED".to_string(),
                capped: false,
                audit_required: policy.audit_required,
            };
        }

        if request.tool_id == "git.diff_summary" && !policy.allow_git_tools {
            return PartnerToolCallDecision {
                call_id: request.call_id.clone(),
                allowed: false,
                reason: "git tools denied by policy".to_string(),
                policy_code: "DENY_GIT_TOOL".to_string(),
                capped: false,
                audit_required: policy.audit_required,
            };
        }

        if (policy.deny_shell || policy.deny_write) && is_write_like_tool_id(&request.tool_id) {
            return PartnerToolCallDecision {
                call_id: request.call_id.clone(),
                allowed: false,
                reason: "shell/write-like tools are forbidden".to_string(),
                policy_code: "DENY_WRITE_OR_SHELL".to_string(),
                capped: false,
                audit_required: policy.audit_required,
            };
        }

        PartnerToolCallDecision {
            call_id: request.call_id.clone(),
            allowed: true,
            reason: "allowed_by_policy".to_string(),
            policy_code: "ALLOW_POLICY".to_string(),
            capped: request.max_output_chars > policy.max_output_chars,
            audit_required: policy.audit_required,
        }
    }

    pub fn execute_if_allowed(
        &self,
        request: &PartnerToolCallRequest,
        decision: &PartnerToolCallDecision,
        policy: &ToolInvocationPolicy,
    ) -> PartnerToolCallResult {
        if !decision.allowed {
            return denied_partner_tool_result(request, "pending", &decision.reason);
        }

        let effective_max = request.max_output_chars.min(policy.max_output_chars.max(1));
        let broker_request = ToolRequest {
            request_id: request.call_id.clone(),
            tool_id: ToolId(request.tool_id.clone()),
            project_id: request.project_id.clone(),
            project_root: ProjectRoot(request.project_root.clone()),
            caller: format!("partner:{}", request.partner_id),
            args_json: request.args_json.clone(),
            max_output_chars: effective_max,
        };

        match execute_local_readonly_tool_request(&broker_request, &self.broker_config) {
            Ok(result) => {
                let status = match result.status {
                    ToolExecutionStatus::Ok => PartnerToolCallStatus::Ok,
                    ToolExecutionStatus::Denied => PartnerToolCallStatus::Denied,
                    ToolExecutionStatus::Error => PartnerToolCallStatus::Error,
                };
                PartnerToolCallResult {
                    call_id: request.call_id.clone(),
                    status,
                    tool_id: request.tool_id.clone(),
                    output_hash: result.output_hash,
                    output_preview: result.output_preview,
                    output_json: result.output_json,
                    audit_id: "pending".to_string(),
                    latency_ms: result.latency_ms,
                }
            }
            Err(error) => PartnerToolCallResult {
                call_id: request.call_id.clone(),
                status: PartnerToolCallStatus::Error,
                tool_id: request.tool_id.clone(),
                output_hash: None,
                output_preview: error.to_string(),
                output_json: serde_json::json!({"error": error.to_string()}),
                audit_id: "pending".to_string(),
                latency_ms: 0,
            },
        }
    }

    pub fn audit_result(
        &self,
        request: &PartnerToolCallRequest,
        decision: &PartnerToolCallDecision,
        result: &mut PartnerToolCallResult,
    ) -> anyhow::Result<()> {
        let audit_id = uuid::Uuid::new_v4().to_string();
        let status = match result.status {
            PartnerToolCallStatus::Ok => "ok",
            PartnerToolCallStatus::Denied => "denied",
            PartnerToolCallStatus::Error => "error",
        };

        let policy_decision = format!("{}:{}", decision.policy_code, decision.reason);
        let input_hash = hash_input(&request.args_json.to_string());
        let metadata_json = serde_json::json!({
            "plan_id": request.plan_id,
            "assignment_id": request.assignment_id,
            "arena_case_id": request.arena_case_id,
        })
        .to_string();

        self.audit_store.insert_invocation(
            &audit_id,
            &request.project_id,
            &request.tool_id,
            &format!("partner:{}", request.partner_id),
            status,
            Some(&input_hash),
            result.output_hash.as_deref(),
            Some(&result.output_preview),
            &policy_decision,
            result.latency_ms as i64,
            &metadata_json,
        )?;

        result.audit_id = audit_id;
        Ok(())
    }

    pub fn invoke(
        &self,
        request: &PartnerToolCallRequest,
        policy: &ToolInvocationPolicy,
    ) -> anyhow::Result<PartnerToolCallResult> {
        let decision = self.evaluate_request(request, policy);
        let mut result = self.execute_if_allowed(request, &decision, policy);
        self.audit_result(request, &decision, &mut result)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::{ToolInvocationController, ToolInvocationPolicy};
    use cortex_core::tool_call_contract::{PartnerToolCallRequest, PartnerToolCallStatus};
    use cortex_storage::{db::Database, db::ToolInvocationStore};

    fn sample_request(tool_id: &str, root: &std::path::Path) -> PartnerToolCallRequest {
        PartnerToolCallRequest {
            call_id: uuid::Uuid::new_v4().to_string(),
            plan_id: Some("plan-1".to_string()),
            assignment_id: Some("asgn-1".to_string()),
            arena_case_id: None,
            partner_id: "mock:mock-model".to_string(),
            tool_id: tool_id.to_string(),
            project_id: "proj-1".to_string(),
            project_root: root.to_string_lossy().to_string(),
            args_json: serde_json::json!({"path": "README.md"}),
            reason: "test".to_string(),
            max_output_chars: 500,
        }
    }

    fn make_temp_root() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("cortex-phase111-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn allowed_read_file_invokes_tool() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        std::fs::write(root.join("README.md"), "hello from controller").unwrap();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["project.read_file_excerpt".to_string()],
            max_tool_calls: 1,
            max_output_chars: 200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let request = sample_request("project.read_file_excerpt", &root);
        let result = controller.invoke(&request, &policy).unwrap();
        assert_eq!(result.status, PartnerToolCallStatus::Ok);
        assert!(result.output_hash.is_some());
        assert!(!result.audit_id.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn denied_unknown_tool_audited() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["project.read_file_excerpt".to_string()],
            max_tool_calls: 1,
            max_output_chars: 200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let request = sample_request("worker.answer_simple", &root);
        let result = controller.invoke(&request, &policy).unwrap();
        assert_eq!(result.status, PartnerToolCallStatus::Denied);

        let rows = ToolInvocationStore::new(db.conn()).list_recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "denied");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn denied_git_when_allow_git_tools_false() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["git.diff_summary".to_string()],
            max_tool_calls: 1,
            max_output_chars: 200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let request = sample_request("git.diff_summary", &root);
        let result = controller.invoke(&request, &policy).unwrap();
        assert_eq!(result.status, PartnerToolCallStatus::Denied);
        assert!(result.output_preview.contains("git tools denied"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn output_cap_enforced() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        std::fs::write(root.join("README.md"), "abcdefghijklmnopqrstuvwxyz").unwrap();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["project.read_file_excerpt".to_string()],
            max_tool_calls: 1,
            max_output_chars: 8,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let mut request = sample_request("project.read_file_excerpt", &root);
        request.max_output_chars = 200;
        let result = controller.invoke(&request, &policy).unwrap();
        let content = result.output_json["content"].as_str().unwrap_or_default();
        assert!(content.chars().count() <= 8);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn path_traversal_denied_and_audited() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["project.read_file_excerpt".to_string()],
            max_tool_calls: 1,
            max_output_chars: 200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let mut request = sample_request("project.read_file_excerpt", &root);
        request.args_json = serde_json::json!({"path": "../secret"});
        let result = controller.invoke(&request, &policy).unwrap();
        assert_eq!(result.status, PartnerToolCallStatus::Error);

        let rows = ToolInvocationStore::new(db.conn()).list_recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "error");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn audit_row_has_hash_and_preview_only() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let root = make_temp_root();
        std::fs::write(root.join("README.md"), "hash me").unwrap();
        let controller = ToolInvocationController::new(&db);
        let policy = ToolInvocationPolicy {
            allowed_tools: vec!["project.read_file_excerpt".to_string()],
            max_tool_calls: 1,
            max_output_chars: 200,
            require_project_root: true,
            deny_shell: true,
            deny_write: true,
            audit_required: true,
            allow_git_tools: false,
        };

        let request = sample_request("project.read_file_excerpt", &root);
        let _ = controller.invoke(&request, &policy).unwrap();
        let row = ToolInvocationStore::new(db.conn())
            .list_recent(10)
            .unwrap()
            .remove(0);
        assert!(row.input_hash.is_some());
        assert!(row.output_preview.is_some());
        assert!(!row.metadata_json.contains("README.md"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
