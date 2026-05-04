use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LocalReadonlyTool {
    pub tool_id: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

pub fn local_readonly_tools() -> Vec<LocalReadonlyTool> {
    vec![
        LocalReadonlyTool {
            tool_id: "local.readonly.fs.read".to_string(),
            description: "Read UTF-8 text from a file path".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "max_chars": {"type": "integer", "default": 4000}},
                "required": ["path"]
            }),
        },
        LocalReadonlyTool {
            tool_id: "local.readonly.fs.list".to_string(),
            description: "List directory entries for a path".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"]
            }),
        },
        LocalReadonlyTool {
            tool_id: "local.readonly.git.diff".to_string(),
            description: "Return git diff output for the current repository".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"cwd": {"type": "string"}}
            }),
        },
    ]
}

pub fn is_local_readonly_tool_id(tool_id: &str) -> bool {
    local_readonly_tools()
        .iter()
        .any(|tool| tool.tool_id == tool_id)
}

pub fn execute_local_readonly_tool(
    tool_id: &str,
    args: &serde_json::Value,
) -> anyhow::Result<serde_json::Value> {
    match tool_id {
        "local.readonly.fs.read" => {
            let path = args
                .get("path")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing path"))?;
            let max_chars = args
                .get("max_chars")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(4000) as usize;
            let content = std::fs::read_to_string(path)?;
            let compact: String = content.chars().take(max_chars).collect();
            Ok(
                serde_json::json!({"path": path, "content": compact, "truncated": content.chars().count() > max_chars}),
            )
        }
        "local.readonly.fs.list" => {
            let path = args
                .get("path")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing path"))?;
            let mut entries = Vec::new();
            for entry in std::fs::read_dir(path)? {
                let entry = entry?;
                entries.push(entry.file_name().to_string_lossy().to_string());
            }
            entries.sort();
            Ok(serde_json::json!({"path": path, "entries": entries}))
        }
        "local.readonly.git.diff" => {
            let cwd = args
                .get("cwd")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(".");
            let output = Command::new("git")
                .arg("--no-pager")
                .arg("diff")
                .current_dir(cwd)
                .output()?;
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            let compact: String = text.chars().take(6000).collect();
            Ok(serde_json::json!({
                "cwd": cwd,
                "exit_code": output.status.code().unwrap_or(1),
                "diff": compact,
                "truncated": text.chars().count() > 6000,
            }))
        }
        _ => anyhow::bail!("unknown local read-only tool id: {tool_id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{is_local_readonly_tool_id, local_readonly_tools};

    #[test]
    fn readonly_catalog_has_expected_namespace() {
        let tools = local_readonly_tools();
        assert!(!tools.is_empty());
        assert!(
            tools
                .iter()
                .all(|tool| tool.tool_id.starts_with("local.readonly."))
        );
    }

    #[test]
    fn readonly_tool_id_check_is_exact() {
        assert!(is_local_readonly_tool_id("local.readonly.fs.read"));
        assert!(!is_local_readonly_tool_id("worker.answer_simple"));
    }
}
