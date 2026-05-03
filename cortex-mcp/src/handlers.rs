use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(dead_code)]
pub enum McpMessage {
    Request(McpRequest),
    Notification(McpNotification),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: Value,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct McpNotification {
    pub jsonrpc: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<McpError>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct McpError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl McpResponse {
    pub fn success(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn error(id: Value, code: i32, message: &str) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(McpError {
                code,
                message: message.to_string(),
                data: None,
            }),
        }
    }
}

pub mod cortex_handlers {
    use std::{
        path::PathBuf,
        sync::{Arc, Mutex},
    };

    use cortex_core::valve::hash_input;
    use cortex_storage::db::{Database, JobStore, ResultStore};
    use serde_json::Value;

    use super::{McpRequest, McpResponse};

    pub struct CortexHandlers {
        db: Arc<Mutex<Option<Database>>>,
        db_path: Option<PathBuf>,
    }

    impl Default for CortexHandlers {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CortexHandlers {
        pub fn new() -> Self {
            Self {
                db: Arc::new(Mutex::new(None)),
                db_path: None,
            }
        }

        pub fn with_db_path(path: PathBuf) -> Self {
            Self {
                db: Arc::new(Mutex::new(None)),
                db_path: Some(path),
            }
        }

        fn data_dir() -> PathBuf {
            std::env::var("CORTEX_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    let home = std::env::var("HOME")
                        .or_else(|_| std::env::var("USERPROFILE"))
                        .unwrap_or_else(|_| ".".into());
                    PathBuf::from(home).join(".cortex")
                })
        }

        fn db_path() -> PathBuf {
            Self::data_dir().join("cortex.db")
        }

        pub fn init_db(&self) -> Result<(), String> {
            let mut guard = self.db.lock().unwrap();
            if guard.is_some() {
                return Ok(());
            }

            let path = self.db_path.clone().unwrap_or_else(Self::db_path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }

            let db = Database::open(&path).map_err(|e| e.to_string())?;
            db.migrate().map_err(|e| e.to_string())?;
            *guard = Some(db);

            eprintln!("[cortex-mcp] database opened at {}", path.display());
            Ok(())
        }

        pub fn handle(&self, request: &McpRequest) -> McpResponse {
            match request.method.as_str() {
                "initialize" => self.handle_initialize(request),
                "tools/list" => self.handle_tools_list(request),
                "tools/call" => self.handle_tools_call(request),
                _ => McpResponse::error(
                    request.id.clone(),
                    -32601,
                    &format!("Method not found: {}", request.method),
                ),
            }
        }

        fn handle_initialize(&self, request: &McpRequest) -> McpResponse {
            if let Err(e) = self.init_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {},
                    },
                    "serverInfo": {
                        "name": "cortex-partner",
                        "version": "0.1.0",
                    },
                }),
            )
        }

        fn handle_tools_list(&self, request: &McpRequest) -> McpResponse {
            let tools: Vec<serde_json::Value> = vec![
                serde_json::json!({
                    "name": "cortex.submit",
                    "description": "Submit an async job. Returns job_id immediately. Worker completes in background.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "tool": { "type": "string", "description": "Worker tool name" },
                            "text": { "type": "string", "description": "Input text" },
                            "route_policy": { "type": "string", "default": "auto" },
                        },
                        "required": ["tool", "text"],
                    },
                }),
                serde_json::json!({
                    "name": "cortex.status",
                    "description": "Poll job status. Returns compact progress (<= 250 chars).",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "job_id": { "type": "string" },
                        },
                        "required": ["job_id"],
                    },
                }),
                serde_json::json!({
                    "name": "cortex.result",
                    "description": "Get compact result. Returns not_ready if job still pending.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "job_id": { "type": "string" },
                            "detail": { "type": "boolean", "default": false },
                        },
                        "required": ["job_id"],
                    },
                }),
                serde_json::json!({
                    "name": "cortex.run",
                    "description": "Run a task synchronously and return result immediately.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "tool": { "type": "string" },
                            "text": { "type": "string" },
                        },
                        "required": ["tool", "text"],
                    },
                }),
                serde_json::json!({
                    "name": "cortex.batch",
                    "description": "Submit a batch of jobs.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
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
                        },
                        "required": ["jobs"],
                    },
                }),
                serde_json::json!({
                    "name": "cortex.resume_context",
                    "description": "Get recent job history. Survives restarts.",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "project_id": { "type": "string" },
                        },
                        "required": ["project_id"],
                    },
                }),
            ];

            McpResponse::success(request.id.clone(), serde_json::json!({ "tools": tools }))
        }

        fn handle_tools_call(&self, request: &McpRequest) -> McpResponse {
            let tool_name = request
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");

            let args = request
                .params
                .get("arguments")
                .cloned()
                .unwrap_or(Value::Null);

            match tool_name {
                "cortex.submit" => self.handle_cortex_submit(request, &args),
                "cortex.status" => self.handle_cortex_status(request, &args),
                "cortex.result" => self.handle_cortex_result(request, &args),
                "cortex.run" => self.handle_cortex_run(request, &args),
                "cortex.batch" => self.handle_cortex_batch(request, &args),
                "cortex.resume_context" => self.handle_cortex_resume_context(request, &args),
                _ => McpResponse::error(
                    request.id.clone(),
                    -32602,
                    &format!("Unknown tool: {}", tool_name),
                ),
            }
        }

        fn ensure_db(&self) -> Result<(), String> {
            let need_init = {
                let guard = self.db.lock().unwrap();
                guard.is_none()
            };
            if need_init {
                self.init_db()?;
            }
            Ok(())
        }

        fn with_db<F, R>(&self, f: F) -> Result<R, McpResponse>
        where
            F: FnOnce(&Database) -> Result<R, String>,
        {
            let guard = self.db.lock().unwrap();
            let db = guard.as_ref().ok_or_else(|| {
                McpResponse::error(Value::Null, -32603, "Database not initialized")
            })?;
            f(db).map_err(|e| McpResponse::error(Value::Null, -32603, &e))
        }

        fn handle_cortex_submit(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let tool = args
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("worker.answer_simple");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");

            if text.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "text is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let input_hash = hash_input(text);
            let job_id = cortex_core::types::JobId::new();
            let job_id_str = job_id.to_string();
            let route_policy = args
                .get("route_policy")
                .and_then(|v| v.as_str())
                .unwrap_or("auto");

            let submit_result = self.with_db(|db| {
                let store = JobStore::new(db.conn());

                store
                    .insert_job(
                        &job_id_str,
                        "mcp-session",
                        tool,
                        &input_hash,
                        "queued",
                        "normal",
                        None,
                        None,
                        Some(route_policy),
                        Some(&serde_json::json!({"input": text}).to_string()),
                    )
                    .map_err(|e| e.to_string())?;

                store
                    .insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id_str,
                        "queued",
                        "Job submitted",
                        None,
                    )
                    .map_err(|e| e.to_string())?;

                Ok(())
            });

            if let Err(e) = submit_result {
                return e;
            }

            // Spawn background mock worker
            let job_id_clone = job_id_str.clone();
            let tool_clone = tool.to_string();
            let text_clone = text.to_string();
            let input_hash_clone = input_hash.clone();
            let db_arc = Arc::clone(&self.db);

            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(50));

                let guard = db_arc.lock().unwrap();
                if let Some(db) = guard.as_ref() {
                    let store = JobStore::new(db.conn());

                    let _ = store.update_job_state(&job_id_clone, "running");
                    let _ = store.insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id_clone,
                        "running",
                        "Mock worker started",
                        None,
                    );

                    let mock_text = format!(
                        "Mock response for tool '{}' with input '{}' (hash: {})",
                        tool_clone,
                        &text_clone[..text_clone.len().min(40)],
                        input_hash_clone,
                    );

                    let _ = store.update_job_state(&job_id_clone, "done");
                    let _ = store.update_job_compact_summary(
                        &job_id_clone,
                        &mock_text[..mock_text.len().min(250)],
                    );
                    let _ = store.insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id_clone,
                        "done",
                        &mock_text,
                        None,
                    );

                    let result_id = uuid::Uuid::new_v4();
                    let rstore = ResultStore::new(db.conn());
                    let _ = rstore.insert_result(
                        &result_id.to_string(),
                        &job_id_clone,
                        "OK",
                        Some(&mock_text),
                        "signal",
                        Some(cortex_core::valve::ContextFitter::estimate_tokens(&mock_text) as i64),
                        "[]",
                    );
                    let _ = store.set_job_result_id(&job_id_clone, &result_id.to_string());
                }
            });

            McpResponse::success(
                request.id.clone(),
                serde_json::json!({
                    "job_id": job_id_str,
                    "status": "queued",
                    "poll_after_ms": 100,
                }),
            )
        }

        fn handle_cortex_status(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let job_id = args.get("job_id").and_then(|v| v.as_str()).unwrap_or("");

            if job_id.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "job_id is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store.get_job(job_id).map_err(|e| e.to_string())
            }) {
                Ok(Some(job)) => {
                    let compact = job.compact_summary.as_deref().unwrap_or("");
                    let compact = if compact.len() > 250 {
                        let idx = super::floor_char_boundary(compact, 250);
                        &compact[..idx]
                    } else {
                        compact
                    };
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "job_id": job.job_id,
                            "state": job.state,
                            "progress": compact,
                            "created_at": job.created_at,
                        }),
                    )
                }
                Ok(None) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "error": "not_found",
                        "message": "No job found with that ID",
                    }),
                ),
                Err(e) => e,
            }
        }

        fn handle_cortex_result(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let job_id = args.get("job_id").and_then(|v| v.as_str()).unwrap_or("");
            let detail = args
                .get("detail")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if job_id.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "job_id is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let job_state = match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store
                    .get_job(job_id)
                    .map_err(|e| e.to_string())
                    .map(|j| j.map(|row| row.state))
            }) {
                Ok(Some(state)) => state,
                Ok(None) => {
                    return McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "error": "not_found",
                            "message": "No job found with that ID",
                        }),
                    );
                }
                Err(e) => return e,
            };

            if job_state != "done" && job_state != "failed" {
                return McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "status": "not_ready",
                        "state": job_state,
                        "message": format!("Job is still {}. Poll status for progress.", job_state),
                    }),
                );
            }

            match self.with_db(|db| {
                let rstore = ResultStore::new(db.conn());
                rstore
                    .get_result_by_job_id(job_id)
                    .map_err(|e| e.to_string())
            }) {
                Ok(Some(result)) => {
                    let output = if detail {
                        result
                            .full_output
                            .as_deref()
                            .unwrap_or(&result.compact_output)
                            .to_string()
                    } else {
                        result.compact_output.clone()
                    };
                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "job_id": result.job_id,
                            "output": output,
                            "output_mode": result.output_mode,
                            "token_estimate": result.token_estimate,
                            "created_at": result.created_at,
                        }),
                    )
                }
                Ok(None) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "status": "not_ready",
                        "state": job_state,
                        "message": "Job is done but no result yet. Poll again shortly.",
                    }),
                ),
                Err(e) => e,
            }
        }

        fn handle_cortex_run(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let _tool = args
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("worker.answer_simple");
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");

            if text.is_empty() {
                return McpResponse::error(request.id.clone(), -32602, "text is required");
            }

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            let input_hash = hash_input(text);
            let job_id = cortex_core::types::JobId::new();
            let job_id_str = job_id.to_string();

            let submit_result = self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store
                    .insert_job(
                        &job_id_str,
                        "mcp-session",
                        _tool,
                        &input_hash,
                        "done",
                        "normal",
                        None,
                        None,
                        Some("auto"),
                        Some(&serde_json::json!({"input": text}).to_string()),
                    )
                    .map_err(|e| e.to_string())?;

                store
                    .insert_job_event(
                        &uuid::Uuid::new_v4().to_string(),
                        &job_id_str,
                        "done",
                        "Sync run completed",
                        None,
                    )
                    .map_err(|e| e.to_string())?;

                let result_id = uuid::Uuid::new_v4();
                let rstore = ResultStore::new(db.conn());
                rstore
                    .insert_result(
                        &result_id.to_string(),
                        &job_id_str,
                        "OK",
                        Some("The operation completed by synchronous run."),
                        "signal",
                        Some(10),
                        "[]",
                    )
                    .map_err(|e| e.to_string())?;
                store
                    .set_job_result_id(&job_id_str, &result_id.to_string())
                    .map_err(|e| e.to_string())?;

                Ok(())
            });

            if let Err(e) = submit_result {
                return e;
            }

            let result_args = serde_json::json!({"job_id": job_id_str, "detail": false});
            self.handle_cortex_result(request, &result_args)
        }

        fn handle_cortex_batch(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let jobs = args.get("jobs").and_then(|v| v.as_array());

            match jobs {
                Some(items) => {
                    let mut job_ids = Vec::new();
                    for job in items {
                        let tool = job
                            .get("tool")
                            .and_then(|v| v.as_str())
                            .unwrap_or("worker.answer_simple");
                        let text = job.get("text").and_then(|v| v.as_str()).unwrap_or("");

                        if text.is_empty() {
                            continue;
                        }

                        let batch_args = serde_json::json!({"tool": tool, "text": text});
                        let result = self.handle_cortex_submit(request, &batch_args);
                        if let Some(ref r) = result.result
                            && let Some(jid) = r.get("job_id").and_then(|v| v.as_str())
                        {
                            job_ids.push(jid.to_string());
                        }
                    }

                    McpResponse::success(
                        request.id.clone(),
                        serde_json::json!({
                            "batch_job_ids": job_ids,
                            "count": job_ids.len(),
                            "status": "submitted",
                        }),
                    )
                }
                None => McpResponse::error(request.id.clone(), -32602, "jobs array is required"),
            }
        }

        fn handle_cortex_resume_context(&self, request: &McpRequest, args: &Value) -> McpResponse {
            let project_id = args
                .get("project_id")
                .and_then(|v| v.as_str())
                .unwrap_or("default");

            if let Err(e) = self.ensure_db() {
                return McpResponse::error(request.id.clone(), -32603, &e);
            }

            match self.with_db(|db| {
                let store = JobStore::new(db.conn());
                store
                    .list_jobs(None, 10)
                    .map_err(|e| e.to_string())
                    .map(|jobs| {
                        let summary: Vec<serde_json::Value> = jobs
                            .iter()
                            .map(|j| {
                                serde_json::json!({
                                    "job_id": j.job_id,
                                    "tool": j.tool_id,
                                    "state": j.state,
                                    "compact": j.compact_summary,
                                })
                            })
                            .collect();
                        (project_id, summary)
                    })
            }) {
                Ok((pid, summary)) => McpResponse::success(
                    request.id.clone(),
                    serde_json::json!({
                        "project_id": pid,
                        "recent_jobs": summary,
                        "message": format!("{} recent jobs found", summary.len()),
                    }),
                ),
                Err(e) => e,
            }
        }
    }
}

fn floor_char_boundary(s: &str, max_chars: usize) -> usize {
    let mut count = 0;
    for (i, _) in s.char_indices() {
        if count >= max_chars {
            return i;
        }
        count += 1;
    }
    s.len()
}

pub mod server {
    use std::io::{BufRead, BufReader, Write};

    use super::{McpRequest, cortex_handlers::CortexHandlers};

    pub struct McpServer {
        handlers: CortexHandlers,
    }

    impl Default for McpServer {
        fn default() -> Self {
            Self::new()
        }
    }

    impl McpServer {
        pub fn new() -> Self {
            Self {
                handlers: CortexHandlers::new(),
            }
        }

        pub fn run(&self) {
            let stdin = std::io::stdin();
            let reader = BufReader::new(stdin.lock());

            for line in reader.lines() {
                let line = match line {
                    Ok(l) => l,
                    Err(_) => continue,
                };

                if line.trim().is_empty() {
                    continue;
                }

                // Try to parse as notification first (no id), then as request
                let json: serde_json::Value = match serde_json::from_str(&line) {
                    Ok(v) => v,
                    Err(e) => {
                        let error_resp = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": serde_json::Value::Null,
                            "error": {
                                "code": -32700,
                                "message": format!("Parse error: {}", e),
                            }
                        });
                        let _ = writeln!(std::io::stdout(), "{}", error_resp);
                        let _ = std::io::stdout().flush();
                        continue;
                    }
                };

                // If no "id" field, treat as notification; silently accept known notifications
                if json.get("id").is_none() || json.get("id") == Some(&serde_json::Value::Null) {
                    // Accept common notifications silently
                    match json.get("method").and_then(|m| m.as_str()) {
                        Some("notifications/initialized") | Some("initialized") => {
                            // Silently acknowledge
                        }
                        _ => {
                            // Ignore unknown notifications
                        }
                    }
                    continue;
                }

                // Parse as request
                let request: McpRequest = match serde_json::from_value(json) {
                    Ok(req) => req,
                    Err(e) => {
                        let error_resp = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": serde_json::Value::Null,
                            "error": {
                                "code": -32700,
                                "message": format!("Invalid request: {}", e),
                            }
                        });
                        let _ = writeln!(std::io::stdout(), "{}", error_resp);
                        let _ = std::io::stdout().flush();
                        continue;
                    }
                };

                let response = self.handlers.handle(&request);
                let response_json = serde_json::to_string(&response).unwrap_or_else(|_| {
                    serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": serde_json::Value::Null,
                        "error": {"code": -32603, "message": "Internal error"}
                    })
                    .to_string()
                });

                let _ = writeln!(std::io::stdout(), "{}", response_json);
                let _ = std::io::stdout().flush();
            }
        }
    }
}
