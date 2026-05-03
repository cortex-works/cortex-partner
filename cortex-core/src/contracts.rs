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
                "required": [],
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
        SchemaForge::define(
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
        ),
        SchemaForge::define(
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
        ),
        SchemaForge::define(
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
        ),
        SchemaForge::define(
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
        ),
        SchemaForge::define(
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
        ),
        SchemaForge::define(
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
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
