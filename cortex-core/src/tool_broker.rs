use serde::{Deserialize, Serialize};
use std::io::Read;

use crate::valve::hash_input;

const DENIED_DIRS: &[&str] = &[".git", "target", "node_modules", "__MACOSX"];
const DENIED_EXACT_FILES: &[&str] = &[".env", "id_rsa", "id_ed25519"];
const DENIED_SUFFIXES: &[&str] = &[".pem", ".key"];

const TOOL_PROJECT_LIST_FILES: &str = "project.list_files";
const TOOL_PROJECT_READ_FILE_EXCERPT: &str = "project.read_file_excerpt";
const TOOL_PROJECT_SEARCH_TEXT: &str = "project.search_text";
const TOOL_GIT_DIFF_SUMMARY: &str = "git.diff_summary";
const TOOL_LOG_EXTRACT_ERRORS: &str = "log.extract_errors";

const TOOL_ALIAS_FS_LIST: &str = "local.readonly.fs.list";
const TOOL_ALIAS_FS_READ: &str = "local.readonly.fs.read";
const TOOL_ALIAS_GIT_DIFF: &str = "local.readonly.git.diff";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectRoot(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ToolSafetyClass {
    ReadOnly,
    MetadataOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ToolExecutionStatus {
    Ok,
    Denied,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolPolicyDecision {
    pub allowed: bool,
    pub reason: String,
    pub safety_class: ToolSafetyClass,
    pub capped_output: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolBrokerConfig {
    pub max_output_chars_default: usize,
    pub max_output_chars_hard: usize,
    pub git_timeout_ms: u64,
}

impl Default for ToolBrokerConfig {
    fn default() -> Self {
        Self {
            max_output_chars_default: 1200,
            max_output_chars_hard: 8000,
            git_timeout_ms: 1500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolRequest {
    pub request_id: String,
    pub tool_id: ToolId,
    pub project_id: String,
    pub project_root: ProjectRoot,
    pub caller: String,
    pub args_json: serde_json::Value,
    pub max_output_chars: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolResult {
    pub request_id: String,
    pub tool_id: ToolId,
    pub status: ToolExecutionStatus,
    pub output_hash: Option<String>,
    pub output_preview: String,
    pub output_json: serde_json::Value,
    pub latency_ms: u64,
    pub policy_decision: ToolPolicyDecision,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LocalReadonlyTool {
    pub tool_id: String,
    pub description: String,
    pub input_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
    pub safety_class: ToolSafetyClass,
}

pub fn local_readonly_tools() -> Vec<LocalReadonlyTool> {
    vec![
        LocalReadonlyTool {
            tool_id: TOOL_PROJECT_READ_FILE_EXCERPT.to_string(),
            description: "Read UTF-8 text from a file path".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "max_chars": {"type": "integer", "default": 4000}},
                "required": ["path"]
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "content": {"type": "string"},
                    "truncated": {"type": "boolean"}
                }
            }),
            safety_class: ToolSafetyClass::ReadOnly,
        },
        LocalReadonlyTool {
            tool_id: TOOL_PROJECT_LIST_FILES.to_string(),
            description: "List directory entries for a path".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": []
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "entries_json": {"type": "string"},
                    "truncated": {"type": "boolean"}
                }
            }),
            safety_class: ToolSafetyClass::MetadataOnly,
        },
        LocalReadonlyTool {
            tool_id: TOOL_PROJECT_SEARCH_TEXT.to_string(),
            description: "Search text across UTF-8 files under project root".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string"},
                    "path": {"type": "string", "default": "."},
                    "max_matches": {"type": "integer", "default": 100}
                },
                "required": ["query"]
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string"},
                    "matches": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": {"type": "string"},
                                "line": {"type": "integer"},
                                "snippet": {"type": "string"}
                            }
                        }
                    },
                    "truncated": {"type": "boolean"}
                }
            }),
            safety_class: ToolSafetyClass::MetadataOnly,
        },
        LocalReadonlyTool {
            tool_id: TOOL_GIT_DIFF_SUMMARY.to_string(),
            description: "Return compact git diff output for the current repository".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"cwd": {"type": "string"}}
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "cwd": {"type": "string"},
                    "exit_code": {"type": "integer"},
                    "summary": {"type": "string"},
                    "timed_out": {"type": "boolean"},
                    "clean": {"type": "boolean"},
                    "error": {"type": ["string", "null"]},
                    "truncated": {"type": "boolean"}
                }
            }),
            safety_class: ToolSafetyClass::MetadataOnly,
        },
        LocalReadonlyTool {
            tool_id: TOOL_LOG_EXTRACT_ERRORS.to_string(),
            description: "Extract error-like lines from provided text or log file".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "path": {"type": "string"},
                    "max_lines": {"type": "integer", "default": 80}
                }
            }),
            output_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "source": {"type": "string"},
                    "matches": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "line": {"type": "integer"},
                                "text": {"type": "string"}
                            }
                        }
                    },
                    "truncated": {"type": "boolean"}
                }
            }),
            safety_class: ToolSafetyClass::MetadataOnly,
        },
    ]
}

pub fn is_local_readonly_tool_id(tool_id: &str) -> bool {
    local_readonly_tools()
        .iter()
        .any(|tool| tool.tool_id == tool_id)
}

pub fn hash_and_preview(text: &str, max_chars: usize) -> (String, String, bool) {
    let preview: String = text.chars().take(max_chars).collect();
    let capped = text.chars().count() > max_chars;
    (hash_input(text), preview, capped)
}

pub fn cap_output_text(text: &str, max_chars: usize) -> (String, bool) {
    let capped_text: String = text.chars().take(max_chars).collect();
    let capped = text.chars().count() > max_chars;
    (capped_text, capped)
}

pub fn denied_tool_result(request: &ToolRequest, reason: &str, latency_ms: u64) -> ToolResult {
    ToolResult {
        request_id: request.request_id.clone(),
        tool_id: request.tool_id.clone(),
        status: ToolExecutionStatus::Denied,
        output_hash: None,
        output_preview: reason.to_string(),
        output_json: serde_json::json!({"error": reason}),
        latency_ms,
        policy_decision: ToolPolicyDecision {
            allowed: false,
            reason: reason.to_string(),
            safety_class: ToolSafetyClass::MetadataOnly,
            capped_output: false,
        },
    }
}

fn canonical_project_root(project_root: &ProjectRoot) -> anyhow::Result<std::path::PathBuf> {
    std::fs::canonicalize(&project_root.0)
        .map_err(|error| anyhow::anyhow!("failed to canonicalize project root: {error}"))
}

fn path_has_denied_dir(path: &std::path::Path) -> bool {
    path.components().any(|component| {
        component
            .as_os_str()
            .to_str()
            .map(|part| DENIED_DIRS.contains(&part))
            .unwrap_or(false)
    })
}

fn is_denied_filename(path: &std::path::Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if DENIED_EXACT_FILES.contains(&name) {
        return true;
    }
    if name.starts_with(".env.") {
        return true;
    }
    DENIED_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
}

fn resolve_path_under_root(
    project_root: &std::path::Path,
    requested: &str,
) -> anyhow::Result<std::path::PathBuf> {
    let requested_path = std::path::Path::new(requested);
    let joined = if requested_path.is_absolute() {
        requested_path.to_path_buf()
    } else {
        project_root.join(requested_path)
    };

    let canonical = std::fs::canonicalize(&joined)
        .map_err(|error| anyhow::anyhow!("failed to resolve requested path: {error}"))?;

    if !canonical.starts_with(project_root) {
        anyhow::bail!("requested path escapes project root");
    }
    if path_has_denied_dir(&canonical) {
        anyhow::bail!("requested path is under denied directory");
    }
    if is_denied_filename(&canonical) {
        anyhow::bail!("requested path is denied by sensitive-file policy");
    }

    Ok(canonical)
}

fn is_utf8_text_file(path: &std::path::Path) -> anyhow::Result<bool> {
    let bytes = std::fs::read(path)?;
    if bytes.contains(&0) {
        return Ok(false);
    }
    Ok(std::str::from_utf8(&bytes).is_ok())
}

fn gather_text_matches(
    root_path: &std::path::Path,
    query: &str,
    max_matches: usize,
) -> anyhow::Result<Vec<serde_json::Value>> {
    let mut stack = vec![root_path.to_path_buf()];
    let mut matches = Vec::new();
    let query_lower = query.to_lowercase();

    while let Some(path) = stack.pop() {
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            let entry_path = entry.path();

            if path_has_denied_dir(&entry_path) || is_denied_filename(&entry_path) {
                continue;
            }

            if entry.file_type()?.is_dir() {
                stack.push(entry_path);
                continue;
            }

            if !is_utf8_text_file(&entry_path)? {
                continue;
            }

            let content = std::fs::read_to_string(&entry_path)?;
            for (idx, line) in content.lines().enumerate() {
                if line.to_lowercase().contains(&query_lower) {
                    matches.push(serde_json::json!({
                        "path": entry_path.to_string_lossy(),
                        "line": idx + 1,
                        "snippet": line,
                    }));
                    if matches.len() >= max_matches {
                        return Ok(matches);
                    }
                }
            }
        }
    }

    Ok(matches)
}

fn extract_error_lines(text: &str, max_lines: usize) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        if lower.contains("error")
            || lower.contains("failed")
            || lower.contains("panic")
            || lower.contains("exception")
            || lower.contains("warn")
        {
            rows.push(serde_json::json!({"line": idx + 1, "text": line}));
            if rows.len() >= max_lines {
                break;
            }
        }
    }
    rows
}

fn run_git_diff_summary(
    cwd: &std::path::Path,
    timeout_ms: u64,
) -> anyhow::Result<(i32, String, String, bool)> {
    let mut child = std::process::Command::new("git")
        .arg("--no-pager")
        .arg("diff")
        .arg("--stat")
        .arg("--shortstat")
        .current_dir(cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;

    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let mut stdout = String::new();
            let mut stderr = String::new();
            if let Some(mut out) = child.stdout.take() {
                let mut bytes = Vec::new();
                out.read_to_end(&mut bytes)?;
                stdout = String::from_utf8_lossy(&bytes).to_string();
            }
            if let Some(mut err) = child.stderr.take() {
                let mut bytes = Vec::new();
                err.read_to_end(&mut bytes)?;
                stderr = String::from_utf8_lossy(&bytes).to_string();
            }
            return Ok((status.code().unwrap_or(1), stdout, stderr, false));
        }

        if started.elapsed().as_millis() as u64 > timeout_ms.max(1) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok((124, String::new(), "git diff timed out".to_string(), true));
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub fn execute_local_readonly_tool_request(
    request: &ToolRequest,
    config: &ToolBrokerConfig,
) -> anyhow::Result<ToolResult> {
    let started = std::time::Instant::now();
    let max_chars = request
        .max_output_chars
        .clamp(1, config.max_output_chars_hard.max(1));

    let project_root = canonical_project_root(&request.project_root)?;

    let response_json = match request.tool_id.0.as_str() {
        TOOL_PROJECT_READ_FILE_EXCERPT | TOOL_ALIAS_FS_READ => {
            let path = request
                .args_json
                .get("path")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing path"))?;
            let resolved = resolve_path_under_root(&project_root, path)?;
            if !is_utf8_text_file(&resolved)? {
                anyhow::bail!("binary or non-utf8 files are denied");
            }
            let content = std::fs::read_to_string(&resolved)?;
            let (content_capped, content_was_capped) = cap_output_text(&content, max_chars);
            serde_json::json!({
                "path": resolved.to_string_lossy(),
                "content": content_capped,
                "truncated": content_was_capped,
            })
        }
        TOOL_PROJECT_LIST_FILES | TOOL_ALIAS_FS_LIST => {
            let path = request
                .args_json
                .get("path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(".");
            let resolved = resolve_path_under_root(&project_root, path)?;
            let mut entries = Vec::new();
            for entry in std::fs::read_dir(&resolved)? {
                let entry = entry?;
                let child_path = entry.path();
                if path_has_denied_dir(&child_path) || is_denied_filename(&child_path) {
                    continue;
                }
                entries.push(entry.file_name().to_string_lossy().to_string());
            }
            entries.sort();
            let mut payload = serde_json::to_string(&entries)?;
            let (capped_entries, was_capped) = cap_output_text(&payload, max_chars);
            if was_capped {
                payload = capped_entries;
            }
            serde_json::json!({"path": resolved.to_string_lossy(), "entries_json": payload, "truncated": was_capped})
        }
        TOOL_PROJECT_SEARCH_TEXT => {
            let query = request
                .args_json
                .get("query")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| anyhow::anyhow!("missing query"))?;
            let path = request
                .args_json
                .get("path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(".");
            let max_matches = request
                .args_json
                .get("max_matches")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(100)
                .min(500) as usize;
            let resolved = resolve_path_under_root(&project_root, path)?;
            let matches = gather_text_matches(&resolved, query, max_matches)?;
            let truncated = matches.len() >= max_matches;
            serde_json::json!({
                "query": query,
                "matches": matches,
                "truncated": truncated,
            })
        }
        TOOL_GIT_DIFF_SUMMARY | TOOL_ALIAS_GIT_DIFF => {
            let cwd = request
                .args_json
                .get("cwd")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(".");
            let resolved_cwd = resolve_path_under_root(&project_root, cwd)?;
            let (exit_code, stdout, stderr, timed_out) =
                run_git_diff_summary(&resolved_cwd, config.git_timeout_ms)?;
            let raw_summary = if stdout.trim().is_empty() {
                "working tree clean".to_string()
            } else {
                stdout
            };
            let error_text = if exit_code == 0 {
                None
            } else {
                Some(stderr.trim().to_string())
            };
            let (compact, truncated) = cap_output_text(&raw_summary, max_chars);
            serde_json::json!({
                "cwd": resolved_cwd.to_string_lossy(),
                "exit_code": exit_code,
                "summary": compact,
                "timed_out": timed_out,
                "clean": raw_summary == "working tree clean",
                "error": error_text,
                "truncated": truncated,
            })
        }
        TOOL_LOG_EXTRACT_ERRORS => {
            let max_lines = request
                .args_json
                .get("max_lines")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(80)
                .min(400) as usize;

            let (source, text) = if let Some(input_text) = request
                .args_json
                .get("text")
                .and_then(serde_json::Value::as_str)
            {
                ("inline_text".to_string(), input_text.to_string())
            } else if let Some(path) = request
                .args_json
                .get("path")
                .and_then(serde_json::Value::as_str)
            {
                let resolved = resolve_path_under_root(&project_root, path)?;
                if !is_utf8_text_file(&resolved)? {
                    anyhow::bail!("binary or non-utf8 files are denied");
                }
                (
                    resolved.to_string_lossy().to_string(),
                    std::fs::read_to_string(&resolved)?,
                )
            } else {
                anyhow::bail!("provide either text or path");
            };

            let matches = extract_error_lines(&text, max_lines);
            let truncated = matches.len() >= max_lines;
            serde_json::json!({
                "source": source,
                "matches": matches,
                "truncated": truncated,
            })
        }
        _ => {
            return Ok(denied_tool_result(
                request,
                &format!("unknown local read-only tool id: {}", request.tool_id.0),
                started.elapsed().as_millis() as u64,
            ));
        }
    };

    let response_text = serde_json::to_string(&response_json)?;
    let (output_hash, output_preview, capped_output) = hash_and_preview(&response_text, max_chars);
    let safety_class = local_readonly_tools()
        .into_iter()
        .find(|tool| tool.tool_id == request.tool_id.0)
        .map(|tool| tool.safety_class)
        .unwrap_or(ToolSafetyClass::MetadataOnly);

    Ok(ToolResult {
        request_id: request.request_id.clone(),
        tool_id: request.tool_id.clone(),
        status: ToolExecutionStatus::Ok,
        output_hash: Some(output_hash),
        output_preview,
        output_json: response_json,
        latency_ms: started.elapsed().as_millis() as u64,
        policy_decision: ToolPolicyDecision {
            allowed: true,
            reason: "allowed_by_catalog".to_string(),
            safety_class,
            capped_output,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::{
        ProjectRoot, TOOL_ALIAS_FS_READ, TOOL_GIT_DIFF_SUMMARY, TOOL_LOG_EXTRACT_ERRORS,
        TOOL_PROJECT_LIST_FILES, TOOL_PROJECT_READ_FILE_EXCERPT, TOOL_PROJECT_SEARCH_TEXT,
        ToolBrokerConfig, ToolExecutionStatus, ToolId, ToolRequest, cap_output_text,
        denied_tool_result, execute_local_readonly_tool_request, hash_and_preview,
        is_local_readonly_tool_id, local_readonly_tools,
    };

    fn make_temp_root() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("cortex-tb-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn request_roundtrip_json() {
        let request = ToolRequest {
            request_id: "req-1".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "proj".to_string(),
            project_root: ProjectRoot(".".to_string()),
            caller: "test".to_string(),
            args_json: serde_json::json!({"path": "README.md"}),
            max_output_chars: 200,
        };
        let encoded = serde_json::to_string(&request).unwrap();
        let decoded: ToolRequest = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.request_id, "req-1");
        assert_eq!(decoded.tool_id.0, TOOL_PROJECT_READ_FILE_EXCERPT);
    }

    #[test]
    fn denied_result_shape() {
        let request = ToolRequest {
            request_id: "req-deny".to_string(),
            tool_id: ToolId("local.readonly.unknown".to_string()),
            project_id: "proj".to_string(),
            project_root: ProjectRoot(".".to_string()),
            caller: "test".to_string(),
            args_json: serde_json::json!({}),
            max_output_chars: 50,
        };
        let denied = denied_tool_result(&request, "not_allowed", 7);
        assert_eq!(denied.status, ToolExecutionStatus::Denied);
        assert!(!denied.policy_decision.allowed);
        assert_eq!(denied.output_hash, None);
    }

    #[test]
    fn output_cap_helper() {
        let (text, capped) = cap_output_text("abcdefgh", 4);
        assert_eq!(text, "abcd");
        assert!(capped);
    }

    #[test]
    fn hash_preview_helper() {
        let (hash, preview, capped) = hash_and_preview("hello world", 5);
        assert!(!hash.is_empty());
        assert_eq!(preview, "hello");
        assert!(capped);
    }

    #[test]
    fn readonly_catalog_has_expected_namespace() {
        let tools = local_readonly_tools();
        assert!(!tools.is_empty());
        assert!(is_local_readonly_tool_id(TOOL_PROJECT_READ_FILE_EXCERPT));
        assert!(is_local_readonly_tool_id(TOOL_PROJECT_LIST_FILES));
        assert!(is_local_readonly_tool_id(TOOL_PROJECT_SEARCH_TEXT));
        assert!(is_local_readonly_tool_id(TOOL_GIT_DIFF_SUMMARY));
        assert!(is_local_readonly_tool_id(TOOL_LOG_EXTRACT_ERRORS));
        assert!(!is_local_readonly_tool_id("worker.answer_simple"));
    }

    #[test]
    fn request_result_execution_roundtrip_shape() {
        let root = make_temp_root();
        let path = root.join("file.txt");
        std::fs::write(&path, "line1\nline2\nline3").unwrap();

        let request = ToolRequest {
            request_id: "req-2".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "proj".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "test".to_string(),
            args_json: serde_json::json!({"path": path.to_string_lossy()}),
            max_output_chars: 10,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(&root);
        let encoded = serde_json::to_string(&result).unwrap();
        let decoded: super::ToolResult = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.request_id, "req-2");
        assert_eq!(decoded.status, ToolExecutionStatus::Ok);
        assert!(decoded.output_hash.is_some());
    }

    #[test]
    fn read_inside_root_allowed() {
        let root = make_temp_root();
        let file = root.join("inside.txt");
        std::fs::write(&file, "hello").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": "inside.txt"}),
            max_output_chars: 20,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        assert_eq!(result.status, ToolExecutionStatus::Ok);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn read_traversal_denied() {
        let root = make_temp_root();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": "../secret"}),
            max_output_chars: 20,
        };
        let err = execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default())
            .unwrap_err();
        assert!(
            err.to_string().contains("escapes project root")
                || err.to_string().contains("failed to resolve")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn absolute_outside_root_denied() {
        let root = make_temp_root();
        let outside = std::env::temp_dir().join(format!("outside-{}", uuid::Uuid::new_v4()));
        std::fs::write(&outside, "secret").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": outside.to_string_lossy()}),
            max_output_chars: 20,
        };
        let err = execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default())
            .unwrap_err();
        assert!(err.to_string().contains("escapes project root"));
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sensitive_env_denied() {
        let root = make_temp_root();
        let env_file = root.join(".env");
        std::fs::write(&env_file, "TOKEN=abc").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": ".env"}),
            max_output_chars: 20,
        };
        let err = execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default())
            .unwrap_err();
        assert!(err.to_string().contains("sensitive-file policy"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn list_skips_denied_dirs() {
        let root = make_temp_root();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::create_dir_all(root.join("node_modules")).unwrap();
        std::fs::write(root.join("ok.txt"), "ok").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_LIST_FILES.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": "."}),
            max_output_chars: 400,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        let text = result.output_json["entries_json"]
            .as_str()
            .unwrap_or_default();
        assert!(text.contains("ok.txt"));
        assert!(!text.contains("target"));
        assert!(!text.contains("node_modules"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escape_denied() {
        use std::os::unix::fs::symlink;

        let root = make_temp_root();
        let outside_dir = make_temp_root();
        let outside_file = outside_dir.join("secret.txt");
        std::fs::write(&outside_file, "secret").unwrap();
        let link_path = root.join("escape-link");
        symlink(&outside_file, &link_path).unwrap();

        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_READ_FILE_EXCERPT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": "escape-link"}),
            max_output_chars: 20,
        };
        let err = execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default())
            .unwrap_err();
        assert!(err.to_string().contains("escapes project root"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside_dir);
    }

    #[test]
    fn legacy_alias_still_executes() {
        let root = make_temp_root();
        std::fs::write(root.join("inside.txt"), "hello alias").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_ALIAS_FS_READ.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"path": "inside.txt"}),
            max_output_chars: 20,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        assert_eq!(result.status, ToolExecutionStatus::Ok);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn search_text_finds_matches() {
        let root = make_temp_root();
        std::fs::write(root.join("a.txt"), "alpha\nneedle line\nomega").unwrap();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_PROJECT_SEARCH_TEXT.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"query": "needle", "path": "."}),
            max_output_chars: 400,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        let matches = result.output_json["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extract_errors_from_inline_text() {
        let root = make_temp_root();
        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_LOG_EXTRACT_ERRORS.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"text": "info\nwarning: x\nerror: y"}),
            max_output_chars: 400,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        let matches = result.output_json["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn git_diff_summary_shape() {
        let root = make_temp_root();
        let _ = std::process::Command::new("git")
            .arg("init")
            .current_dir(&root)
            .output()
            .unwrap();
        std::fs::write(root.join("file.txt"), "hello").unwrap();

        let request = ToolRequest {
            request_id: "r".to_string(),
            tool_id: ToolId(TOOL_GIT_DIFF_SUMMARY.to_string()),
            project_id: "p".to_string(),
            project_root: ProjectRoot(root.to_string_lossy().to_string()),
            caller: "t".to_string(),
            args_json: serde_json::json!({"cwd": "."}),
            max_output_chars: 400,
        };
        let result =
            execute_local_readonly_tool_request(&request, &ToolBrokerConfig::default()).unwrap();
        assert!(result.output_json.get("summary").is_some());
        assert!(result.output_json.get("timed_out").is_some());
        assert!(result.output_json.get("truncated").is_some());
        let _ = std::fs::remove_dir_all(&root);
    }
}
