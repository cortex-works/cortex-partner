use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use cortex_core::valve::hash_input;
use serde_json::json;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ToolResult {
    pub tool_id: String,
    pub status: String,
    pub output_json: serde_json::Value,
    pub capped_text: String,
    pub output_hash: String,
    pub truncated: bool,
    pub estimated_tokens: u64,
    pub duration_ms: u64,
    pub safety_level: String,
    pub error_kind: Option<String>,
}

fn default_tool_catalog() -> Vec<ToolDef> {
    vec![
        ToolDef {
            tool_id: "project.files.list".into(),
            display_name: "List Project Files".into(),
            description: "List directory entries under project root".into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.files.read".into(),
            display_name: "Read Project File".into(),
            description: "Read a file under project root (denies .env, keys)".into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.search_text".into(),
            display_name: "Search Project Text".into(),
            description: "Search text files under project root".into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.git.status".into(),
            display_name: "Git Status".into(),
            description: "Run git status --short".into(),
            category: "git_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.git.diff_summary".into(),
            display_name: "Git Diff Summary".into(),
            description: "Return compact git diff".into(),
            category: "git_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "cortex.provider.health".into(),
            display_name: "Provider Health".into(),
            description: "Show provider health summary".into(),
            category: "cortex_status".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: false,
        },
    ]
}

#[allow(dead_code)]
pub struct ToolDef {
    pub tool_id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub safety_level: String,
    pub enabled_by_default: bool,
    pub requires_project_root: bool,
}

pub fn list_tools() -> Vec<ToolDef> {
    default_tool_catalog()
}

pub fn native_tool_name(tool_id: &str) -> String {
    tool_id.replace('.', "_")
}

pub fn canonical_tool_id_from_native(name: &str) -> Option<String> {
    default_tool_catalog()
        .iter()
        .find(|tool| native_tool_name(&tool.tool_id) == name)
        .map(|tool| tool.tool_id.clone())
}

fn tool_parameters_schema(tool_id: &str) -> serde_json::Value {
    match tool_id {
        "project.files.list" => json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Optional project-relative directory to list. Defaults to the project root."
                }
            }
        }),
        "project.files.read" => json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Project-relative file path to read. Sensitive files such as .env and key material are denied."
                }
            },
            "required": ["path"]
        }),
        "project.search_text" => json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Case-insensitive text to search for in project files."
                }
            },
            "required": ["query"]
        }),
        _ => json!({
            "type": "object",
            "properties": {}
        }),
    }
}

fn project_root() -> Option<PathBuf> {
    std::env::current_dir().ok()
}

fn is_sensitive_path(path: &str) -> bool {
    let path_lower = path.to_lowercase();
    let blocked = [
        ".env",
        ".git/credentials",
        "id_rsa",
        ".pem",
        ".key",
        ".npmrc",
        ".netrc",
    ];
    for b in &blocked {
        if path_lower.contains(b) {
            return true;
        }
    }
    if path_lower.starts_with(".env.") {
        return true;
    }
    false
}

pub fn execute_tool(tool_id: &str, args_json: &serde_json::Value) -> anyhow::Result<ToolResult> {
    let start = Instant::now();
    let not_found = || ToolResult {
        tool_id: tool_id.into(),
        status: "error".into(),
        output_json: serde_json::json!({"error": "tool_not_found"}),
        capped_text: "Tool not found".into(),
        output_hash: hash_input("tool_not_found"),
        truncated: false,
        estimated_tokens: 2,
        duration_ms: 0,
        safety_level: "readonly".into(),
        error_kind: Some("tool_not_found".into()),
    };

    match tool_id {
        "project.files.list" => {
            let root = project_root().unwrap_or_default();
            let subpath = args_json
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or(".");
            let full = root.join(subpath);
            if !full.exists() {
                let dur = start.elapsed().as_millis() as u64;
                return Ok(ToolResult {
                    tool_id: tool_id.into(),
                    status: "ok".into(),
                    output_json: serde_json::json!({"entries": [], "path": subpath}),
                    capped_text: "[]".into(),
                    output_hash: hash_input("[]"),
                    truncated: false,
                    estimated_tokens: 2,
                    duration_ms: dur,
                    safety_level: "readonly".into(),
                    error_kind: None,
                });
            }
            let entries: Vec<String> = std::fs::read_dir(&full)
                .unwrap_or_else(|_| std::fs::read_dir(".").unwrap())
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .take(50)
                .collect();
            let json = serde_json::json!({"entries": entries, "path": subpath});
            let text = serde_json::to_string(&entries).unwrap_or_default();
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: json.clone(),
                capped_text: cap_text(&text, 2000),
                output_hash: hash_input(&text),
                truncated: text.len() > 2000,
                estimated_tokens: (text.len() as u64) / 4,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        "project.files.read" => {
            let path = args_json
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("README.md");
            if is_sensitive_path(path) {
                let dur = start.elapsed().as_millis() as u64;
                return Ok(ToolResult {
                    tool_id: tool_id.into(),
                    status: "denied".into(),
                    output_json: serde_json::json!({"error": "sensitive file", "path": path}),
                    capped_text: "Request denied: sensitive file".into(),
                    output_hash: hash_input("denied"),
                    truncated: false,
                    estimated_tokens: 3,
                    duration_ms: dur,
                    safety_level: "readonly".into(),
                    error_kind: Some("sensitive_file".into()),
                });
            }
            let root = project_root().unwrap_or_default();
            let full = root.join(path);
            let content = match std::fs::read_to_string(&full) {
                Ok(c) => cap_text(&c, 4000),
                Err(e) => format!("Error: {}", e),
            };
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: serde_json::json!({"content": content, "path": path}),
                capped_text: cap_text(&content, 2000),
                output_hash: hash_input(&content),
                truncated: content.len() > 4000,
                estimated_tokens: (content.len() as u64) / 4,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        "project.search_text" => {
            let query = args_json
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if query.is_empty() {
                return Ok(not_found());
            }
            let root = project_root().unwrap_or_default();
            let mut matches: Vec<serde_json::Value> = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten().take(20) {
                    let path = entry.path();
                    if path.is_file()
                        && !is_sensitive_path(&path.to_string_lossy())
                        && let Ok(content) = std::fs::read_to_string(&path)
                    {
                        for (i, line) in content.lines().enumerate() {
                            if line.to_lowercase().contains(&query.to_lowercase()) {
                                matches.push(serde_json::json!({
                                    "path": path.file_name().unwrap().to_string_lossy(),
                                    "line": i + 1,
                                    "snippet": cap_text(line, 120),
                                }));
                            }
                            if matches.len() >= 20 {
                                break;
                            }
                        }
                    }
                }
            }
            let text = serde_json::to_string(&matches).unwrap_or_default();
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: serde_json::json!({"matches": matches, "query": query}),
                capped_text: cap_text(&text, 2000),
                output_hash: hash_input(&text),
                truncated: matches.len() >= 20,
                estimated_tokens: (text.len() as u64) / 4,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        "project.git.status" => {
            let output = run_cmd("git", &["status", "--short"], 2000);
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: serde_json::json!({"status": output}),
                capped_text: cap_text(&output, 2000),
                output_hash: hash_input(&output),
                truncated: output.len() > 2000,
                estimated_tokens: (output.len() as u64) / 4,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        "project.git.diff_summary" => {
            let output = run_cmd("git", &["diff", "--stat"], 2000);
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: serde_json::json!({"diff_summary": output}),
                capped_text: cap_text(&output, 2000),
                output_hash: hash_input(&output),
                truncated: output.len() > 2000,
                estimated_tokens: (output.len() as u64) / 4,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        "cortex.provider.health" => {
            let output =
                "Provider health: available via CLI. Run `cortex provider health` for details.";
            let dur = start.elapsed().as_millis() as u64;
            Ok(ToolResult {
                tool_id: tool_id.into(),
                status: "ok".into(),
                output_json: serde_json::json!({"health": output}),
                capped_text: output.into(),
                output_hash: hash_input(output),
                truncated: false,
                estimated_tokens: 10,
                duration_ms: dur,
                safety_level: "readonly".into(),
                error_kind: None,
            })
        }
        _ => Ok(not_found()),
    }
}

pub fn provider_native_schema(provider: &str, _model: &str) -> serde_json::Value {
    let tools = default_tool_catalog();
    match provider {
        "ollama" | "ollama_local" => {
            let tool_defs: Vec<serde_json::Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    serde_json::json!({
                        "type": "function",
                        "function": {
                            "name": native_tool_name(&t.tool_id),
                            "description": t.description,
                            "parameters": tool_parameters_schema(&t.tool_id),
                        },
                    })
                })
                .collect();
            serde_json::json!({ "provider": provider, "tools": tool_defs })
        }
        "groq" | "cerebras" | "openrouter" => {
            let tool_defs: Vec<serde_json::Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    serde_json::json!({
                        "type": "function",
                        "function": {
                            "name": native_tool_name(&t.tool_id),
                            "description": t.description,
                            "parameters": tool_parameters_schema(&t.tool_id),
                        },
                    })
                })
                .collect();
            serde_json::json!({ "provider": provider, "tools": tool_defs })
        }
        "gemini" => {
            let supported = !_model.contains("2.0-flash-lite");
            if !supported {
                return serde_json::json!({
                    "provider": provider,
                    "model": _model,
                    "function_calling_supported": false,
                    "note": "Gemini 2.0 Flash Lite does not support function calling. Use 2.5 models.",
                });
            }
            let func_decls: Vec<serde_json::Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    serde_json::json!({
                        "name": native_tool_name(&t.tool_id),
                        "description": t.description,
                        "parameters": tool_parameters_schema(&t.tool_id),
                    })
                })
                .collect();
            serde_json::json!({
                "provider": provider,
                "model": _model,
                "function_calling_supported": true,
                "functionDeclarations": func_decls,
            })
        }
        _ => serde_json::json!({ "provider": provider, "supported": false }),
    }
}

#[allow(dead_code)]
pub fn supported_tool_ids() -> Vec<String> {
    default_tool_catalog()
        .iter()
        .map(|t| t.tool_id.clone())
        .collect()
}

fn run_cmd(cmd: &str, args: &[&str], max_chars: usize) -> String {
    match Command::new(cmd).args(args).output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(if out.status.success() {
                &out.stdout
            } else {
                &out.stderr
            })
            .to_string();
            cap_text(&text, max_chars)
        }
        Err(e) => format!("Command error: {}", e),
    }
}

fn cap_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}
