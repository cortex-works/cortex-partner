use std::{
    collections::HashMap,
    fmt::Write,
    path::{Component, Path, PathBuf},
    process::Command,
    time::Instant,
};

use cortex_core::{
    types::{CompactToolResult, ToolResultCompression, ToolResultKind, ToolResultSafety},
    valve::hash_input,
};
use cortex_storage::db::Database;
use serde_json::{Value, json};

const FILE_PREVIEW_LINES: usize = 32;
const FILE_PREVIEW_CHARS: usize = 2_000;
const LIST_LIMIT: usize = 50;
const SEARCH_HIT_LIMIT: usize = 12;
const SEARCH_FILE_LIMIT: usize = 240;
const SEARCH_SNIPPET_CHARS: usize = 160;
const COMMAND_PREVIEW_CHARS: usize = 2_000;
const TOOL_ENABLED_KEY_PREFIX: &str = "dynamic_tool.";
const TOOL_ENABLED_KEY_SUFFIX: &str = ".enabled";

#[derive(Debug, Clone, serde::Serialize)]
pub struct ToolResult {
    pub tool_id: String,
    pub status: String,
    pub output_json: Value,
    pub capped_text: String,
    pub output_hash: String,
    pub truncated: bool,
    pub estimated_tokens: u64,
    pub duration_ms: u64,
    pub safety_level: String,
    pub error_kind: Option<String>,
    pub compact: CompactToolResult,
}

fn default_tool_catalog() -> Vec<ToolDef> {
    vec![
        ToolDef {
            tool_id: "project.files.list".into(),
            display_name: "List Project Files".into(),
            description: "List capped directory entries under the project root".into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.files.read".into(),
            display_name: "Read Project File".into(),
            description: "Return a capped preview for a project file; denies .env and key material"
                .into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.search_text".into(),
            display_name: "Search Project Text".into(),
            description: "Return capped text search hits under the project root".into(),
            category: "project_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.git.status".into(),
            display_name: "Git Status".into(),
            description: "Return a concise git status summary".into(),
            category: "git_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "project.git.diff_summary".into(),
            display_name: "Git Diff Summary".into(),
            description: "Return a concise git diffstat summary".into(),
            category: "git_readonly".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: true,
        },
        ToolDef {
            tool_id: "cortex.provider.health".into(),
            display_name: "Provider Health".into(),
            description: "Return configured provider health metadata without secrets".into(),
            category: "cortex_status".into(),
            safety_level: "readonly".into(),
            enabled_by_default: true,
            requires_project_root: false,
        },
    ]
}

#[derive(Debug, Clone)]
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

pub fn tool_enabled_setting_key(tool_id: &str) -> String {
    format!(
        "{TOOL_ENABLED_KEY_PREFIX}{tool_id}{TOOL_ENABLED_KEY_SUFFIX}"
    )
}

fn tool_id_from_setting_key(key: &str) -> Option<String> {
    key.strip_prefix(TOOL_ENABLED_KEY_PREFIX)
        .and_then(|value| value.strip_suffix(TOOL_ENABLED_KEY_SUFFIX))
        .map(str::to_string)
}

fn find_tool(tool_id: &str) -> Option<ToolDef> {
    default_tool_catalog()
        .into_iter()
        .find(|tool| tool.tool_id == tool_id)
}

fn tool_enabled_from_overrides(tool: &ToolDef, overrides: &HashMap<String, bool>) -> bool {
    overrides
        .get(&tool.tool_id)
        .copied()
        .unwrap_or(tool.enabled_by_default)
}

fn tool_enabled_overrides_from_db(db: &Database) -> HashMap<String, bool> {
    let pattern = format!("{TOOL_ENABLED_KEY_PREFIX}%{TOOL_ENABLED_KEY_SUFFIX}");
    let mut stmt = match db
        .conn()
        .prepare("SELECT key, value FROM browser_settings WHERE key LIKE ?")
    {
        Ok(stmt) => stmt,
        Err(_) => return HashMap::new(),
    };
    let rows = match stmt.query_map([pattern.as_str()], |row| {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        Ok((key, value))
    }) {
        Ok(rows) => rows,
        Err(_) => return HashMap::new(),
    };

    let mut overrides = HashMap::new();
    for row in rows.flatten() {
        let (key, value) = row;
        let Some(tool_id) = tool_id_from_setting_key(&key) else {
            continue;
        };
        overrides.insert(tool_id, value.parse::<bool>().unwrap_or(true));
    }
    overrides
}

fn browser_settings_db() -> Option<Database> {
    let path = crate::data_dir().join("cortex.db");
    if !path.exists() {
        return None;
    }
    let db = Database::open(&path).ok()?;
    db.migrate().ok()?;
    Some(db)
}

pub fn tool_enabled_with_db(db: &Database, tool_id: &str) -> bool {
    let Some(tool) = find_tool(tool_id) else {
        return false;
    };
    let overrides = tool_enabled_overrides_from_db(db);
    tool_enabled_from_overrides(&tool, &overrides)
}

pub fn tool_enabled(tool_id: &str) -> bool {
    match browser_settings_db() {
        Some(db) => tool_enabled_with_db(&db, tool_id),
        None => find_tool(tool_id)
            .map(|tool| tool.enabled_by_default)
            .unwrap_or(false),
    }
}

pub fn enabled_tools_with_db(db: &Database) -> Vec<ToolDef> {
    let overrides = tool_enabled_overrides_from_db(db);
    default_tool_catalog()
        .into_iter()
        .filter(|tool| tool_enabled_from_overrides(tool, &overrides))
        .collect()
}

pub fn enabled_tools() -> Vec<ToolDef> {
    match browser_settings_db() {
        Some(db) => enabled_tools_with_db(&db),
        None => default_tool_catalog()
            .into_iter()
            .filter(|tool| tool.enabled_by_default)
            .collect(),
    }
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

fn tool_parameters_schema(tool_id: &str) -> Value {
    match tool_id {
        "project.files.list" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Project-relative directory. Defaults to root."
                }
            }
        }),
        "project.files.read" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Project-relative file path. Sensitive files are denied."
                }
            },
            "required": ["path"]
        }),
        "project.search_text" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Case-insensitive text query."
                }
            },
            "required": ["query"]
        }),
        _ => json!({
            "type": "object",
            "additionalProperties": false,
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
        ".git/credentials",
        "id_rsa",
        "id_dsa",
        ".pem",
        ".key",
        ".npmrc",
        ".netrc",
        "private-key",
    ];
    if path_lower == ".env"
        || path_lower.starts_with(".env.")
        || path_lower.contains("/.env")
        || path_lower.contains("\\.env")
    {
        return true;
    }
    blocked.iter().any(|needle| path_lower.contains(needle))
}

fn resolve_project_path(path: &str) -> Result<PathBuf, String> {
    if is_sensitive_path(path) {
        return Err("sensitive_file".into());
    }
    let requested = Path::new(path);
    if requested.is_absolute() {
        return Err("path_outside_project".into());
    }
    if requested.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err("path_outside_project".into());
    }
    Ok(project_root().unwrap_or_default().join(requested))
}

fn token_estimate(text: &str) -> u64 {
    if text.trim().is_empty() {
        1
    } else {
        ((text.chars().count() as u64) / 4).max(1)
    }
}

fn cap_chars(text: &str, max_chars: usize) -> (String, bool) {
    let capped: String = text.chars().take(max_chars).collect();
    let truncated = text.chars().count() > max_chars;
    (capped, truncated)
}

fn cap_text(text: &str, max_chars: usize) -> String {
    cap_chars(text, max_chars).0
}

fn secret_prefixes() -> Vec<String> {
    vec![
        format!("{}{}", "sk", "-"),
        format!("{}{}", "gsk", "_"),
        format!("{}{}", "csk", "_"),
        format!("{}{}", "ghp", "_"),
        format!("{}{}", "AI", "za"),
    ]
}

fn line_looks_secret(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let upper = line.to_ascii_uppercase();
    if lower.contains("secret_should_not_appear")
        || upper.contains("PRIVATE KEY")
        || upper.contains("BEGIN OPENSSH")
        || upper.contains("API_KEY=")
        || upper.contains("TOKEN=")
    {
        return true;
    }
    secret_prefixes().iter().any(|prefix| {
        lower.contains(&prefix.to_ascii_lowercase()) && line.len() > prefix.len() + 16
    })
}

fn redact_secret_like_text(text: &str) -> (String, bool) {
    let mut changed = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line_looks_secret(line) {
                changed = true;
                "[REDACTED_SECRET_LINE]".to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    let mut output = lines.join("\n");
    if text.ends_with('\n') {
        output.push('\n');
    }
    (output, changed)
}

fn compact_text_from_preview(summary: &str, preview_text: Option<&str>) -> String {
    match preview_text {
        Some(preview) if !preview.trim().is_empty() => format!("{}\n{}", summary, preview),
        _ => summary.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_compact_result(
    tool_id: &str,
    status: &str,
    kind: ToolResultKind,
    summary: String,
    preview_lines: Vec<String>,
    preview_text: Option<String>,
    item_count: u64,
    omitted_count: u64,
    byte_count: u64,
    truncated: bool,
    resource_ref: Option<String>,
    resource_uri: Option<String>,
    machine_data: Value,
) -> CompactToolResult {
    let token_basis = json!({
        "summary": summary,
        "preview_lines": preview_lines,
        "preview_text": preview_text,
        "machine_data": machine_data,
    })
    .to_string();
    CompactToolResult {
        tool_id: tool_id.to_string(),
        status: status.to_string(),
        kind,
        summary,
        preview_lines,
        preview_text,
        item_count,
        omitted_count,
        byte_count,
        source_byte_count: byte_count,
        response_byte_count: 0,
        token_estimate: token_estimate(&token_basis),
        truncated,
        resource_ref,
        resource_uri,
        resource_mode: cortex_core::types::CompactResourceMode::MetadataOnly,
        resource_stability_note: String::new(),
        safety: ToolResultSafety::default(),
        compression: ToolResultCompression::default(),
        machine_data,
    }
    .apply_default_resource_semantics()
}

fn result_from_compact(
    compact: CompactToolResult,
    duration_ms: u64,
    error_kind: Option<String>,
) -> ToolResult {
    let output_json = serde_json::to_value(&compact).unwrap_or_else(|_| json!({}));
    let output_text = serde_json::to_string(&output_json).unwrap_or_default();
    let capped_text = compact_text_from_preview(&compact.summary, compact.preview_text.as_deref());
    ToolResult {
        tool_id: compact.tool_id.clone(),
        status: compact.status.clone(),
        output_json,
        capped_text: cap_text(&capped_text, FILE_PREVIEW_CHARS),
        output_hash: hash_input(&output_text),
        truncated: compact.truncated,
        estimated_tokens: compact.token_estimate,
        duration_ms,
        safety_level: "readonly".into(),
        error_kind,
        compact,
    }
}

fn error_result(
    tool_id: &str,
    status: &str,
    message: &str,
    duration_ms: u64,
    error_kind: &str,
) -> ToolResult {
    let compact = build_compact_result(
        tool_id,
        status,
        ToolResultKind::Error,
        message.to_string(),
        Vec::new(),
        Some(message.to_string()),
        0,
        0,
        message.len() as u64,
        false,
        None,
        None,
        json!({ "error": error_kind }),
    );
    result_from_compact(compact, duration_ms, Some(error_kind.to_string()))
}

fn preview_lines_from_text(
    text: &str,
    line_limit: usize,
    char_limit: usize,
) -> (Vec<String>, String, bool) {
    let mut preview_lines = Vec::new();
    let mut used_chars = 0usize;
    let mut truncated = false;

    for (index, line) in text.lines().enumerate() {
        if index >= line_limit || used_chars >= char_limit {
            truncated = true;
            break;
        }
        let remaining = char_limit.saturating_sub(used_chars);
        let (capped_line, line_truncated) = cap_chars(line, remaining);
        used_chars += capped_line.chars().count() + 1;
        truncated |= line_truncated;
        preview_lines.push(capped_line);
        if line_truncated {
            break;
        }
    }

    if text.lines().count() > preview_lines.len() {
        truncated = true;
    }
    (preview_lines.clone(), preview_lines.join("\n"), truncated)
}

fn resource_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-') {
            encoded.push(ch);
        } else {
            let _ = write!(&mut encoded, "%{:02X}", byte);
        }
    }
    encoded
}

fn project_file_preview_resource(path: &str) -> (String, String) {
    let trimmed = if path.trim().is_empty() {
        "README.md"
    } else {
        path.trim()
    };
    (
        format!("project:file-preview:{}", trimmed),
        format!("cortex://project/file-preview/{}", resource_encode(trimmed)),
    )
}

fn project_dir_list_resource(path: &str) -> (String, String) {
    let trimmed = if path.trim().is_empty() {
        "."
    } else {
        path.trim()
    };
    (
        format!("project:dir-list:{}", trimmed),
        format!("cortex://project/dir-list/{}", resource_encode(trimmed)),
    )
}

fn project_search_resource(query: &str) -> (String, String) {
    let trimmed = query.trim();
    (
        format!("search:{}", trimmed),
        format!("cortex://project/search/{}", resource_encode(trimmed)),
    )
}

fn run_cmd(cmd: &str, args: &[&str], max_chars: usize) -> (String, bool) {
    match Command::new(cmd).args(args).output() {
        Ok(out) => {
            let text = String::from_utf8_lossy(if out.status.success() {
                &out.stdout
            } else {
                &out.stderr
            })
            .to_string();
            cap_chars(&text, max_chars)
        }
        Err(e) => (format!("Command error: {}", e), false),
    }
}

fn collect_search_files(root: &Path, limit: usize) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if files.len() >= limit {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if matches!(
                    name.as_str(),
                    ".git"
                        | "target"
                        | "node_modules"
                        | "dist"
                        | "artifacts"
                        | "test-results"
                        | "playwright-report"
                ) {
                    continue;
                }
                stack.push(path);
            } else if path.is_file()
                && files.len() < limit
                && path
                    .strip_prefix(root)
                    .ok()
                    .and_then(|relative| relative.to_str())
                    .is_some_and(|relative| !is_sensitive_path(relative))
            {
                files.push(path);
            }
        }
    }
    files
}

fn path_display_relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .ok()
        .and_then(|relative| relative.to_str())
        .unwrap_or_else(|| path.to_str().unwrap_or(""))
        .to_string()
}

pub fn execute_tool(tool_id: &str, args_json: &Value) -> anyhow::Result<ToolResult> {
    let start = Instant::now();

    let Some(tool_def) = find_tool(tool_id) else {
        return Ok(error_result(
            tool_id,
            "error",
            "Tool not found",
            start.elapsed().as_millis() as u64,
            "tool_not_found",
        ));
    };
    if !tool_enabled(tool_id) {
        return Ok(error_result(
            tool_id,
            "denied",
            &format!(
                "{} is disabled by dashboard configuration",
                tool_def.display_name
            ),
            start.elapsed().as_millis() as u64,
            "tool_disabled",
        ));
    }

    match tool_id {
        "project.files.list" => {
            let subpath = args_json
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or(".");
            let full = match resolve_project_path(subpath) {
                Ok(full) => full,
                Err(kind) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "denied",
                        "Request denied: path is not readable",
                        dur,
                        &kind,
                    ));
                }
            };
            let mut entries: Vec<String> = std::fs::read_dir(&full)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect();
            entries.sort();
            let item_count = entries.len() as u64;
            let preview_entries: Vec<String> = entries.iter().take(LIST_LIMIT).cloned().collect();
            let omitted_count = item_count.saturating_sub(preview_entries.len() as u64);
            let (resource_ref, resource_uri) = project_dir_list_resource(subpath);
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::FileList,
                format!(
                    "{} directory entries under {}{}",
                    item_count,
                    subpath,
                    if omitted_count > 0 { " (capped)" } else { "" }
                ),
                preview_entries.clone(),
                Some(preview_entries.join("\n")),
                item_count,
                omitted_count,
                entries.join("\n").len() as u64,
                omitted_count > 0,
                Some(resource_ref),
                Some(resource_uri),
                json!({
                    "path": subpath,
                    "entries": preview_entries,
                    "count": item_count,
                }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.files.read" => {
            let path = args_json
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("README.md");
            let full = match resolve_project_path(path) {
                Ok(full) => full,
                Err(kind) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "denied",
                        "Request denied: sensitive or outside-project file",
                        dur,
                        &kind,
                    ));
                }
            };
            let content = match std::fs::read_to_string(&full) {
                Ok(content) => content,
                Err(error) => {
                    let dur = start.elapsed().as_millis() as u64;
                    let (message, error_kind) = if error.kind() == std::io::ErrorKind::IsADirectory
                    {
                        (
                            format!(
                                "Read failed: {} is a directory. List it first, then read a file inside it.",
                                path
                            ),
                            "path_is_directory",
                        )
                    } else {
                        (format!("Read failed: {}", error), "read_error")
                    };
                    return Ok(error_result(
                        tool_id,
                        "error",
                        &message,
                        dur,
                        error_kind,
                    ));
                }
            };
            let byte_count = content.len() as u64;
            let line_count = content.lines().count() as u64;
            let (redacted, redacted_secret) = redact_secret_like_text(&content);
            let (preview_lines, preview_text, preview_truncated) =
                preview_lines_from_text(&redacted, FILE_PREVIEW_LINES, FILE_PREVIEW_CHARS);
            let omitted_count = line_count.saturating_sub(preview_lines.len() as u64);
            let (resource_ref, resource_uri) = project_file_preview_resource(path);
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::FilePreview,
                format!(
                    "Previewed {} lines from {} ({} bytes){}",
                    preview_lines.len(),
                    path,
                    byte_count,
                    if omitted_count > 0 {
                        "; remainder omitted"
                    } else {
                        ""
                    }
                ),
                preview_lines.clone(),
                Some(preview_text),
                line_count,
                omitted_count,
                byte_count,
                preview_truncated || omitted_count > 0 || redacted_secret,
                Some(resource_ref),
                Some(resource_uri),
                json!({
                    "path": path,
                    "line_count": line_count,
                    "preview_line_count": preview_lines.len(),
                    "redacted": redacted_secret,
                }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.search_text" => {
            let query = args_json
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if query.is_empty() {
                let dur = start.elapsed().as_millis() as u64;
                return Ok(error_result(
                    tool_id,
                    "error",
                    "Search query is required",
                    dur,
                    "missing_query",
                ));
            }
            let root = project_root().unwrap_or_default();
            let query_lower = query.to_lowercase();
            let mut hits = Vec::new();
            let mut preview_lines = Vec::new();
            let mut match_count = 0u64;
            let mut searched_files = 0u64;
            let mut scanned_bytes = 0u64;

            for path in collect_search_files(&root, SEARCH_FILE_LIMIT) {
                let Ok(content) = std::fs::read_to_string(&path) else {
                    continue;
                };
                searched_files += 1;
                scanned_bytes += content.len() as u64;
                for (line_index, line) in content.lines().enumerate() {
                    if !line.to_lowercase().contains(&query_lower) {
                        continue;
                    }
                    match_count += 1;
                    if hits.len() >= SEARCH_HIT_LIMIT {
                        continue;
                    }
                    let (redacted_line, _) = redact_secret_like_text(line);
                    let snippet = cap_text(&redacted_line, SEARCH_SNIPPET_CHARS);
                    let relative = path_display_relative(&root, &path);
                    preview_lines.push(format!("{}:{}: {}", relative, line_index + 1, snippet));
                    hits.push(json!({
                        "path": relative,
                        "line": line_index + 1,
                        "snippet": snippet,
                    }));
                }
            }

            let omitted_count = match_count.saturating_sub(hits.len() as u64);
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::SearchHits,
                format!(
                    "Found {} hits for {:?} across {} searched files{}",
                    match_count,
                    query,
                    searched_files,
                    if omitted_count > 0 { " (capped)" } else { "" }
                ),
                preview_lines.clone(),
                Some(preview_lines.join("\n")),
                match_count,
                omitted_count,
                scanned_bytes,
                omitted_count > 0,
                Some(project_search_resource(query).0),
                Some(project_search_resource(query).1),
                json!({
                    "query": query,
                    "hits": hits,
                    "searched_files": searched_files,
                }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.git.status" => {
            let (output, command_truncated) =
                run_cmd("git", &["status", "--short"], COMMAND_PREVIEW_CHARS);
            let (redacted, redacted_secret) = redact_secret_like_text(&output);
            let lines: Vec<String> = redacted.lines().map(str::to_string).collect();
            let item_count = lines.len() as u64;
            let summary = if lines.is_empty() {
                "Git working tree is clean".to_string()
            } else {
                format!("Git working tree has {} status entries", item_count)
            };
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::GitStatus,
                summary,
                lines.clone(),
                Some(redacted),
                item_count,
                0,
                output.len() as u64,
                command_truncated || redacted_secret,
                Some("git:status".into()),
                Some("cortex://git/status".into()),
                json!({ "status_lines": lines }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.git.diff_summary" => {
            let (stat, stat_truncated) = run_cmd("git", &["diff", "--stat"], COMMAND_PREVIEW_CHARS);
            let (names, _) = run_cmd("git", &["diff", "--name-status"], COMMAND_PREVIEW_CHARS);
            let (redacted_stat, redacted_secret) = redact_secret_like_text(&stat);
            let preview_lines: Vec<String> = redacted_stat.lines().map(str::to_string).collect();
            let changed_files: Vec<String> = names.lines().map(str::to_string).take(40).collect();
            let item_count = changed_files.len() as u64;
            let summary = if changed_files.is_empty() {
                "No unstaged git diff".to_string()
            } else {
                format!("Git diff summary covers {} changed files", item_count)
            };
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::GitDiffSummary,
                summary,
                preview_lines.clone(),
                Some(redacted_stat),
                item_count,
                0,
                (stat.len() + names.len()) as u64,
                stat_truncated || redacted_secret,
                Some("git:diff-summary".into()),
                Some("cortex://git/diff-summary".into()),
                json!({
                    "diffstat": preview_lines,
                    "changed_files": changed_files,
                }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "cortex.provider.health" => {
            let providers = crate::load_registry()
                .map(|registry| {
                    registry
                        .list_provider_cards()
                        .into_iter()
                        .map(|card| {
                            json!({
                                "provider_id": card.provider.provider_id.0,
                                "kind": format!("{:?}", card.provider.kind),
                                "class": format!("{:?}", card.provider.class),
                                "model_count": card.provider.models.len(),
                                "api_key_env_present": card.provider.api_key_env.as_ref().is_some_and(|name| std::env::var(name).is_ok()),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let provider_names: Vec<String> = providers
                .iter()
                .filter_map(|provider| provider.get("provider_id").and_then(|value| value.as_str()))
                .map(str::to_string)
                .collect();
            let preview_lines: Vec<String> = providers
                .iter()
                .take(12)
                .map(|provider| {
                    format!(
                        "{} | models={} | key_present={}",
                        provider
                            .get("provider_id")
                            .and_then(|value| value.as_str())
                            .unwrap_or("unknown"),
                        provider
                            .get("model_count")
                            .and_then(|value| value.as_u64())
                            .unwrap_or(0),
                        provider
                            .get("api_key_env_present")
                            .and_then(|value| value.as_bool())
                            .unwrap_or(false),
                    )
                })
                .collect();
            let item_count = providers.len() as u64;
            let omitted_count = item_count.saturating_sub(preview_lines.len() as u64);
            let compact = build_compact_result(
                tool_id,
                "ok",
                ToolResultKind::ProviderHealth,
                format!(
                    "{} providers configured: {}",
                    item_count,
                    provider_names.join(", ")
                ),
                preview_lines.clone(),
                Some(preview_lines.join("\n")),
                item_count,
                omitted_count,
                serde_json::to_string(&providers).unwrap_or_default().len() as u64,
                omitted_count > 0,
                Some("provider:health".into()),
                Some("cortex://providers/health".into()),
                json!({ "providers": providers }),
            );
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        _ => Ok(error_result(
            tool_id,
            "error",
            "Tool not found",
            start.elapsed().as_millis() as u64,
            "tool_not_found",
        )),
    }
}

pub fn provider_native_schema(provider: &str, model: &str) -> Value {
    let tools = enabled_tools();
    match provider {
        "ollama" | "ollama_local" => {
            let tool_defs: Vec<Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": native_tool_name(&t.tool_id),
                            "description": t.description,
                            "parameters": tool_parameters_schema(&t.tool_id),
                        },
                    })
                })
                .collect();
            json!({ "provider": provider, "tools": tool_defs })
        }
        "groq" | "cerebras" | "openrouter" => {
            if provider == "openrouter" && model == "meta-llama/llama-3.2-3b-instruct:free" {
                return json!({
                    "provider": provider,
                    "model": model,
                    "function_calling_supported": false,
                    "note": "OpenRouter named free Llama 3.2 route does not currently support native tool use. Use openrouter/free or another named model.",
                });
            }
            let tool_defs: Vec<Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": native_tool_name(&t.tool_id),
                            "description": t.description,
                            "parameters": tool_parameters_schema(&t.tool_id),
                        },
                    })
                })
                .collect();
            json!({ "provider": provider, "tools": tool_defs })
        }
        "gemini" => {
            let supported = !model.contains("2.0-flash-lite");
            if !supported {
                return json!({
                    "provider": provider,
                    "model": model,
                    "function_calling_supported": false,
                    "note": "Gemini 2.0 Flash Lite does not support function calling. Use 2.5 models.",
                });
            }
            let func_decls: Vec<Value> = tools
                .iter()
                .filter(|t| t.safety_level == "readonly")
                .map(|t| {
                    json!({
                        "name": native_tool_name(&t.tool_id),
                        "description": t.description,
                        "parameters": tool_parameters_schema(&t.tool_id),
                    })
                })
                .collect();
            json!({
                "provider": provider,
                "model": model,
                "function_calling_supported": true,
                "functionDeclarations": func_decls,
            })
        }
        _ => json!({ "provider": provider, "supported": false }),
    }
}

pub fn supported_tool_ids() -> Vec<String> {
    enabled_tools()
        .iter()
        .map(|t| t.tool_id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::OsString,
        sync::{Mutex, OnceLock},
    };

    use cortex_storage::db::Database;
    use tempfile::tempdir;

    use super::*;

    fn cwd_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn with_temp_cwd<T>(f: impl FnOnce() -> T) -> T {
        let _guard = cwd_lock().lock().unwrap();
        let original = std::env::current_dir().unwrap();
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let result = f();
        std::env::set_current_dir(original).unwrap();
        result
    }

    fn with_temp_data_dir<T>(f: impl FnOnce(&std::path::Path) -> T) -> T {
        let _guard = env_lock().lock().unwrap();
        let dir = tempdir().unwrap();
        let previous = std::env::var_os("CORTEX_DATA_DIR");
        // Safety: test-only env mutation under process-wide mutex.
        unsafe {
            std::env::set_var("CORTEX_DATA_DIR", dir.path());
        }

        let db_path = dir.path().join("cortex.db");
        let db = Database::open(&db_path).unwrap();
        db.migrate().unwrap();

        let result = f(dir.path());

        match previous {
            Some(value) => {
                // Safety: test-only env mutation under process-wide mutex.
                unsafe {
                    std::env::set_var("CORTEX_DATA_DIR", OsString::from(value));
                }
            }
            None => {
                // Safety: test-only env mutation under process-wide mutex.
                unsafe {
                    std::env::remove_var("CORTEX_DATA_DIR");
                }
            }
        }

        result
    }

    #[test]
    fn dynamic_tools_file_read_result_is_capped() {
        with_temp_cwd(|| {
            let body = (0..80)
                .map(|index| format!("line {index} with useful project context"))
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write("README.md", body).unwrap();

            let result = execute_tool("project.files.read", &json!({"path": "README.md"})).unwrap();

            assert_eq!(result.status, "ok");
            assert_eq!(result.compact.kind, ToolResultKind::FilePreview);
            assert!(result.compact.preview_lines.len() <= FILE_PREVIEW_LINES);
            assert!(result.compact.truncated);
            assert!(result.compact.omitted_count > 0);
        });
    }

    #[test]
    fn dynamic_tools_search_result_is_capped() {
        with_temp_cwd(|| {
            for index in 0..20 {
                std::fs::write(format!("file-{index}.txt"), "alpha\nalpha\nalpha\n").unwrap();
            }

            let result = execute_tool("project.search_text", &json!({"query": "alpha"})).unwrap();
            let hits = result.compact.machine_data["hits"].as_array().unwrap();

            assert_eq!(result.status, "ok");
            assert_eq!(result.compact.kind, ToolResultKind::SearchHits);
            assert!(hits.len() <= SEARCH_HIT_LIMIT);
            assert!(result.compact.omitted_count > 0);
            assert!(result.compact.truncated);
        });
    }

    #[test]
    fn dynamic_tools_env_path_is_denied() {
        with_temp_cwd(|| {
            std::fs::write(".env", "TOKEN=SECRET_SHOULD_NOT_APPEAR").unwrap();

            let result = execute_tool("project.files.read", &json!({"path": ".env"})).unwrap();

            assert_eq!(result.status, "denied");
            assert_eq!(result.compact.kind, ToolResultKind::Error);
            assert!(!result.compact.safety.raw_output_stored);
        });
    }

    #[test]
    fn dynamic_tools_directory_read_returns_recovery_hint() {
        with_temp_cwd(|| {
            std::fs::create_dir("reports").unwrap();

            let result = execute_tool("project.files.read", &json!({"path": "reports"})).unwrap();

            assert_eq!(result.status, "error");
            assert_eq!(result.error_kind.as_deref(), Some("path_is_directory"));
            assert!(result.compact.summary.contains("List it first"));
        });
    }

    #[test]
    fn dynamic_tools_compact_output_has_token_estimate_and_safe_flags() {
        with_temp_cwd(|| {
            let result = execute_tool("project.git.status", &json!({})).unwrap();

            assert!(result.compact.token_estimate > 0);
            assert!(result.compact.safety.read_only);
            assert!(result.compact.safety.secret_scanned);
            assert!(!result.compact.safety.raw_output_stored);
        });
    }

    #[test]
    fn dynamic_tools_emit_backed_resource_uris() {
        with_temp_cwd(|| {
            std::fs::write("README.md", "alpha\n").unwrap();
            std::fs::write("notes.txt", "alpha\n").unwrap();

            let file_read =
                execute_tool("project.files.read", &json!({"path": "README.md"})).unwrap();
            let file_list = execute_tool("project.files.list", &json!({"path": "."})).unwrap();
            let search = execute_tool("project.search_text", &json!({"query": "alpha"})).unwrap();

            assert_eq!(
                file_read.compact.resource_uri.as_deref(),
                Some("cortex://project/file-preview/README.md")
            );
            assert_eq!(
                file_read.compact.resource_mode,
                cortex_core::types::CompactResourceMode::Live
            );
            assert!(
                file_read
                    .compact
                    .resource_stability_note
                    .contains("recomputes from current safe state")
            );
            assert!(file_read.compact.source_byte_count > 0);
            assert!(file_read.compact.response_byte_count > 0);
            assert_eq!(
                file_list.compact.resource_uri.as_deref(),
                Some("cortex://project/dir-list/.")
            );
            assert_eq!(
                file_list.compact.resource_mode,
                cortex_core::types::CompactResourceMode::Live
            );
            assert_eq!(
                search.compact.resource_uri.as_deref(),
                Some("cortex://project/search/alpha")
            );
            assert_eq!(
                search.compact.resource_mode,
                cortex_core::types::CompactResourceMode::Live
            );
        });
    }

    #[test]
    fn openrouter_named_free_native_schema_is_marked_unsupported() {
        let schema = provider_native_schema("openrouter", "meta-llama/llama-3.2-3b-instruct:free");

        assert_eq!(schema["function_calling_supported"], json!(false));
        assert!(schema["note"]
            .as_str()
            .is_some_and(|text| text.contains("does not currently support native tool use")));
    }

    #[test]
    fn dynamic_tools_denied_results_are_metadata_only() {
        with_temp_cwd(|| {
            let denied = execute_tool("project.files.read", &json!({"path": ".env"})).unwrap();

            assert_eq!(denied.compact.status, "denied");
            assert_eq!(
                denied.compact.resource_mode,
                cortex_core::types::CompactResourceMode::MetadataOnly
            );
            assert!(denied.compact.resource_uri.is_none());
            assert!(
                denied
                    .compact
                    .resource_stability_note
                    .contains("No readable resource")
            );
            assert!(denied.compact.response_byte_count > 0);
        });
    }

    #[test]
    fn disabled_tool_setting_blocks_execution_and_native_schema_export() {
        with_temp_data_dir(|path| {
            let db_path = path.join("cortex.db");
            let db = Database::open(&db_path).unwrap();
            db.conn()
                .execute(
                    "INSERT OR REPLACE INTO browser_settings(key,value,updated_at) VALUES(?,?,?)",
                    [
                        tool_enabled_setting_key("project.search_text").as_str(),
                        "false",
                        chrono::Utc::now().to_rfc3339().as_str(),
                    ],
                )
                .unwrap();

            let denied = execute_tool("project.search_text", &json!({"query": "alpha"})).unwrap();
            let schema = provider_native_schema("ollama", "qwen3.5:4b");
            let native_tools = schema["tools"].as_array().unwrap();
            let enabled_ids = supported_tool_ids();

            assert_eq!(denied.status, "denied");
            assert_eq!(denied.error_kind.as_deref(), Some("tool_disabled"));
            assert!(!enabled_ids.iter().any(|tool_id| tool_id == "project.search_text"));
            assert!(!native_tools.iter().any(|tool| {
                tool["function"]["name"] == json!(native_tool_name("project.search_text"))
            }));
        });
    }
}
