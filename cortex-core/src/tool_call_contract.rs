use serde::{Deserialize, Serialize};

use crate::tool_broker::is_local_readonly_tool_id;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PartnerToolCallRequest {
    pub call_id: String,
    pub plan_id: Option<String>,
    pub assignment_id: Option<String>,
    pub arena_case_id: Option<String>,
    pub partner_id: String,
    pub tool_id: String,
    pub project_id: String,
    pub project_root: String,
    pub args_json: serde_json::Value,
    pub reason: String,
    pub max_output_chars: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PartnerToolCallDecision {
    pub call_id: String,
    pub allowed: bool,
    pub reason: String,
    pub policy_code: String,
    pub capped: bool,
    pub audit_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PartnerToolCallStatus {
    Ok,
    Denied,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PartnerToolCallResult {
    pub call_id: String,
    pub status: PartnerToolCallStatus,
    pub tool_id: String,
    pub output_hash: Option<String>,
    pub output_preview: String,
    pub output_json: serde_json::Value,
    pub audit_id: String,
    pub latency_ms: u64,
}

pub fn is_write_like_tool_id(tool_id: &str) -> bool {
    let lower = tool_id.to_ascii_lowercase();
    lower.contains("write")
        || lower.contains("delete")
        || lower.contains("shell")
        || lower.contains("exec")
        || lower.contains("remove")
}

pub fn evaluate_tool_id_for_contract(request: &PartnerToolCallRequest) -> PartnerToolCallDecision {
    if is_write_like_tool_id(&request.tool_id) {
        return PartnerToolCallDecision {
            call_id: request.call_id.clone(),
            allowed: false,
            reason: "write-like or shell-like tool ids are forbidden".to_string(),
            policy_code: "DENY_WRITE_OR_SHELL".to_string(),
            capped: false,
            audit_required: true,
        };
    }

    if !is_local_readonly_tool_id(&request.tool_id) {
        return PartnerToolCallDecision {
            call_id: request.call_id.clone(),
            allowed: false,
            reason: "tool id is not in the canonical local read-only catalog".to_string(),
            policy_code: "DENY_UNKNOWN_TOOL".to_string(),
            capped: false,
            audit_required: true,
        };
    }

    PartnerToolCallDecision {
        call_id: request.call_id.clone(),
        allowed: true,
        reason: "tool id accepted by canonical read-only catalog".to_string(),
        policy_code: "ALLOW_CANONICAL_READONLY".to_string(),
        capped: false,
        audit_required: true,
    }
}

pub fn denied_partner_tool_result(
    request: &PartnerToolCallRequest,
    audit_id: &str,
    reason: &str,
) -> PartnerToolCallResult {
    PartnerToolCallResult {
        call_id: request.call_id.clone(),
        status: PartnerToolCallStatus::Denied,
        tool_id: request.tool_id.clone(),
        output_hash: None,
        output_preview: reason.to_string(),
        output_json: serde_json::json!({"error": reason}),
        audit_id: audit_id.to_string(),
        latency_ms: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PartnerToolCallRequest, PartnerToolCallStatus, denied_partner_tool_result,
        evaluate_tool_id_for_contract,
    };

    fn sample_request(tool_id: &str) -> PartnerToolCallRequest {
        PartnerToolCallRequest {
            call_id: "call-1".to_string(),
            plan_id: Some("plan-1".to_string()),
            assignment_id: Some("asgn-1".to_string()),
            arena_case_id: None,
            partner_id: "mock:mock-model".to_string(),
            tool_id: tool_id.to_string(),
            project_id: "proj".to_string(),
            project_root: ".".to_string(),
            args_json: serde_json::json!({"path": "README.md"}),
            reason: "test".to_string(),
            max_output_chars: 200,
        }
    }

    #[test]
    fn request_roundtrip_json() {
        let request = sample_request("project.read_file_excerpt");
        let encoded = serde_json::to_string(&request).unwrap();
        let decoded: PartnerToolCallRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.call_id, "call-1");
        assert_eq!(decoded.tool_id, "project.read_file_excerpt");
    }

    #[test]
    fn denied_result_shape() {
        let request = sample_request("project.read_file_excerpt");
        let denied = denied_partner_tool_result(&request, "audit-1", "denied");
        assert_eq!(denied.status, PartnerToolCallStatus::Denied);
        assert_eq!(denied.output_hash, None);
        assert_eq!(denied.audit_id, "audit-1");
    }

    #[test]
    fn allowed_canonical_tool() {
        let request = sample_request("project.read_file_excerpt");
        let decision = evaluate_tool_id_for_contract(&request);
        assert!(decision.allowed);
        assert_eq!(decision.policy_code, "ALLOW_CANONICAL_READONLY");
    }

    #[test]
    fn denied_unknown_tool() {
        let request = sample_request("worker.answer_simple");
        let decision = evaluate_tool_id_for_contract(&request);
        assert!(!decision.allowed);
        assert_eq!(decision.policy_code, "DENY_UNKNOWN_TOOL");
    }

    #[test]
    fn denied_write_like_tool_id() {
        let request = sample_request("project.write_file");
        let decision = evaluate_tool_id_for_contract(&request);
        assert!(!decision.allowed);
        assert_eq!(decision.policy_code, "DENY_WRITE_OR_SHELL");
    }
}
