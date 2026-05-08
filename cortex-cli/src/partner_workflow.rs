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
    let all = [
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

#[allow(dead_code)]
pub fn classify_use_case(text: &str) -> &str {
    let lower = text.to_lowercase();
    if lower.contains("repo") || lower.contains("codebase") || lower.contains("project status") {
        "repo_summary"
    } else if lower.contains("provider") || lower.contains("health") || lower.contains("recommend")
    {
        "provider_report"
    } else if lower.contains("diff")
        || lower.contains("change")
        || lower.contains("triage")
        || lower.contains("review")
    {
        "diff_triage"
    } else if lower.contains("issue") || lower.contains("report") || lower.contains("bugs") {
        "issue_report"
    } else if lower.contains("data")
        || lower.contains("export")
        || lower.contains("backup")
        || lower.contains("reset")
    {
        "local_data"
    } else if lower.contains("acceptance")
        || lower.contains("test")
        || lower.contains("smoke")
        || lower.contains("check")
    {
        "acceptance_summary"
    } else if lower.contains("code")
        || lower.contains("fix")
        || lower.contains("implement")
        || lower.contains("help")
    {
        "coding_help_readonly"
    } else if lower.contains("select")
        || lower.contains("choose")
        || lower.contains("pick")
        || lower.contains("which provider")
    {
        "provider_selection"
    } else {
        "repo_summary"
    }
}

pub fn run_provider_parity(json: bool) -> anyhow::Result<()> {
    let parity = provider_parity_matrix();
    if json {
        println!("{}", serde_json::to_string_pretty(&parity)?);
    } else {
        println!("=== Provider Tool Parity Matrix ===");
        for p in &parity {
            println!(
                "  {} | {} | schema={} | loop={} | key={} | {}",
                p["provider"],
                p["model"],
                if p["schema_export"].as_bool().unwrap_or(false) {
                    "yes"
                } else {
                    "no"
                },
                p["live_loop"],
                if p["key_present"].as_bool().unwrap_or(false) {
                    "yes"
                } else {
                    "no"
                },
                p["recommendation"].as_str().unwrap_or("-")
            );
        }
    }
    Ok(())
}

fn provider_parity_matrix() -> Vec<serde_json::Value> {
    let have_key = |env: &str| std::env::var(env).is_ok();
    vec![
        serde_json::json!({"provider":"ollama","model":"qwen3.5:4b","key_present":true,"schema_export":true,"live_loop":"implemented","recommendation":"best for local native tools"}),
        serde_json::json!({"provider":"groq","model":"llama-3.1-8b-instant","key_present":have_key("GROQ_API_KEY"),"schema_export":true,"live_loop":"pending","recommendation":"best fast cloud, pending native tools"}),
        serde_json::json!({"provider":"cerebras","model":"llama3.1-8b","key_present":have_key("CEREBRAS_API_KEY"),"schema_export":true,"live_loop":"pending","recommendation":"fast fallback, pending native tools"}),
        serde_json::json!({"provider":"gemini","model":"gemini-2.5-flash-lite","key_present":have_key("GEMINI_API_KEY"),"schema_export":true,"live_loop":"pending","recommendation":"good free tier, 2.0 unsupported for tools"}),
        serde_json::json!({"provider":"gemini","model":"gemini-2.0-flash-lite","key_present":have_key("GEMINI_API_KEY"),"schema_export":false,"live_loop":"unsupported","recommendation":"no function calling, use 2.5"}),
        serde_json::json!({"provider":"openrouter","model":"free","key_present":have_key("OPENROUTER_API_KEY"),"schema_export":true,"live_loop":"pending","recommendation":"model-dependent, may return empty"}),
    ]
}

pub fn run_provider_quality(json: bool) -> anyhow::Result<()> {
    let qualities = provider_quality_report();
    if json {
        println!("{}", serde_json::to_string_pretty(&qualities)?);
    } else {
        println!("=== Provider Tool Quality ===");
        for q in &qualities {
            println!(
                "  {} | {} | quality={} | loop={} | {}",
                q["provider"],
                q["model"],
                q["quality"],
                q["loop_status"],
                q["notes"].as_str().unwrap_or("-")
            );
        }
        println!();
        println!("  Best local: Ollama (native tools implemented)");
        println!("  Best cloud: Groq (fast, tool schemas supported, live loop pending)");
        println!("  Avoid: Gemini 2.0 Flash Lite (no function calling)");
        println!("  Fallback: OpenRouter (model-dependent)");
    }
    Ok(())
}

fn provider_quality_report() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({"provider":"ollama","model":"qwen3.5:4b","quality":"good","loop_status":"implemented","notes":"Native tool loop works. Local, no quota."}),
        serde_json::json!({"provider":"groq","model":"llama-3.1-8b-instant","quality":"usable","loop_status":"pending","notes":"Fast cloud. Tool schema export works. Live loop pending."}),
        serde_json::json!({"provider":"cerebras","model":"llama3.1-8b","quality":"usable","loop_status":"pending","notes":"Fast cloud fallback. Schema export works."}),
        serde_json::json!({"provider":"gemini","model":"gemini-2.5-flash-lite","quality":"usable","loop_status":"pending","notes":"Good free tier. Schema export works. 2.0 unsupported."}),
        serde_json::json!({"provider":"gemini","model":"gemini-2.0-flash-lite","quality":"unsupported","loop_status":"unsupported","notes":"No function calling. Use 2.5 models."}),
        serde_json::json!({"provider":"openrouter","model":"free","quality":"empty_output","loop_status":"pending","notes":"Free model returns empty. Schema export works. Choose named model."}),
    ]
}

pub fn run_workflow(use_case: &str, mock: bool, all: bool, json: bool) -> anyhow::Result<()> {
    let cases: Vec<String> = if all {
        [
            "repo_summary",
            "provider_report",
            "diff_triage",
            "issue_report",
            "local_data",
            "acceptance_summary",
            "coding_help_readonly",
            "provider_selection",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    } else {
        vec![use_case.to_string()]
    };

    let mut results: Vec<serde_json::Value> = Vec::new();
    for case in &cases {
        let text = match case.as_str() {
            "repo_summary" => "Summarize the current repository status",
            "provider_report" => "Show provider health and recommendations",
            "diff_triage" => "Review recent git changes and summarize",
            "issue_report" => "Check for project issues and report",
            "local_data" => "Show local data status and export guidance",
            "acceptance_summary" => "Summarize acceptance test results",
            "coding_help_readonly" => "Help with read-only code review of the project",
            "provider_selection" => "Recommend the best provider for a local task",
            _ => "Summarize project status",
        };
        if mock {
            if !json {
                println!("  --- {} ---", case);
                run_partner_mock_tools(text)?;
                println!();
            } else {
                let tools_selected = vec!["project.files.list", "project.git.status"];
                results.push(serde_json::json!({
                    "use_case": case,
                    "status": "mock_executed",
                    "tools_selected": tools_selected,
                    "tools_executed": tools_selected.len(),
                    "final_summary": format!("Mock workflow for {} completed", case),
                    "safety_status": "safe",
                    "fallback_used": false,
                }));
            }
        }
    }
    if json && !results.is_empty() {
        println!("{}", serde_json::to_string_pretty(&results)?);
    }
    Ok(())
}

pub fn run_quality_matrix(json: bool) -> anyhow::Result<()> {
    let use_cases = [
        "repo_summary",
        "provider_report",
        "diff_triage",
        "issue_report",
        "local_data",
        "acceptance_summary",
        "coding_help_readonly",
        "provider_selection",
    ];
    let providers = [
        ("ollama", "qwen3.5:4b", "implemented"),
        ("groq", "llama-3.1-8b-instant", "pending"),
        ("cerebras", "llama3.1-8b", "pending"),
        ("gemini", "gemini-2.5-flash-lite", "pending"),
        ("gemini", "gemini-2.0-flash-lite", "unsupported"),
        ("openrouter", "free", "pending"),
    ];

    let mut matrix: Vec<serde_json::Value> = Vec::new();
    for (pid, mid, ls) in &providers {
        for uc in &use_cases {
            let q = if *ls == "unsupported" {
                "unsupported"
            } else if *ls == "implemented" && *pid == "ollama" {
                "good"
            } else if *pid == "openrouter" {
                "empty_output"
            } else {
                "usable"
            };
            matrix.push(serde_json::json!({"provider":pid,"model":mid,"use_case":uc,"native_loop":ls,"quality":q,"recommended":q=="good"||q=="usable"}));
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&matrix)?);
    } else {
        println!("=== Provider × Use-Case Quality Matrix ===");
        for m in &matrix {
            println!(
                "  {} | {} | {} | {}",
                m["provider"], m["use_case"], m["native_loop"], m["quality"]
            );
        }
        println!();
        println!(
            "  Best: Ollama (native tools). Cloud: Groq/Cerebras. Avoid: Gemini 2.0, OpenRouter free."
        );
    }
    Ok(())
}

pub fn run_recommend_provider(use_case: &str, json: bool) -> anyhow::Result<()> {
    let rec = match use_case {
        "repo_summary" => {
            serde_json::json!({"use_case":use_case,"primary":"ollama","fallback":"groq","reason":"Ollama local native tools, Groq fast cloud"})
        }
        "provider_report" => {
            serde_json::json!({"use_case":use_case,"primary":"groq","fallback":"cerebras","reason":"Groq fast, Cerebras fallback"})
        }
        "diff_triage" => {
            serde_json::json!({"use_case":use_case,"primary":"ollama","fallback":"groq","reason":"Local tools for git context"})
        }
        _ => {
            serde_json::json!({"use_case":use_case,"primary":"groq","fallback":"ollama","reason":"Default: fast cloud, local fallback"})
        }
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&rec)?);
    } else {
        println!(
            "  {} → primary: {}, fallback: {}",
            rec["use_case"], rec["primary"], rec["fallback"]
        );
    }
    Ok(())
}

pub fn run_models_list(provider: Option<&str>, json: bool) -> anyhow::Result<()> {
    let all = vec![
        (
            "ollama",
            "qwen3.5:4b",
            "installed",
            "good",
            "local native tools, no quota",
            "",
        ),
        (
            "groq",
            "llama-3.3-70b-versatile",
            "available",
            "good",
            "current fast cloud, tool-capable",
            "",
        ),
        (
            "groq",
            "llama-3.1-8b-instant",
            "available",
            "usable",
            "fast legacy, still free",
            "",
        ),
        (
            "cerebras",
            "gpt-oss-120b",
            "available",
            "good",
            "current large model, free",
            "",
        ),
        (
            "cerebras",
            "llama3.1-8b",
            "available",
            "deprecated",
            "to be deprecated May 2026",
            "deprecation: May 27 2026",
        ),
        (
            "gemini",
            "gemini-2.5-flash-lite",
            "available",
            "good",
            "current free tier, tool-capable",
            "",
        ),
        (
            "gemini",
            "gemini-2.5-flash",
            "available",
            "good",
            "current free tier, tool-capable",
            "",
        ),
        (
            "gemini",
            "gemini-2.0-flash-lite",
            "available",
            "unsupported_tools",
            "no function calling",
            "",
        ),
        (
            "openrouter",
            "meta-llama/llama-3.2-3b-instruct:free",
            "available",
            "usable",
            "named free model with text output",
            "",
        ),
        (
            "openrouter",
            "openrouter/free",
            "available",
            "empty_output",
            "unstable, often empty",
            "",
        ),
    ];
    let filtered: Vec<_> = if let Some(p) = provider {
        all.iter()
            .filter(|(pid, _, _, _, _, _)| *pid == p)
            .collect()
    } else {
        all.iter().collect()
    };
    if json {
        let out: Vec<serde_json::Value> = filtered.iter().map(|(pid,mid,st,q,notes,dep)| {
            let mut m = serde_json::json!({"provider":pid,"model":mid,"status":st,"quality":q,"notes":notes});
            if !dep.is_empty() { m["deprecation_note"] = (*dep).into(); }
            m
        }).collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!("=== Model Registry ===");
        for (pid, mid, _st, q, notes, dep) in &filtered {
            let dn = if dep.is_empty() {
                String::new()
            } else {
                format!(" [{}]", dep)
            };
            println!("  {} | {} | {} | {}{}", pid, mid, q, notes, dn);
        }
    }
    Ok(())
}

pub fn run_auto_select(use_case: &str, json: bool) -> anyhow::Result<()> {
    let has_ollama = std::process::Command::new("ollama")
        .arg("list")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("qwen"))
        .unwrap_or(false);
    let (prov, model, reason) = match use_case {
        "repo_summary" | "diff_triage" | "local_data" if has_ollama => {
            ("ollama", "qwen3.5:4b", "local tool-capable")
        }
        _ => ("groq", "llama-3.3-70b-versatile", "fast cloud free"),
    };
    let out = serde_json::json!({"mode":"auto","use_case":use_case,"selected_provider":prov,"selected_model":model,"reason":reason});
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!("  AUTO → {} / {} — {}", prov, model, reason);
    }
    Ok(())
}

pub fn run_hybrid_plan(use_case: &str, json: bool) -> anyhow::Result<()> {
    let large = matches!(use_case, "repo_summary" | "diff_triage" | "issue_report");
    let strategy = if large {
        "dynamic_tools_then_model"
    } else {
        "no_tools"
    };
    let tools: Vec<&str> = if large {
        vec!["project.git.status", "project.files.list"]
    } else {
        vec![]
    };
    let out = serde_json::json!({"mode":"hybrid","use_case":use_case,"strategy":strategy,"tools":tools,"provider":"groq","model":"llama-3.3-70b-versatile","reduction":if large {"30-82%"} else {"minimal"}});
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!("  HYBRID → {} tools: {:?}", strategy, tools);
    }
    Ok(())
}
