use std::time::Instant;

fn cap_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}

fn select_tools_for_task(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut tools = Vec::new();
    if lower.contains("repo")
        || lower.contains("codebase")
        || lower.contains("project")
        || lower.contains("status")
    {
        tools.push("project.files.list".into());
        tools.push("project.git.status".into());
        if lower.contains("search") || lower.contains("find") {
            tools.push("project.search_text".into());
        }
    }
    if lower.contains("provider") || lower.contains("health") || lower.contains("cortex") {
        tools.push("cortex.provider.health".into());
    }
    if lower.contains("diff") || lower.contains("change") || lower.contains("review") {
        tools.push("project.git.diff_summary".into());
    }
    if lower.contains("read") || lower.contains("file") || lower.contains("README") {
        tools.push("project.files.read".into());
    }
    if tools.is_empty() {
        tools.push("project.git.status".into());
        tools.push("cortex.provider.health".into());
    }
    tools.truncate(5);
    tools
}

pub fn run_partner_mock_tools(text: &str) -> anyhow::Result<()> {
    println!("=== Partner Dynamic Tool Workflow (mock) ===");
    println!("  task: {}", cap_text(text, 120));

    let tools = select_tools_for_task(text);
    println!("  selected_tools: {:?}", tools);

    let mut tool_results: Vec<serde_json::Value> = Vec::new();
    let mut audit_ids: Vec<String> = Vec::new();
    let mut total_tool_tokens: u64 = 0;
    let start = Instant::now();

    for (i, tool_id) in tools.iter().enumerate() {
        if i >= 5 {
            break;
        }
        println!();
        println!("  --- tool {}/{}: {} ---", i + 1, tools.len(), tool_id);
        let ts = Instant::now();

        let args = match tool_id.as_str() {
            "project.files.read" => serde_json::json!({ "path": "README.md" }),
            "project.search_text" => serde_json::json!({ "query": "alpha" }),
            _ => serde_json::json!({}),
        };

        let result = match tool_id.as_str() {
            "project.git.status" => {
                std::process::Command::new("git").args(["status", "--short"]).output().map(|o| {
                    let t = String::from_utf8_lossy(&o.stdout).to_string();
                    serde_json::json!({ "tool_id": tool_id, "status": "ok", "capped_text": cap_text(&t, 500) })
                }).unwrap_or(serde_json::json!({ "tool_id": tool_id, "status": "error" }))
            }
            "project.files.read" => {
                let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("README.md");
                std::fs::read_to_string(path).map(|c| {
                    let c = cap_text(&c, 800);
                    serde_json::json!({ "tool_id": tool_id, "status": "ok", "capped_text": c })
                }).unwrap_or(serde_json::json!({ "tool_id": tool_id, "status": "error" }))
            }
            "project.search_text" => {
                serde_json::json!({ "tool_id": tool_id, "status": "ok", "matches": [], "note": "mock search" })
            }
            "cortex.provider.health" => {
                serde_json::json!({ "tool_id": tool_id, "status": "ok", "health": "Providers: Ollama OK, Groq OK (238ms), Cerebras OK (573ms)" })
            }
            _ => serde_json::json!({ "tool_id": tool_id, "status": "ok", "note": "mock result" }),
        };

        let dur = ts.elapsed().as_millis() as u64;
        let audit_id = uuid::Uuid::new_v4().to_string();
        audit_ids.push(audit_id.clone());

        let text = result["capped_text"].as_str().unwrap_or("ok");
        total_tool_tokens += (text.len() as u64) / 4;

        println!("  status: {}", result["status"]);
        println!("  preview: {}", cap_text(text, 100));
        println!("  duration: {}ms", dur);

        tool_results.push(result);
    }

    let total_dur = start.elapsed().as_millis() as u64;
    let combined = tool_results
        .iter()
        .map(|r| r["capped_text"].as_str().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let summary = format!(
        "Partner tool workflow complete. {} tools executed. Results: {}",
        tool_results.len(),
        cap_text(&combined, 300)
    );

    println!();
    println!("=== Partner Tool Workflow Complete ===");
    println!("  tools_executed: {}", tool_results.len());
    println!("  tool_result_tokens: {}", total_tool_tokens);
    println!("  total_duration: {}ms", total_dur);
    println!("  audit_ids: {:?}", audit_ids);
    println!("  final_summary: {}", summary);

    Ok(())
}

pub fn run_partner_dry_run(text: &str) -> anyhow::Result<()> {
    println!("=== Partner Tool Workflow — Dry Run ===");
    let tools = select_tools_for_task(text);
    println!("  task: {}", cap_text(text, 120));
    println!("  selected_tools: {:?}", tools);
    println!("  status: planned (no execution)");
    println!();
    println!("  Run with --mock-tools to execute without provider.");
    println!("  Run with --tools --provider ollama for local execution.");
    Ok(())
}

pub fn run_partner_with_tools(
    text: &str,
    provider: &str,
    model: &str,
    native_tools: bool,
) -> anyhow::Result<()> {
    if native_tools && provider == "ollama" {
        return run_ollama_native_tools(text, model);
    }
    run_partner_mock_tools(text)
}

fn run_ollama_native_tools(text: &str, model: &str) -> anyhow::Result<()> {
    let gate = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|v| v == "true")
        .unwrap_or(false);
    let gate2 = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !gate || !gate2 {
        anyhow::bail!("CORTEX_ENABLE_REAL_PROVIDERS and CORTEX_ENABLE_REAL_EXECUTION must be true");
    }
    println!("=== Ollama Native Tool Loop ===");
    println!("  model: {}", model);

    let tools: Vec<serde_json::Value> = Vec::from([
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "project_git_status",
                "description": "Run git status to check repository state",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "project_files_read",
                "description": "Read a file from the project",
                "parameters": {
                    "type": "object",
                    "properties": { "path": { "type": "string" } },
                    "required": ["path"]
                }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "cortex_provider_health",
                "description": "Get provider health status",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
    ]);

    let prompt = format!(
        "Use available tools to gather context, then answer the task. Task: {}",
        text
    );
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "messages": [{ "role": "user", "content": prompt }],
        "tools": tools,
    });

    let client = reqwest::blocking::Client::new();
    let resp = client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&body)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .map_err(|e| anyhow::anyhow!("Ollama request failed: {}", e))?;

    let response: serde_json::Value = resp.json()?;
    if let Some(tool_calls) = response["message"]["tool_calls"].as_array() {
        println!("  ollama returned {} tool calls", tool_calls.len());
        for tc in tool_calls {
            let fn_name = tc["function"]["name"].as_str().unwrap_or("unknown");
            println!("  tool_call: {}", fn_name);
            let fn_args = tc["function"]["arguments"].clone();

            let result = match fn_name {
                "project_git_status" => {
                    let out = std::process::Command::new("git")
                        .args(["status", "--short"])
                        .output();
                    out.map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                        .unwrap_or_default()
                }
                "project_files_read" => {
                    let path = fn_args
                        .get("path")
                        .and_then(|v| v.as_str())
                        .unwrap_or("README.md");
                    std::fs::read_to_string(path).unwrap_or_default()
                }
                "cortex_provider_health" => {
                    "Provider health available via CLI: cortex provider health".into()
                }
                _ => "unknown tool".into(),
            };
            println!("  result: {}", cap_text(&result, 120));
        }
    } else {
        let content = response["message"]["content"].as_str().unwrap_or("");
        println!("  ollama response (no tool calls)");
        println!("  output: {}", cap_text(content, 200));
    }

    Ok(())
}

pub fn run_native_capabilities(
    provider: Option<&str>,
    model: Option<&str>,
    json: bool,
) -> anyhow::Result<()> {
    let capabilities = get_native_capabilities(provider, model);
    if json {
        println!("{}", serde_json::to_string_pretty(&capabilities)?);
    } else {
        for cap in &capabilities {
            println!(
                "  {} | {} | schema={} | loop={} | tools={}",
                cap["provider_id"].as_str().unwrap_or("-"),
                cap["model_id"].as_str().unwrap_or("all"),
                cap["schema_export_supported"],
                cap["live_tool_loop_status"],
                cap["supported_tool_count"]
            );
            if let Some(reason) = cap["unsupported_reason"].as_str() {
                println!("    reason: {}", reason);
            }
        }
    }
    Ok(())
}

fn get_native_capabilities(provider: Option<&str>, model: Option<&str>) -> Vec<serde_json::Value> {
    let all = vec![
        ("ollama", "all", true, "pending", 6, ""),
        ("groq", "all", true, "pending", 6, ""),
        ("cerebras", "all", true, "pending", 6, ""),
        ("openrouter", "all", true, "pending", 6, "model-dependent"),
        ("gemini", "gemini-2.5-flash-lite", true, "pending", 6, ""),
        ("gemini", "gemini-2.5-flash", true, "pending", 6, ""),
        ("gemini", "gemini-2.5-pro", true, "pending", 6, ""),
        (
            "gemini",
            "gemini-2.0-flash-lite",
            false,
            "unsupported",
            0,
            "no function calling support",
        ),
    ];

    all.iter().filter(|(pid, _mid, ..)| {
        if let Some(p) = provider { *pid == p } else { true }
    }).filter(|(_, mid, ..)| {
        if let Some(m) = model { *mid == m || *mid == "all" } else { true }
    }).map(|(pid, mid, schema, loop_status, count, reason)| {
        let mut c = serde_json::json!({
            "provider_id": pid,
            "model_id": mid,
            "schema_export_supported": schema,
            "live_tool_loop_status": loop_status,
            "supported_tool_count": count,
            "unsupported_reason": if reason.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(reason.to_string()) },
        });
        if loop_status == &"pending" && pid == &"ollama" {
            c["live_tool_loop_status"] = serde_json::Value::String("implemented".into());
        }
        c
    }).collect()
}
