use serde::Serialize;

use crate::{
    security::redact_secret_literals,
    security::SECRET_LITERAL,
    setup_status::detect_cortex_mcp_path,
};

#[derive(Debug, Serialize)]
pub struct McpConfigSnippet {
    pub client: String,
    pub snippet_json: String,
    pub command_path: String,
}

pub fn mcp_snippet_impl(client: Option<String>, mcp_path: Option<String>) -> Result<McpConfigSnippet, String> {
    let client = client
        .unwrap_or_else(|| "claude_desktop".to_string())
        .trim()
        .to_ascii_lowercase();

    let command_path = mcp_path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(detect_cortex_mcp_path)
        .unwrap_or_else(|| "<path-to-cortex-mcp>".to_string());

    let payload = if client == "generic_stdio" {
        serde_json::json!({
            "server": {
                "name": "cortex-partner",
                "command": command_path,
                "args": []
            }
        })
    } else {
        serde_json::json!({
            "mcpServers": {
                "cortex-partner": {
                    "command": command_path,
                    "args": []
                }
            }
        })
    };

    let snippet_json = redact_secret_literals(
        &serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?,
    );
    if snippet_json.contains(SECRET_LITERAL) {
        return Err("generated snippet contained secret literal".to_string());
    }

    let command_path = payload
        .pointer("/mcpServers/cortex-partner/command")
        .or_else(|| payload.pointer("/server/command"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("<path-to-cortex-mcp>")
        .to_string();

    Ok(McpConfigSnippet {
        client,
        snippet_json,
        command_path: redact_secret_literals(&command_path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mcp_snippet_is_valid_json_and_placeholder_safe() {
        let snippet = mcp_snippet_impl(Some("claude_desktop".to_string()), None)
            .expect("generate claude snippet");
        let parsed: serde_json::Value =
            serde_json::from_str(&snippet.snippet_json).expect("parse snippet");
        assert!(parsed.get("mcpServers").is_some());
        assert!(!snippet.snippet_json.contains(SECRET_LITERAL));
    }

    #[test]
    fn test_mcp_snippet_generic_stdio_shape() {
        let snippet = mcp_snippet_impl(
            Some("generic_stdio".to_string()),
            Some("<path-to-cortex-mcp>".to_string()),
        )
        .expect("generate generic snippet");
        let parsed: serde_json::Value =
            serde_json::from_str(&snippet.snippet_json).expect("parse snippet");
        assert!(parsed.get("server").is_some());
        assert_eq!(parsed["server"]["name"], "cortex-partner");
        assert_eq!(snippet.command_path, "<path-to-cortex-mcp>");
        assert!(!snippet.snippet_json.contains(SECRET_LITERAL));
    }

    #[test]
    fn test_mcp_snippet_placeholder_path_round_trip() {
        let snippet = mcp_snippet_impl(
            Some("claude_desktop".to_string()),
            Some("<path-to-cortex-mcp>".to_string()),
        )
        .expect("generate claude snippet");
        let parsed: serde_json::Value =
            serde_json::from_str(&snippet.snippet_json).expect("parse snippet");
        assert_eq!(
            parsed["mcpServers"]["cortex-partner"]["command"],
            "<path-to-cortex-mcp>"
        );
    }
}
