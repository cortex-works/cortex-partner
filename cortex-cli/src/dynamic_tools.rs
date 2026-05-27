use std::{
    collections::HashMap,
    fmt::Write,
    path::{Component, Path, PathBuf},
    process::Command,
    time::Instant,
};

use cortex_core::write_executor::{
    WriteExecutionResult, execute_write_plan_in_fixture, rollback_write_execution_in_fixture,
};
use cortex_core::write_plan::{
    DEFAULT_DIFF_PREVIEW_MAX_LINES, WritePlan, WritePlanDirtyTreePolicyStatus,
    WritePlanOperationKind, WritePlanRequest, build_dry_run_write_plan,
};
use cortex_core::{
    types::{CompactToolResult, ToolResultCompression, ToolResultKind, ToolResultSafety},
    valve::hash_input,
};
use cortex_storage::{
    config_store::{
        BUILTIN_PROVIDER_ORIGIN, CUSTOM_PROVIDER_ORIGIN, ManagedDynamicToolDefinition,
        load_custom_dynamic_tool_definitions,
    },
    db::Database,
};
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

fn builtin_tool(
    tool_id: &str,
    display_name: &str,
    description: &str,
    category: &str,
    safety_level: &str,
    enabled_by_default: bool,
    requires_project_root: bool,
) -> ToolDef {
    ToolDef {
        tool_id: tool_id.to_string(),
        display_name: display_name.to_string(),
        description: description.to_string(),
        category: category.to_string(),
        safety_level: safety_level.to_string(),
        enabled_by_default,
        requires_project_root,
        management_origin: BUILTIN_PROVIDER_ORIGIN.to_string(),
        delegate_tool_id: tool_id.to_string(),
    }
}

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
        builtin_tool(
            "project.files.list",
            "List Project Files",
            "List capped directory entries under the project root",
            "project_readonly",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "project.files.read",
            "Read Project File",
            "Return a capped preview for a project file; denies .env and key material",
            "project_readonly",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "project.search_text",
            "Search Project Text",
            "Return capped text search hits under the project root",
            "project_readonly",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "project.todo.scan",
            "Scan TODO Markers",
            "Scan capped TODO, FIXME, XXX, and HACK markers under the project root",
            "project_processing",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "project.git.status",
            "Git Status",
            "Return a concise git status summary",
            "git_readonly",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "project.git.diff_summary",
            "Git Diff Summary",
            "Return a concise git diffstat summary",
            "git_readonly",
            "readonly",
            true,
            true,
        ),
        builtin_tool(
            "cortex.provider.health",
            "Provider Health",
            "Return configured provider health metadata without secrets",
            "cortex_status",
            "readonly",
            true,
            false,
        ),
        builtin_tool(
            "project.files.write_plan",
            "Write Plan Preview",
            "Build a dry-run single-file write plan preview with diff preview and safety findings",
            "project_write_preview",
            "write_preview",
            true,
            true,
        ),
        builtin_tool(
            "project.files.fixture_apply",
            "Fixture Apply",
            "Apply a dry-run write plan only inside an explicit or auto-created temp fixture root",
            "project_fixture_write",
            "fixture_write",
            true,
            false,
        ),
        builtin_tool(
            "project.files.fixture_rollback",
            "Fixture Rollback",
            "Rollback a prior fixture-only write execution inside the recorded temp fixture root",
            "project_fixture_write",
            "fixture_write",
            true,
            false,
        ),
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
    pub management_origin: String,
    pub delegate_tool_id: String,
}

pub fn builtin_tools() -> Vec<ToolDef> {
    default_tool_catalog()
}

pub fn list_tools_with_db(db: &Database) -> Vec<ToolDef> {
    tool_catalog_with_db(db)
}

pub fn list_tools() -> Vec<ToolDef> {
    match browser_settings_db() {
        Some(db) => tool_catalog_with_db(&db),
        None => default_tool_catalog(),
    }
}

pub fn tool_enabled_setting_key(tool_id: &str) -> String {
    format!("{TOOL_ENABLED_KEY_PREFIX}{tool_id}{TOOL_ENABLED_KEY_SUFFIX}")
}

fn tool_id_from_setting_key(key: &str) -> Option<String> {
    key.strip_prefix(TOOL_ENABLED_KEY_PREFIX)
        .and_then(|value| value.strip_suffix(TOOL_ENABLED_KEY_SUFFIX))
        .map(str::to_string)
}

fn tool_catalog_with_db(db: &Database) -> Vec<ToolDef> {
    let builtin = default_tool_catalog();
    let custom = load_custom_dynamic_tool_definitions(db)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|definition| tool_from_custom_definition(&builtin, definition))
        .collect::<Vec<_>>();

    let mut catalog = builtin;
    catalog.extend(custom);
    catalog
}

fn tool_from_custom_definition(
    builtin_catalog: &[ToolDef],
    definition: ManagedDynamicToolDefinition,
) -> Option<ToolDef> {
    if builtin_catalog
        .iter()
        .any(|tool| tool.tool_id == definition.tool_id)
    {
        return None;
    }

    let delegate = builtin_catalog
        .iter()
        .find(|tool| tool.tool_id == definition.delegate_tool_id)?;

    Some(ToolDef {
        tool_id: definition.tool_id,
        display_name: definition.display_name,
        description: definition.description,
        category: definition.category,
        safety_level: delegate.safety_level.clone(),
        enabled_by_default: definition.enabled_by_default,
        requires_project_root: delegate.requires_project_root,
        management_origin: CUSTOM_PROVIDER_ORIGIN.to_string(),
        delegate_tool_id: delegate.tool_id.clone(),
    })
}

fn find_tool(tool_id: &str) -> Option<ToolDef> {
    list_tools()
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
    let Some(tool) = tool_catalog_with_db(db)
        .into_iter()
        .find(|tool| tool.tool_id == tool_id)
    else {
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
    tool_catalog_with_db(db)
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

fn provider_native_enabled_tools() -> Vec<ToolDef> {
    enabled_tools()
        .into_iter()
        .filter(|tool| tool.safety_level == "readonly")
        .collect()
}

pub fn provider_native_supported_tool_ids() -> Vec<String> {
    provider_native_enabled_tools()
        .into_iter()
        .map(|tool| tool.tool_id)
        .collect()
}

pub fn native_tool_name(tool_id: &str) -> String {
    tool_id.replace('.', "_")
}

pub fn canonical_tool_id_from_native(name: &str) -> Option<String> {
    list_tools()
        .iter()
        .find(|tool| native_tool_name(&tool.tool_id) == name)
        .map(|tool| tool.tool_id.clone())
}

fn tool_parameters_schema(tool_id: &str) -> Value {
    let delegate_tool_id = find_tool(tool_id)
        .map(|tool| tool.delegate_tool_id)
        .unwrap_or_else(|| tool_id.to_string());

    match delegate_tool_id.as_str() {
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
        "project.todo.scan" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Optional project-relative file or directory to scope the marker scan. Defaults to project root."
                },
                "markers": {
                    "type": "array",
                    "description": "Optional marker list. Defaults to TODO, FIXME, XXX, HACK.",
                    "items": { "type": "string" }
                }
            }
        }),
        "project.files.write_plan" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Project-relative target file path for the dry-run write plan."
                },
                "kind": {
                    "type": "string",
                    "enum": ["replace", "patch", "create", "delete"],
                    "description": "Write operation kind. Defaults to replace."
                },
                "summary": {
                    "type": "string",
                    "description": "Short operator-facing summary for the proposed change."
                },
                "proposed_text": {
                    "type": "string",
                    "description": "Optional proposed file content or patch body used to build the preview."
                },
                "max_preview_lines": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 128,
                    "description": "Maximum diff preview lines to keep in the dry-run plan."
                }
            },
            "required": ["path"]
        }),
        "project.files.fixture_apply" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "plan": {
                    "type": "object",
                    "description": "Write plan object from project.files.write_plan machine_data.plan."
                },
                "plan_json": {
                    "type": "string",
                    "description": "Serialized write plan JSON if an object value is unavailable."
                },
                "fixture_root": {
                    "type": "string",
                    "description": "Optional existing temp fixture root. If omitted, the tool creates one under the OS temp directory."
                }
            }
        }),
        "project.files.fixture_rollback" => json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "execution": {
                    "type": "object",
                    "description": "Fixture execution result object from project.files.fixture_apply machine_data.execution."
                },
                "execution_json": {
                    "type": "string",
                    "description": "Serialized fixture execution JSON if an object value is unavailable."
                }
            }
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
        safety_level: find_tool(&compact.tool_id)
            .map(|tool| tool.safety_level)
            .unwrap_or_else(|| "readonly".to_string()),
        error_kind,
        compact,
    }
}

fn default_todo_markers() -> Vec<String> {
    vec!["TODO", "FIXME", "XXX", "HACK"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

fn scan_target_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    collect_search_files(path, SEARCH_FILE_LIMIT)
}

fn parse_write_plan_kind(args_json: &Value) -> Result<WritePlanOperationKind, String> {
    let raw = args_json
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or("replace");
    match raw {
        "replace" => Ok(WritePlanOperationKind::Replace),
        "patch" => Ok(WritePlanOperationKind::Patch),
        "create" => Ok(WritePlanOperationKind::Create),
        "delete" => Ok(WritePlanOperationKind::Delete),
        _ => Err(format!("unsupported write plan kind: {raw}")),
    }
}

fn parse_write_plan(args_json: &Value) -> Result<WritePlan, String> {
    if let Some(plan) = args_json.get("plan") {
        return serde_json::from_value(plan.clone())
            .map_err(|error| format!("invalid plan object: {error}"));
    }
    if let Some(plan_json) = args_json.get("plan_json").and_then(|value| value.as_str()) {
        return serde_json::from_str(plan_json)
            .map_err(|error| format!("invalid plan_json payload: {error}"));
    }
    Err("missing plan or plan_json".into())
}

fn parse_write_execution(args_json: &Value) -> Result<WriteExecutionResult, String> {
    if let Some(execution) = args_json.get("execution") {
        return serde_json::from_value(execution.clone())
            .map_err(|error| format!("invalid execution object: {error}"));
    }
    if let Some(execution_json) = args_json
        .get("execution_json")
        .and_then(|value| value.as_str())
    {
        return serde_json::from_str(execution_json)
            .map_err(|error| format!("invalid execution_json payload: {error}"));
    }
    Err("missing execution or execution_json".into())
}

fn ensure_fixture_root(requested: Option<&str>) -> Result<PathBuf, String> {
    let path = requested.map(PathBuf::from).unwrap_or_else(|| {
        std::env::temp_dir()
            .join("cortex-partner-fixtures")
            .join(uuid::Uuid::new_v4().to_string())
    });
    std::fs::create_dir_all(&path)
        .map_err(|error| format!("failed to create fixture root {}: {error}", path.display()))?;
    Ok(path)
}

fn compact_from_write_plan(tool_id: &str, path: &str, plan: &WritePlan) -> CompactToolResult {
    let operation = plan.operations.first();
    let preview_text = operation.and_then(|value| value.diff_preview.clone());
    let preview_lines: Vec<String> = preview_text
        .as_deref()
        .map(|text| {
            text.lines()
                .take(FILE_PREVIEW_LINES)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_else(|| {
            plan.safety_report
                .safety_findings
                .iter()
                .take(FILE_PREVIEW_LINES)
                .map(|finding| format!("{}: {}", finding.code, finding.message))
                .collect()
        });
    let status = if plan.blocked_reason.is_some() {
        "blocked"
    } else {
        "ok"
    };
    let summary = if let Some(blocked_reason) = plan.blocked_reason.as_deref() {
        format!(
            "Dry-run write plan for {} is blocked: {}",
            path, blocked_reason
        )
    } else {
        format!(
            "Dry-run {:?} plan ready for {} with {} preview lines",
            operation
                .map(|value| value.operation_kind.clone())
                .unwrap_or(WritePlanOperationKind::Replace),
            path,
            preview_lines.len()
        )
    };
    let mut compact = build_compact_result(
        tool_id,
        status,
        ToolResultKind::TextSummary,
        summary,
        preview_lines,
        preview_text,
        plan.operations.len() as u64,
        0,
        serde_json::to_string(plan).unwrap_or_default().len() as u64,
        operation.is_some_and(|value| value.diff_preview_truncated),
        Some(format!("write-plan:{}", plan.plan_id)),
        None,
        json!({
            "plan": plan,
            "sandbox_eligible": plan.sandbox_eligible,
            "sandbox_reason": plan.sandbox_reason,
            "approval_required": plan.approval_required,
            "blocked_reason": plan.blocked_reason,
        }),
    );
    compact.safety.read_only = true;
    compact.recompute_response_byte_count();
    compact
}

fn compact_from_fixture_execution(
    tool_id: &str,
    execution: &WriteExecutionResult,
    rolled_back: bool,
) -> CompactToolResult {
    let preview_lines: Vec<String> = if !execution.blockers.is_empty() {
        execution
            .blockers
            .iter()
            .take(FILE_PREVIEW_LINES)
            .map(|blocker| blocker.message.clone())
            .collect()
    } else {
        let mut lines = Vec::new();
        if let Some(fixture_root) = execution.fixture_root.as_deref() {
            lines.push(format!("fixture_root={fixture_root}"));
        }
        for file in execution
            .files
            .iter()
            .take(FILE_PREVIEW_LINES.saturating_sub(lines.len()))
        {
            lines.push(format!(
                "{} | applied={} restored={} deleted={}",
                file.target_path, file.applied, file.restored, file.deleted
            ));
        }
        if lines.is_empty() {
            lines = execution
                .audit_events
                .iter()
                .take(FILE_PREVIEW_LINES)
                .map(|event| event.detail.clone())
                .collect();
        }
        lines
    };
    let preview_text = (!preview_lines.is_empty()).then(|| preview_lines.join("\n"));
    let status = if execution.blockers.is_empty() {
        "ok"
    } else {
        "blocked"
    };
    let summary = if let Some(blocked_reason) = execution.blocked_reason.as_deref() {
        format!("Fixture write blocked: {blocked_reason}")
    } else if rolled_back {
        format!(
            "Fixture rollback completed for {} file(s)",
            execution.files.len()
        )
    } else {
        format!(
            "Fixture apply completed for {} file(s)",
            execution.files.len()
        )
    };
    let mut compact = build_compact_result(
        tool_id,
        status,
        ToolResultKind::TextSummary,
        summary,
        preview_lines,
        preview_text,
        execution.files.len() as u64,
        0,
        serde_json::to_string(execution).unwrap_or_default().len() as u64,
        false,
        Some(format!("fixture-execution:{}", execution.execution_id)),
        None,
        json!({
            "execution": execution,
            "fixture_root": execution.fixture_root,
            "rolled_back": rolled_back,
            "repo_mutated": execution.repo_mutated,
            "production_mutated": execution.production_mutated,
        }),
    );
    compact.safety.read_only = false;
    compact.recompute_response_byte_count();
    compact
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

    let handler_tool_id = tool_def.delegate_tool_id.clone();

    match handler_tool_id.as_str() {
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
                    return Ok(error_result(tool_id, "error", &message, dur, error_kind));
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
        "project.todo.scan" => {
            let subpath = args_json
                .get("path")
                .and_then(|value| value.as_str())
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
            let markers: Vec<String> = args_json
                .get("markers")
                .and_then(|value| value.as_array())
                .map(|values| {
                    values
                        .iter()
                        .filter_map(|value| value.as_str())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .filter(|values| !values.is_empty())
                .unwrap_or_else(default_todo_markers);
            let lowered_markers: Vec<String> =
                markers.iter().map(|value| value.to_lowercase()).collect();
            let mut hits = Vec::new();
            let mut preview_lines = Vec::new();
            let mut match_count = 0u64;
            let mut scanned_files = 0u64;
            let mut scanned_bytes = 0u64;

            for path in scan_target_files(&full) {
                let Ok(content) = std::fs::read_to_string(&path) else {
                    continue;
                };
                scanned_files += 1;
                scanned_bytes += content.len() as u64;
                for (line_index, line) in content.lines().enumerate() {
                    let lowered = line.to_lowercase();
                    if !lowered_markers
                        .iter()
                        .any(|marker| lowered.contains(marker))
                    {
                        continue;
                    }
                    match_count += 1;
                    if hits.len() >= SEARCH_HIT_LIMIT {
                        continue;
                    }
                    let (redacted_line, _) = redact_secret_like_text(line);
                    let snippet = cap_text(&redacted_line, SEARCH_SNIPPET_CHARS);
                    let relative = project_root()
                        .and_then(|root| {
                            path.strip_prefix(root)
                                .ok()
                                .map(|value| value.to_path_buf())
                        })
                        .unwrap_or(path.clone())
                        .to_string_lossy()
                        .to_string();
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
                    "Found {} backlog markers across {} scanned files{}",
                    match_count,
                    scanned_files,
                    if omitted_count > 0 { " (capped)" } else { "" }
                ),
                preview_lines.clone(),
                Some(preview_lines.join("\n")),
                match_count,
                omitted_count,
                scanned_bytes,
                omitted_count > 0,
                Some("processing:todo-scan".into()),
                Some("cortex://project/todo-scan".into()),
                json!({
                    "markers": markers,
                    "hits": hits,
                    "scanned_files": scanned_files,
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
        "project.files.write_plan" => {
            let path = args_json
                .get("path")
                .and_then(|value| value.as_str())
                .unwrap_or("README.md");
            let kind = match parse_write_plan_kind(args_json) {
                Ok(kind) => kind,
                Err(message) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "error",
                        &message,
                        dur,
                        "invalid_write_kind",
                    ));
                }
            };
            let summary = args_json
                .get("summary")
                .and_then(|value| value.as_str())
                .unwrap_or("dynamic write-plan preview");
            let proposed_text = args_json
                .get("proposed_text")
                .and_then(|value| value.as_str())
                .map(str::to_string);
            let max_preview_lines = args_json
                .get("max_preview_lines")
                .and_then(|value| value.as_u64())
                .map(|value| value.clamp(1, 128) as usize)
                .unwrap_or(DEFAULT_DIFF_PREVIEW_MAX_LINES);

            let plan = build_dry_run_write_plan(
                &project_root().unwrap_or_default(),
                WritePlanRequest {
                    requested_by: "dynamic_tools.project.files.write_plan".to_string(),
                    operation_kind: kind,
                    target_path_display: path.to_string(),
                    summary: summary.to_string(),
                    proposed_text,
                    max_preview_lines,
                    dirty_tree_policy_status: WritePlanDirtyTreePolicyStatus::Unknown,
                },
            );
            let compact = compact_from_write_plan(tool_id, path, &plan);
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.files.fixture_apply" => {
            let plan = match parse_write_plan(args_json) {
                Ok(plan) => plan,
                Err(message) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "error",
                        &message,
                        dur,
                        "missing_plan",
                    ));
                }
            };
            let fixture_root = match ensure_fixture_root(
                args_json
                    .get("fixture_root")
                    .and_then(|value| value.as_str()),
            ) {
                Ok(path) => path,
                Err(message) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "error",
                        &message,
                        dur,
                        "fixture_root_error",
                    ));
                }
            };
            let execution = execute_write_plan_in_fixture(&plan, &fixture_root);
            let compact = compact_from_fixture_execution(tool_id, &execution, false);
            Ok(result_from_compact(
                compact,
                start.elapsed().as_millis() as u64,
                None,
            ))
        }
        "project.files.fixture_rollback" => {
            let execution = match parse_write_execution(args_json) {
                Ok(execution) => execution,
                Err(message) => {
                    let dur = start.elapsed().as_millis() as u64;
                    return Ok(error_result(
                        tool_id,
                        "error",
                        &message,
                        dur,
                        "missing_execution",
                    ));
                }
            };
            let rollback = rollback_write_execution_in_fixture(&execution);
            let compact = compact_from_fixture_execution(tool_id, &rollback, true);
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
    let tools = provider_native_enabled_tools();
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
    enabled_tools().iter().map(|t| t.tool_id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::test_support::{cwd_lock, env_lock};
    use cortex_storage::db::Database;
    use tempfile::tempdir;

    use super::*;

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
                    std::env::set_var("CORTEX_DATA_DIR", value);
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
    fn dynamic_tools_todo_scan_returns_processing_hits() {
        with_temp_cwd(|| {
            std::fs::write(
                "notes.md",
                "TODO: tighten backlog\nplain text\nFIXME: cover fixture drill\n",
            )
            .unwrap();

            let result = execute_tool("project.todo.scan", &json!({})).unwrap();
            let hits = result.compact.machine_data["hits"].as_array().unwrap();

            assert_eq!(result.status, "ok");
            assert_eq!(result.safety_level, "readonly");
            assert_eq!(result.compact.kind, ToolResultKind::SearchHits);
            assert_eq!(hits.len(), 2);
            assert!(result.compact.summary.contains("backlog markers"));
        });
    }

    #[test]
    fn dynamic_tools_write_preview_and_fixture_flow_stay_outside_repo() {
        with_temp_cwd(|| {
            let plan_result = execute_tool(
                "project.files.write_plan",
                &json!({
                    "path": "partner-write-preview.txt",
                    "kind": "create",
                    "summary": "test write preview",
                    "proposed_text": "preview body\n",
                    "max_preview_lines": 12,
                }),
            )
            .unwrap();

            let plan = plan_result.compact.machine_data["plan"].clone();
            assert_eq!(plan_result.status, "ok");
            assert_eq!(plan_result.safety_level, "write_preview");
            assert!(plan_result.compact.safety.read_only);
            assert!(plan.is_object());

            let apply_result =
                execute_tool("project.files.fixture_apply", &json!({ "plan": plan })).unwrap();
            let execution = apply_result.compact.machine_data["execution"].clone();
            let fixture_root = apply_result.compact.machine_data["fixture_root"]
                .as_str()
                .unwrap();
            let fixture_file = Path::new(fixture_root).join("partner-write-preview.txt");

            assert_eq!(apply_result.status, "ok");
            assert_eq!(apply_result.safety_level, "fixture_write");
            assert!(!apply_result.compact.safety.read_only);
            assert!(execution.is_object());
            assert!(fixture_file.exists());
            assert_eq!(
                apply_result.compact.machine_data["production_mutated"],
                json!(false)
            );

            let rollback_result = execute_tool(
                "project.files.fixture_rollback",
                &json!({ "execution": execution }),
            )
            .unwrap();

            assert_eq!(rollback_result.status, "ok");
            assert_eq!(rollback_result.safety_level, "fixture_write");
            assert!(!rollback_result.compact.safety.read_only);
            assert!(!fixture_file.exists());
            assert_eq!(
                rollback_result.compact.machine_data["production_mutated"],
                json!(false)
            );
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
        assert!(
            schema["note"]
                .as_str()
                .is_some_and(|text| text.contains("does not currently support native tool use"))
        );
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
            assert!(
                !enabled_ids
                    .iter()
                    .any(|tool_id| tool_id == "project.search_text")
            );
            assert!(!native_tools.iter().any(|tool| {
                tool["function"]["name"] == json!(native_tool_name("project.search_text"))
            }));
        });
    }

    #[test]
    fn provider_native_schema_excludes_write_preview_and_fixture_tools() {
        let all_enabled = supported_tool_ids();
        let native_enabled = provider_native_supported_tool_ids();
        let schema = provider_native_schema("ollama", "qwen3.5:4b");
        let native_tools = schema["tools"].as_array().unwrap();

        assert!(
            all_enabled
                .iter()
                .any(|tool_id| tool_id == "project.files.write_plan")
        );
        assert!(
            all_enabled
                .iter()
                .any(|tool_id| tool_id == "project.files.fixture_apply")
        );
        assert!(
            !native_enabled
                .iter()
                .any(|tool_id| tool_id == "project.files.write_plan")
        );
        assert!(
            !native_enabled
                .iter()
                .any(|tool_id| tool_id == "project.files.fixture_apply")
        );
        assert!(!native_tools.iter().any(|tool| {
            tool["function"]["name"] == json!(native_tool_name("project.files.write_plan"))
                || tool["function"]["name"]
                    == json!(native_tool_name("project.files.fixture_apply"))
        }));
    }
}
