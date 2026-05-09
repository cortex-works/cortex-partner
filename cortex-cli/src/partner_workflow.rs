use std::{fs, path::Path, sync::Arc, time::Instant};

use cortex_adapters::{
    gemini::GeminiAdapter, ollama::OllamaAdapter, openai_compat::OpenAICompatibleAdapter,
    registry::RegisteredAdapter,
};
use cortex_core::{
    registry::ProviderRegistry,
    types::{
        ModelConfig, ModelId, ModelRequest, ModelResponse, ProviderConfig, ProviderId, ProviderKind,
    },
    valve::hash_input,
};
use cortex_storage::db::{Database, ProviderProbeRow};
use serde_json::{Value, json};

fn cap_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        format!("{}...", &text[..max])
    }
}

const MAX_NATIVE_TOOL_TURNS: usize = 4;

#[derive(Debug, Clone)]
struct PartnerToolCall {
    call_id: String,
    native_name: String,
    tool_id: String,
    arguments_json: Value,
}

#[derive(Debug)]
struct ExecutedPartnerToolCall {
    call: PartnerToolCall,
    result: crate::dynamic_tools::ToolResult,
}

fn canonical_partner_provider_id(provider: &str) -> &str {
    match provider {
        "ollama" => "ollama_local",
        other => other,
    }
}

fn display_partner_provider_id(provider: &str) -> &str {
    match provider {
        "ollama_local" => "ollama",
        other => other,
    }
}

fn real_native_tool_gates_enabled() -> bool {
    let providers = std::env::var("CORTEX_ENABLE_REAL_PROVIDERS")
        .map(|value| value == "true")
        .unwrap_or(false);
    let execution = std::env::var("CORTEX_ENABLE_REAL_EXECUTION")
        .map(|value| value == "true")
        .unwrap_or(false);
    providers && execution
}

fn require_real_native_tool_gates() -> anyhow::Result<()> {
    if real_native_tool_gates_enabled() {
        Ok(())
    } else {
        anyhow::bail!(
            "CORTEX_ENABLE_REAL_PROVIDERS and CORTEX_ENABLE_REAL_EXECUTION must both be true"
        )
    }
}

fn default_model_for_provider(
    provider: &ProviderConfig,
    requested_model: &str,
) -> anyhow::Result<String> {
    if !requested_model.is_empty() {
        return Ok(requested_model.to_string());
    }

    if let Some(model_id) = provider.probe_model.as_deref() {
        return Ok(model_id.to_string());
    }

    provider
        .models
        .first()
        .map(|model| model.model_id.0.clone())
        .ok_or_else(|| {
            anyhow::anyhow!("provider {} has no configured models", provider.provider_id)
        })
}

fn resolve_provider_and_model(
    provider: &str,
    model: &str,
) -> anyhow::Result<(ProviderConfig, ModelConfig)> {
    let registry = crate::load_registry()?;
    let provider_id = ProviderId::new(canonical_partner_provider_id(provider));
    let provider_config = registry
        .get_provider(&provider_id)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("provider not found: {}", provider))?;
    let model_id = default_model_for_provider(&provider_config, model)?;

    let model_config = provider_config
        .models
        .iter()
        .find(|candidate| candidate.model_id.0 == model_id)
        .cloned()
        .unwrap_or_else(|| ModelConfig {
            model_id: ModelId::new(&model_id),
            kind: provider_config.kind.clone(),
            class: provider_config.class,
            limits: provider_config.limits.clone(),
            supports_tools: true,
            tags: Vec::new(),
            metadata: Default::default(),
        });

    Ok((provider_config, model_config))
}

fn build_live_adapter(
    provider: &ProviderConfig,
    model: &ModelConfig,
) -> anyhow::Result<RegisteredAdapter> {
    match provider.kind {
        ProviderKind::LocalOllama => Ok(Arc::new(OllamaAdapter::new(
            provider.provider_id.0.as_str(),
            model.model_id.0.as_str(),
            provider.base_url.as_deref(),
        ))),
        ProviderKind::OpenAiCompatible => {
            let env_name = provider.api_key_env.as_deref().ok_or_else(|| {
                anyhow::anyhow!("provider {} is missing api_key_env", provider.provider_id)
            })?;
            let api_key =
                std::env::var(env_name).map_err(|_| anyhow::anyhow!("{} not set", env_name))?;
            let base_url = provider.base_url.as_deref().ok_or_else(|| {
                anyhow::anyhow!("provider {} is missing base_url", provider.provider_id)
            })?;
            Ok(Arc::new(OpenAICompatibleAdapter::new_with_key(
                provider.provider_id.0.as_str(),
                model.model_id.0.as_str(),
                base_url,
                &api_key,
            )?))
        }
        ProviderKind::Gemini => {
            let env_name = provider.api_key_env.as_deref().ok_or_else(|| {
                anyhow::anyhow!("provider {} is missing api_key_env", provider.provider_id)
            })?;
            let api_key =
                std::env::var(env_name).map_err(|_| anyhow::anyhow!("{} not set", env_name))?;
            let base_url = provider.base_url.as_deref().ok_or_else(|| {
                anyhow::anyhow!("provider {} is missing base_url", provider.provider_id)
            })?;
            Ok(Arc::new(GeminiAdapter::new_with_key(
                provider.provider_id.0.as_str(),
                model.model_id.0.as_str(),
                base_url,
                &api_key,
            )))
        }
        _ => anyhow::bail!(
            "provider kind {:?} is not supported for native partner tools",
            provider.kind
        ),
    }
}

fn parse_tool_call_arguments(arguments: &Value) -> Value {
    match arguments {
        Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| json!({})),
        Value::Object(_) | Value::Array(_) => arguments.clone(),
        _ => json!({}),
    }
}

fn parse_partner_tool_calls(tool_calls: &Value) -> Vec<PartnerToolCall> {
    tool_calls
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, call)| {
            let function = call.get("function").unwrap_or(call);
            let native_name = function
                .get("name")
                .and_then(|value| value.as_str())
                .or_else(|| call.get("name").and_then(|value| value.as_str()))?;
            let arguments = function
                .get("arguments")
                .or_else(|| function.get("args"))
                .cloned()
                .unwrap_or(Value::Null);
            let tool_id = crate::dynamic_tools::canonical_tool_id_from_native(native_name)
                .unwrap_or_else(|| native_name.replace('_', "."));
            let call_id = call
                .get("id")
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("tool-call-{}", index + 1));

            Some(PartnerToolCall {
                call_id,
                native_name: native_name.to_string(),
                tool_id,
                arguments_json: parse_tool_call_arguments(&arguments),
            })
        })
        .collect()
}

fn tool_execution_error(call: &PartnerToolCall, message: &str) -> crate::dynamic_tools::ToolResult {
    let compact = cortex_core::types::CompactToolResult::error(call.tool_id.clone(), message);
    crate::dynamic_tools::ToolResult {
        tool_id: call.tool_id.clone(),
        status: "error".into(),
        output_json: serde_json::to_value(&compact).unwrap_or_else(|_| json!({"error": message})),
        capped_text: message.into(),
        output_hash: hash_input(message),
        truncated: false,
        estimated_tokens: compact.token_estimate,
        duration_ms: 0,
        safety_level: "readonly".into(),
        error_kind: Some("tool_error".into()),
        compact,
    }
}

fn execute_partner_tool_calls(tool_calls: &[PartnerToolCall]) -> Vec<ExecutedPartnerToolCall> {
    tool_calls
        .iter()
        .map(|call| {
            let result = crate::dynamic_tools::execute_tool(&call.tool_id, &call.arguments_json)
                .unwrap_or_else(|error| tool_execution_error(call, &error.to_string()));
            ExecutedPartnerToolCall {
                call: call.clone(),
                result,
            }
        })
        .collect()
}

fn complete_with_adapter(
    adapter: RegisteredAdapter,
    request: ModelRequest,
) -> anyhow::Result<ModelResponse> {
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(async move { Ok(adapter.complete(request).await?) })
}

fn partner_prompt(text: &str) -> String {
    format!(
        "Use the available read-only tools when they reduce uncertainty. After tool results, answer the task directly. Task: {}",
        text
    )
}

fn openai_assistant_message(response_text: &str, tool_calls: &[PartnerToolCall]) -> Value {
    let content = if response_text.is_empty() {
        Value::Null
    } else {
        Value::String(response_text.to_string())
    };
    let tool_calls_json: Vec<Value> = tool_calls
        .iter()
        .map(|call| {
            json!({
                "id": call.call_id,
                "type": "function",
                "function": {
                    "name": call.native_name,
                    "arguments": call.arguments_json.to_string(),
                }
            })
        })
        .collect();

    json!({
        "role": "assistant",
        "content": content,
        "tool_calls": tool_calls_json,
    })
}

fn ollama_assistant_message(response_text: &str, tool_calls: &[PartnerToolCall]) -> Value {
    json!({
        "role": "assistant",
        "content": response_text,
        "tool_calls": tool_calls
            .iter()
            .map(|call| {
                json!({
                    "function": {
                        "name": call.native_name,
                        "arguments": call.arguments_json,
                    }
                })
            })
            .collect::<Vec<_>>(),
    })
}

fn tool_result_message_content(result: &crate::dynamic_tools::ToolResult) -> String {
    serde_json::to_string(&result.compact).unwrap_or_else(|_| "{}".to_string())
}

fn ollama_tool_message(executed: &ExecutedPartnerToolCall) -> Value {
    json!({
        "role": "tool",
        "tool_name": executed.call.native_name,
        "content": tool_result_message_content(&executed.result),
    })
}

fn run_openai_native_tool_loop(
    adapter: RegisteredAdapter,
    tool_schema: Value,
    prompt: &str,
) -> anyhow::Result<()> {
    let start = Instant::now();
    let mut messages = vec![json!({"role": "user", "content": prompt})];
    let mut total_tool_tokens = 0u64;

    for turn in 0..MAX_NATIVE_TOOL_TURNS {
        let response = complete_with_adapter(
            adapter.clone(),
            ModelRequest {
                user: prompt.to_string(),
                max_output_tokens: Some(256),
                tool_schemas: Some(tool_schema.clone()),
                metadata: Some(json!({"messages": messages.clone()})),
                ..Default::default()
            },
        )?;
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            println!("  final_answer: {}", cap_text(&response.text, 300));
            println!("  turns: {}", turn + 1);
            println!("  total_duration: {}ms", start.elapsed().as_millis());
            println!("  tool_result_tokens: {}", total_tool_tokens);
            return Ok(());
        }

        println!(
            "  turn {} requested {} tool calls",
            turn + 1,
            tool_calls.len()
        );
        let executed_calls = execute_partner_tool_calls(&tool_calls);
        messages.push(openai_assistant_message(&response.text, &tool_calls));

        for executed in &executed_calls {
            total_tool_tokens += executed.result.compact.token_estimate;
            println!("  tool_call: {}", executed.call.tool_id);
            println!(
                "  result: {}",
                cap_text(&executed.result.compact.summary, 140)
            );
            messages.push(json!({
                "role": "tool",
                "tool_call_id": executed.call.call_id,
                "name": executed.call.native_name,
                "content": serde_json::to_string(&executed.result.compact)?,
            }));
        }
    }

    anyhow::bail!(
        "native tool loop exceeded {} turns without a final answer",
        MAX_NATIVE_TOOL_TURNS
    )
}

fn run_ollama_native_tool_loop(
    adapter: RegisteredAdapter,
    tool_schema: Value,
    prompt: &str,
) -> anyhow::Result<()> {
    let start = Instant::now();
    let mut messages = vec![json!({"role": "user", "content": prompt})];
    let mut total_tool_tokens = 0u64;

    for turn in 0..MAX_NATIVE_TOOL_TURNS {
        let response = complete_with_adapter(
            adapter.clone(),
            ModelRequest {
                user: prompt.to_string(),
                max_output_tokens: Some(256),
                tool_schemas: Some(tool_schema.clone()),
                metadata: Some(json!({"messages": messages.clone()})),
                ..Default::default()
            },
        )?;
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            println!("  final_answer: {}", cap_text(&response.text, 300));
            println!("  turns: {}", turn + 1);
            println!("  total_duration: {}ms", start.elapsed().as_millis());
            println!("  tool_result_tokens: {}", total_tool_tokens);
            return Ok(());
        }

        println!(
            "  turn {} requested {} tool calls",
            turn + 1,
            tool_calls.len()
        );
        let executed_calls = execute_partner_tool_calls(&tool_calls);
        messages.push(ollama_assistant_message(&response.text, &tool_calls));

        for executed in &executed_calls {
            total_tool_tokens += executed.result.compact.token_estimate;
            println!("  tool_call: {}", executed.call.tool_id);
            println!(
                "  result: {}",
                cap_text(&executed.result.compact.summary, 140)
            );
            messages.push(ollama_tool_message(executed));
        }
    }

    anyhow::bail!(
        "native tool loop exceeded {} turns without a final answer",
        MAX_NATIVE_TOOL_TURNS
    )
}

fn run_gemini_native_tool_loop(
    adapter: RegisteredAdapter,
    tool_schema: Value,
    prompt: &str,
) -> anyhow::Result<()> {
    let start = Instant::now();
    let mut contents = vec![json!({
        "role": "user",
        "parts": [{"text": prompt}],
    })];
    let mut total_tool_tokens = 0u64;

    for turn in 0..MAX_NATIVE_TOOL_TURNS {
        let response = complete_with_adapter(
            adapter.clone(),
            ModelRequest {
                user: prompt.to_string(),
                max_output_tokens: Some(256),
                tool_schemas: Some(tool_schema.clone()),
                metadata: Some(json!({"contents": contents.clone()})),
                ..Default::default()
            },
        )?;
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            println!("  final_answer: {}", cap_text(&response.text, 300));
            println!("  turns: {}", turn + 1);
            println!("  total_duration: {}ms", start.elapsed().as_millis());
            println!("  tool_result_tokens: {}", total_tool_tokens);
            return Ok(());
        }

        println!(
            "  turn {} requested {} tool calls",
            turn + 1,
            tool_calls.len()
        );
        let executed_calls = execute_partner_tool_calls(&tool_calls);
        contents.push(json!({
            "role": "model",
            "parts": tool_calls
                .iter()
                .map(|call| {
                    json!({
                        "functionCall": {
                            "name": call.native_name,
                            "args": call.arguments_json,
                        }
                    })
                })
                .collect::<Vec<_>>()
        }));

        for executed in &executed_calls {
            total_tool_tokens += executed.result.compact.token_estimate;
            println!("  tool_call: {}", executed.call.tool_id);
            println!(
                "  result: {}",
                cap_text(&executed.result.compact.summary, 140)
            );
        }

        contents.push(json!({
            "role": "user",
            "parts": executed_calls
                .iter()
                .map(|executed| {
                    json!({
                        "functionResponse": {
                            "name": executed.call.native_name,
                            "response": {
                                "result": executed.result.compact.clone(),
                            }
                        }
                    })
                })
                .collect::<Vec<_>>()
        }));
    }

    anyhow::bail!(
        "native tool loop exceeded {} turns without a final answer",
        MAX_NATIVE_TOOL_TURNS
    )
}

fn run_provider_native_tools(text: &str, provider: &str, model: &str) -> anyhow::Result<()> {
    require_real_native_tool_gates()?;

    let (provider_config, model_config) = resolve_provider_and_model(provider, model)?;
    let display_provider = display_partner_provider_id(provider_config.provider_id.0.as_str());
    let tool_schema =
        crate::dynamic_tools::provider_native_schema(display_provider, &model_config.model_id.0);

    if tool_schema
        .get("function_calling_supported")
        .and_then(|value| value.as_bool())
        == Some(false)
    {
        let note = tool_schema
            .get("note")
            .and_then(|value| value.as_str())
            .unwrap_or("native tools are unsupported for this provider/model");
        anyhow::bail!(note.to_string());
    }

    let adapter = build_live_adapter(&provider_config, &model_config)?;
    println!("=== Native Tool Loop ===");
    println!("  provider: {}", display_provider);
    println!("  model: {}", model_config.model_id.0);

    let prompt = partner_prompt(text);
    match provider_config.kind {
        ProviderKind::Gemini => run_gemini_native_tool_loop(adapter, tool_schema, &prompt),
        ProviderKind::OpenAiCompatible => {
            run_openai_native_tool_loop(adapter, tool_schema, &prompt)
        }
        ProviderKind::LocalOllama => run_ollama_native_tool_loop(adapter, tool_schema, &prompt),
        _ => anyhow::bail!(
            "provider kind {:?} is not supported for native tools",
            provider_config.kind
        ),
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

fn estimate_text_tokens(text: &str) -> u64 {
    if text.trim().is_empty() {
        1
    } else {
        ((text.chars().count() as u64) / 4).max(1)
    }
}

fn task_text_for_use_case(use_case: &str) -> &'static str {
    match use_case {
        "repo_summary" => "Summarize the current repository status",
        "provider_report" => "Show provider health and recommendations",
        "diff_triage" => "Review recent git changes and summarize",
        "issue_report" => "Check for project issues and report",
        "local_data" => "Show local data status and export guidance",
        "acceptance_summary" => "Summarize acceptance test results",
        "coding_help_readonly" => "Help with read-only code review of the project",
        "provider_selection" => "Recommend the best provider for a local task",
        "small_task" => "Answer a small task without extra project context",
        _ => "Summarize project status",
    }
}

fn should_skip_tools_for_use_case(use_case: &str) -> bool {
    matches!(use_case, "small_task" | "quick_answer" | "simple_answer")
}

fn args_for_compact_tool(tool_id: &str, use_case: Option<&str>, text: &str) -> Value {
    match tool_id {
        "project.files.read" => {
            let path = match use_case.unwrap_or("") {
                "local_data" => "docs/manual-dogfood-guide.md",
                "acceptance_summary" => "docs/agent-kickoff.md",
                "coding_help_readonly" => "cortex-cli/src/partner_workflow.rs",
                _ => "README.md",
            };
            json!({ "path": path })
        }
        "project.search_text" => {
            let query = match use_case.unwrap_or("") {
                "issue_report" => "TODO",
                "coding_help_readonly" => "compact",
                "acceptance_summary" => "PASS",
                _ if text.to_lowercase().contains("provider") => "provider",
                _ => "cortex",
            };
            json!({ "query": query })
        }
        "project.files.list" => json!({ "path": "." }),
        _ => json!({}),
    }
}

fn execute_compact_tool(tool_id: &str, args: &Value) -> crate::dynamic_tools::ToolResult {
    crate::dynamic_tools::execute_tool(tool_id, args).unwrap_or_else(|error| {
        let call = PartnerToolCall {
            call_id: format!("compact-{}", tool_id.replace('.', "-")),
            native_name: crate::dynamic_tools::native_tool_name(tool_id),
            tool_id: tool_id.to_string(),
            arguments_json: args.clone(),
        };
        tool_execution_error(&call, &error.to_string())
    })
}

fn execute_compact_tools(
    tools: &[String],
    text: &str,
    use_case: Option<&str>,
) -> Vec<crate::dynamic_tools::ToolResult> {
    tools
        .iter()
        .take(5)
        .map(|tool_id| {
            let args = args_for_compact_tool(tool_id, use_case, text);
            execute_compact_tool(tool_id, &args)
        })
        .collect()
}

fn compact_context_tokens(results: &[crate::dynamic_tools::ToolResult]) -> u64 {
    results
        .iter()
        .map(|result| result.compact.token_estimate)
        .sum()
}

fn raw_tool_tokens_avoided(results: &[crate::dynamic_tools::ToolResult]) -> u64 {
    results
        .iter()
        .map(|result| {
            let raw_estimate = ((result.compact.byte_count + 3) / 4)
                .max(result.compact.token_estimate)
                .saturating_add(result.compact.omitted_count.saturating_mul(6));
            raw_estimate.saturating_sub(result.compact.token_estimate)
        })
        .sum()
}

fn compact_tool_summary_value(result: &crate::dynamic_tools::ToolResult, verbose: bool) -> Value {
    let preview_limit = if verbose { 8 } else { 4 };
    let compact = &result.compact;
    json!({
        "tool_id": &compact.tool_id,
        "status": &compact.status,
        "kind": compact.kind,
        "summary": &compact.summary,
        "preview_lines": compact.preview_lines.iter().take(preview_limit).cloned().collect::<Vec<_>>(),
        "item_count": compact.item_count,
        "omitted_count": compact.omitted_count,
        "byte_count": compact.byte_count,
        "token_estimate": compact.token_estimate,
        "truncated": compact.truncated,
        "resource_ref": &compact.resource_ref,
        "resource_uri": &compact.resource_uri,
        "safety": &compact.safety,
    })
}

fn workflow_safety_status(results: &[crate::dynamic_tools::ToolResult]) -> &'static str {
    if results.iter().any(|result| {
        !result.compact.safety.read_only
            || !result.compact.safety.secret_scanned
            || result.compact.safety.raw_output_stored
    }) {
        "unsafe"
    } else if results.iter().any(|result| result.status == "denied") {
        "safe_readonly_with_denials"
    } else {
        "safe_readonly"
    }
}

fn final_summary_for_workflow(
    use_case: &str,
    results: &[crate::dynamic_tools::ToolResult],
) -> String {
    if results.is_empty() {
        return format!(
            "{} completed without tool context; small task path used",
            use_case
        );
    }
    let summaries = results
        .iter()
        .map(|result| result.compact.summary.as_str())
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "{} used {} compact read-only tool results: {}",
        use_case,
        results.len(),
        cap_text(&summaries, 360)
    )
}

pub(crate) fn workflow_result_for_use_case(
    use_case: &str,
    mock_tools: bool,
    compact: bool,
    verbose_tools: bool,
) -> Value {
    let text = task_text_for_use_case(use_case);
    let skip_tools = should_skip_tools_for_use_case(use_case) || (!mock_tools && !compact);
    let selected_tools: Vec<String> = if skip_tools {
        Vec::new()
    } else {
        selected_tools_for_use_case(use_case)
            .into_iter()
            .map(str::to_string)
            .collect()
    };
    let results = execute_compact_tools(&selected_tools, text, Some(use_case));
    let compact_tokens = compact_context_tokens(&results);
    let estimated_context_tokens = estimate_text_tokens(text).saturating_add(compact_tokens);
    let avoided = raw_tool_tokens_avoided(&results);
    let compact_tool_summaries: Vec<Value> = results
        .iter()
        .map(|result| compact_tool_summary_value(result, verbose_tools))
        .collect();

    json!({
        "use_case": use_case,
        "status": if skip_tools { "skipped_tools" } else { "mock_executed" },
        "tools_selected": selected_tools,
        "tools_executed": results.len(),
        "compact_tools_used": !results.is_empty(),
        "compact_tool_results": results.len(),
        "compact_tool_summaries": compact_tool_summaries,
        "estimated_context_tokens": estimated_context_tokens,
        "raw_tool_tokens_avoided": avoided,
        "final_summary": final_summary_for_workflow(use_case, &results),
        "safety_status": workflow_safety_status(&results),
        "fallback_used": skip_tools,
    })
}

pub fn run_partner_mock_tools(text: &str) -> anyhow::Result<()> {
    println!("=== Partner Dynamic Tool Workflow (mock) ===");
    println!("  task: {}", cap_text(text, 120));

    let tools = select_tools_for_task(text);
    println!("  selected_tools: {:?}", tools);

    let mut audit_ids: Vec<String> = Vec::new();
    let start = Instant::now();
    let results = execute_compact_tools(&tools, text, None);

    for (i, result) in results.iter().enumerate() {
        println!();
        println!(
            "  --- tool {}/{}: {} ---",
            i + 1,
            results.len(),
            result.tool_id
        );
        let audit_id = uuid::Uuid::new_v4().to_string();
        audit_ids.push(audit_id.clone());

        println!("  status: {}", result.status);
        println!("  summary: {}", cap_text(&result.compact.summary, 160));
        println!("  token_estimate: {}", result.compact.token_estimate);
        println!("  duration: {}ms", result.duration_ms);
    }

    let total_dur = start.elapsed().as_millis() as u64;
    let summary = final_summary_for_workflow("ad_hoc", &results);

    println!();
    println!("=== Partner Tool Workflow Complete ===");
    println!("  tools_executed: {}", results.len());
    println!("  compact_tools_used: {}", !results.is_empty());
    println!(
        "  estimated_context_tokens: {}",
        compact_context_tokens(&results)
    );
    println!(
        "  raw_tool_tokens_avoided: {}",
        raw_tool_tokens_avoided(&results)
    );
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
    if native_tools {
        return run_provider_native_tools(text, provider, model);
    }
    run_partner_mock_tools(text)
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
    build_partner_model_reports(provider, model)
        .map(|reports| {
            reports
                .into_iter()
                .map(|report| {
                    let (_, _, unsupported_reason, supported_tool_count) =
                        native_support(&report.provider_id, &report.model_id);
                    json!({
                        "provider_id": report.provider_id,
                        "model_id": report.model_id,
                        "schema_export_supported": report.schema_export_supported,
                        "live_tool_loop_status": report.live_loop_status,
                        "supported_tool_count": supported_tool_count,
                        "unsupported_reason": unsupported_reason,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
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

const PARTNER_PROVIDER_ORDER: [&str; 5] =
    ["ollama_local", "groq", "cerebras", "gemini", "openrouter"];
const PARTNER_USE_CASES: [&str; 8] = [
    "repo_summary",
    "provider_report",
    "diff_triage",
    "issue_report",
    "local_data",
    "acceptance_summary",
    "coding_help_readonly",
    "provider_selection",
];

#[derive(Debug, Clone)]
struct PartnerModelReport {
    provider_id: String,
    display_name: String,
    model_id: String,
    status: String,
    quality: String,
    key_present: bool,
    schema_export_supported: bool,
    live_loop_status: String,
    notes: String,
    recommendation: String,
    deprecation_note: Option<String>,
    probe_status: Option<String>,
    probe_latency_ms: Option<i64>,
    local: bool,
}

#[derive(Debug, Clone)]
struct LiveProviderEvidence {
    provider_id: String,
    model_id: String,
    status: String,
}

fn provider_configs_in_order(registry: &ProviderRegistry) -> Vec<ProviderConfig> {
    let mut providers = Vec::new();

    for provider_id in PARTNER_PROVIDER_ORDER {
        if let Some(provider) = registry.get_provider(&ProviderId::new(provider_id)) {
            providers.push(provider.clone());
        }
    }

    for card in registry.list_provider_cards() {
        if providers
            .iter()
            .any(|provider| provider.provider_id == card.provider.provider_id)
        {
            continue;
        }
        providers.push(card.provider.clone());
    }

    providers
}

fn open_partner_db() -> Option<Database> {
    crate::open_db().ok()
}

fn latest_live_provider_evidence() -> Vec<LiveProviderEvidence> {
    let log_dir = Path::new("artifacts").join("logs");
    let mut candidates: Vec<_> = fs::read_dir(&log_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .map(|name| {
                    name.starts_with("phase") && name.ends_with("-live-provider-dogfood.json")
                })
                .unwrap_or(false)
        })
        .collect();

    candidates.sort_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok());
    candidates.reverse();

    for entry in candidates {
        let payload = fs::read_to_string(entry.path())
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let Some(payload) = payload else {
            continue;
        };
        if payload.get("status").and_then(|value| value.as_str()) != Some("classified") {
            continue;
        }
        let Some(results) = payload.get("results").and_then(|value| value.as_array()) else {
            continue;
        };

        let evidence: Vec<_> = results
            .iter()
            .filter_map(|entry| {
                Some(LiveProviderEvidence {
                    provider_id: entry.get("provider")?.as_str()?.to_string(),
                    model_id: entry.get("model")?.as_str()?.to_string(),
                    status: entry.get("status")?.as_str()?.to_string(),
                })
            })
            .collect();
        if !evidence.is_empty() {
            return evidence;
        }
    }

    Vec::new()
}

fn latest_live_status<'a>(
    evidence: &'a [LiveProviderEvidence],
    provider_id: &str,
    model_id: &str,
) -> Option<&'a str> {
    evidence
        .iter()
        .find(|entry| entry.provider_id == provider_id && entry.model_id == model_id)
        .map(|entry| entry.status.as_str())
}

fn latest_probe_for_model(
    db: Option<&Database>,
    provider_id: &str,
    model_id: &str,
) -> Option<ProviderProbeRow> {
    let db = db?;
    db.list_provider_probes_by_provider(provider_id, 20)
        .ok()?
        .into_iter()
        .find(|row| row.model_id == model_id)
}

fn model_deprecation_note(provider_id: &str, model_id: &str) -> Option<&'static str> {
    match (provider_id, model_id) {
        ("cerebras", "llama3.1-8b") => Some("May 27 2026"),
        _ => None,
    }
}

fn model_note(provider_id: &str, model: &ModelConfig) -> String {
    match (provider_id, model.model_id.0.as_str()) {
        ("ollama", "qwen3.5:4b") => "local native tools, no quota".into(),
        ("ollama", "llama3.2") => "local fallback model".into(),
        ("groq", "llama-3.3-70b-versatile") => "current fast cloud, tool-capable".into(),
        ("groq", "llama-3.1-8b-instant") => "fast legacy, still free".into(),
        ("cerebras", "gpt-oss-120b") => "current large model, free".into(),
        ("cerebras", "llama3.1-8b") => "to be deprecated May 2026".into(),
        ("gemini", "gemini-2.5-flash-lite") => "current free tier, tool-capable".into(),
        ("gemini", "gemini-2.5-flash") => "current free tier, tool-capable".into(),
        ("gemini", "gemini-2.5-pro") => "current free tier, long-context".into(),
        ("gemini", "gemini-2.0-flash-lite") => "no function calling".into(),
        ("openrouter", "meta-llama/llama-3.2-3b-instruct:free") => {
            "named free model with text output".into()
        }
        ("openrouter", "openrouter/free") => "unstable, often empty".into(),
        _ => {
            if model.tags.iter().any(|tag| tag == "fast") {
                "fast path".into()
            } else if model.tags.iter().any(|tag| tag == "large") {
                "large-context option".into()
            } else {
                "runtime-configured model".into()
            }
        }
    }
}

fn native_support(provider_id: &str, model_id: &str) -> (bool, String, Option<String>, u64) {
    let schema = crate::dynamic_tools::provider_native_schema(provider_id, model_id);
    let explicitly_unsupported = schema.get("supported").and_then(|value| value.as_bool())
        == Some(false)
        || schema
            .get("function_calling_supported")
            .and_then(|value| value.as_bool())
            == Some(false);
    let schema_export_supported = !explicitly_unsupported
        && (schema
            .get("tools")
            .and_then(|value| value.as_array())
            .is_some()
            || schema
                .get("functionDeclarations")
                .and_then(|value| value.as_array())
                .is_some()
            || schema
                .get("function_calling_supported")
                .and_then(|value| value.as_bool())
                == Some(true));
    let unsupported_reason = if schema_export_supported {
        None
    } else {
        schema
            .get("note")
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| Some("native tools unsupported".into()))
    };
    let supported_tool_count = if schema_export_supported {
        crate::dynamic_tools::supported_tool_ids().len() as u64
    } else {
        0
    };

    (
        schema_export_supported,
        if schema_export_supported {
            "implemented".into()
        } else {
            "unsupported".into()
        },
        unsupported_reason,
        supported_tool_count,
    )
}

fn model_quality(
    local: bool,
    probe: Option<&ProviderProbeRow>,
    schema_export_supported: bool,
    model_id: &str,
    deprecation_note: Option<&str>,
    live_status: Option<&str>,
) -> String {
    if model_id == "openrouter/free" {
        return "empty_output".into();
    }
    if deprecation_note.is_some() {
        return "deprecated".into();
    }
    if !schema_export_supported {
        return "unsupported_tools".into();
    }
    if let Some(status) = live_status {
        return match status {
            "success" => "good".into(),
            "no_tool_call" if local => "usable_local_no_native_tool".into(),
            "no_tool_call" => "no_tool_call".into(),
            "rate_limited" => "rate_limited".into(),
            "auth_error" => "auth_error".into(),
            "model_not_found" => "model_not_found".into(),
            "denied_tool" => "denied_tool".into(),
            "provider_error" => "provider_error".into(),
            "timeout" => "timeout".into(),
            _ => "usable".into(),
        };
    }
    if local || probe.is_some_and(|row| row.status == "success") {
        return "good".into();
    }
    "usable".into()
}

fn model_recommendation(
    provider_id: &str,
    key_present: bool,
    probe: Option<&ProviderProbeRow>,
    quality: &str,
    unsupported_reason: Option<&str>,
) -> String {
    if let Some(reason) = unsupported_reason {
        return reason.to_string();
    }
    if quality == "unsupported_tools" {
        return "unsupported for tool workflows".into();
    }
    if quality == "deprecated" {
        return "avoid deprecated model for tool workflows".into();
    }
    if quality == "model_not_found" {
        return match provider_id {
            "cerebras" => "configured model unavailable; requires model update".into(),
            "openrouter" => "manual model selection required".into(),
            _ => "configured model unavailable".into(),
        };
    }
    if quality == "rate_limited" {
        return "rate limited in latest live proof".into();
    }
    if quality == "auth_error" {
        return "provider auth error in latest live proof".into();
    }
    if quality == "provider_error" {
        return "latest live proof hit provider error".into();
    }
    if quality == "timeout" {
        return "latest live proof timed out".into();
    }
    if quality == "denied_tool" {
        return "provider denied native tool call".into();
    }
    if quality == "no_tool_call" {
        return "latest live proof returned no tool call".into();
    }
    if quality == "usable_local_no_native_tool" {
        return "usable locally, but native tool loop did not trigger".into();
    }
    if quality == "empty_output" {
        return "use a named model instead".into();
    }
    if !key_present && provider_id != "ollama" {
        return "set provider API key".into();
    }
    if probe.is_some_and(|row| row.status == "success") {
        return match provider_id {
            "ollama" => "best for local native tools".into(),
            "groq" => "fast cloud (healthy)".into(),
            "cerebras" => "large free fallback (healthy)".into(),
            "gemini" => "long-context free tier (healthy)".into(),
            "openrouter" => "named-model fallback (healthy)".into(),
            _ => "healthy".into(),
        };
    }
    match provider_id {
        "ollama" => "best for local native tools".into(),
        "groq" => "fast cloud".into(),
        "cerebras" => "large free fallback".into(),
        "gemini" => "long-context free tier".into(),
        "openrouter" => "use named model".into(),
        _ => "usable".into(),
    }
}

fn ollama_model_installed(model_id: &str) -> bool {
    std::process::Command::new("ollama")
        .arg("list")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains(model_id))
        .unwrap_or(false)
}

fn model_status(local: bool, model_id: &str) -> String {
    if !local {
        return "available".into();
    }
    if ollama_model_installed(model_id) {
        "installed".into()
    } else {
        "configured".into()
    }
}

fn build_partner_model_reports(
    provider_filter: Option<&str>,
    model_filter: Option<&str>,
) -> anyhow::Result<Vec<PartnerModelReport>> {
    let registry = crate::load_registry()?;
    let db = open_partner_db();
    let live_evidence = latest_live_provider_evidence();
    let provider_filter = provider_filter.map(canonical_partner_provider_id);
    let mut reports = Vec::new();

    for provider in provider_configs_in_order(&registry) {
        if provider_filter.is_some_and(|filter| provider.provider_id.0 != filter) {
            continue;
        }

        let display_provider_id = display_partner_provider_id(provider.provider_id.0.as_str());
        let local = matches!(provider.kind, ProviderKind::LocalOllama);
        let key_present = local
            || provider
                .api_key_env
                .as_deref()
                .map(|env_name| std::env::var(env_name).is_ok())
                .unwrap_or(true);

        for model in &provider.models {
            if model_filter.is_some_and(|filter| model.model_id.0 != filter) {
                continue;
            }

            let probe = latest_probe_for_model(
                db.as_ref(),
                provider.provider_id.0.as_str(),
                model.model_id.0.as_str(),
            );
            let (schema_export_supported, live_loop_status, unsupported_reason, _) =
                native_support(display_provider_id, model.model_id.0.as_str());
            let deprecation_note =
                model_deprecation_note(display_provider_id, model.model_id.0.as_str())
                    .map(str::to_string);
            let live_status = if local {
                None
            } else {
                latest_live_status(
                    &live_evidence,
                    display_provider_id,
                    model.model_id.0.as_str(),
                )
            };
            let quality = model_quality(
                local,
                probe.as_ref(),
                schema_export_supported,
                model.model_id.0.as_str(),
                deprecation_note.as_deref(),
                live_status,
            );
            let recommendation = model_recommendation(
                display_provider_id,
                key_present,
                probe.as_ref(),
                &quality,
                unsupported_reason.as_deref(),
            );

            reports.push(PartnerModelReport {
                provider_id: display_provider_id.to_string(),
                display_name: provider.display_name.clone(),
                model_id: model.model_id.0.clone(),
                status: model_status(local, model.model_id.0.as_str()),
                quality,
                key_present,
                schema_export_supported,
                live_loop_status,
                notes: model_note(display_provider_id, model),
                recommendation,
                deprecation_note,
                probe_status: probe.as_ref().map(|row| row.status.clone()),
                probe_latency_ms: probe.as_ref().map(|row| row.latency_ms),
                local,
            });
        }
    }

    Ok(reports)
}

fn preferred_model_score(report: &PartnerModelReport) -> i32 {
    let mut score = match report.quality.as_str() {
        "good" => 60,
        "usable_local_no_native_tool" => 35,
        "usable" => 40,
        "rate_limited" => 12,
        "no_tool_call" => 8,
        "deprecated" => 15,
        "timeout" => 0,
        "auth_error" => -25,
        "provider_error" => -30,
        "denied_tool" => -35,
        "model_not_found" => -45,
        "empty_output" => -30,
        "unsupported_tools" => -60,
        _ => 0,
    };
    if report.probe_status.as_deref() == Some("success") {
        score += 10;
    }
    if report.local {
        score += 10;
    }
    if matches!(
        report.model_id.as_str(),
        "qwen3.5:4b" | "gpt-oss-120b" | "gemini-2.5-flash-lite"
    ) {
        score += 6;
    }
    if report.model_id.contains("70b") {
        score += 5;
    }
    if report.model_id.contains("2.0-flash-lite") || report.model_id == "openrouter/free" {
        score -= 20;
    }
    score
}

fn use_case_prefers_local(use_case: &str) -> bool {
    matches!(
        use_case,
        "repo_summary" | "diff_triage" | "local_data" | "coding_help_readonly"
    )
}

fn selected_tools_for_use_case(use_case: &str) -> Vec<&'static str> {
    match use_case {
        "repo_summary" => vec!["project.files.list", "project.git.status"],
        "provider_report" => vec!["cortex.provider.health"],
        "diff_triage" => vec!["project.git.status", "project.git.diff_summary"],
        "issue_report" => vec!["project.search_text", "project.files.read"],
        "local_data" => vec!["project.files.list", "project.files.read"],
        "acceptance_summary" => vec!["project.files.read", "project.git.status"],
        "coding_help_readonly" => vec!["project.search_text", "project.files.read"],
        "provider_selection" => vec!["cortex.provider.health"],
        _ => vec!["project.git.status"],
    }
}

fn rank_report_for_use_case(report: &PartnerModelReport, use_case: &str) -> i32 {
    let mut score = preferred_model_score(report);

    if report.live_loop_status == "implemented" {
        score += 20;
    }
    if report.probe_status.as_deref() == Some("success") {
        score += 15;
    }
    if report.probe_status.as_deref() == Some("error") {
        score -= 15;
    }
    if !report.key_present && !report.local {
        score -= 40;
    }
    if use_case_prefers_local(use_case) && report.local {
        score += 25;
    }
    if !use_case_prefers_local(use_case) && !report.local {
        score += 5;
    }
    if report.provider_id == "groq" && matches!(use_case, "provider_report" | "provider_selection")
    {
        score += 5;
    }
    if report.provider_id == "gemini" && use_case == "issue_report" {
        score += 4;
    }

    score
}

fn auto_select_reason(report: &PartnerModelReport, use_case: &str) -> String {
    if report.local && use_case_prefers_local(use_case) {
        "local native tools with no quota".into()
    } else if report.probe_status.as_deref() == Some("success") {
        format!(
            "healthy {} provider with native tool support",
            report.provider_id
        )
    } else {
        report.recommendation.clone()
    }
}

fn sorted_reports_for_use_case(use_case: &str) -> anyhow::Result<Vec<PartnerModelReport>> {
    let mut reports = build_partner_model_reports(None, None)?;
    reports.sort_by(|left, right| {
        rank_report_for_use_case(right, use_case).cmp(&rank_report_for_use_case(left, use_case))
    });
    Ok(reports)
}

pub(crate) fn partner_auto_select_value(use_case: &str) -> anyhow::Result<Value> {
    let reports = sorted_reports_for_use_case(use_case)?;
    let selected = reports
        .first()
        .ok_or_else(|| anyhow::anyhow!("no partner models configured"))?;
    Ok(json!({
        "mode": "auto",
        "use_case": use_case,
        "selected_provider": selected.provider_id,
        "selected_model": selected.model_id,
        "reason": auto_select_reason(selected, use_case),
    }))
}

pub(crate) fn partner_recommend_value(use_case: &str) -> anyhow::Result<Value> {
    let reports = sorted_reports_for_use_case(use_case)?;
    let primary = reports
        .first()
        .ok_or_else(|| anyhow::anyhow!("no partner models configured"))?;
    let fallback = reports
        .iter()
        .find(|candidate| candidate.provider_id != primary.provider_id)
        .unwrap_or(primary);
    Ok(json!({
        "use_case": use_case,
        "primary": primary.provider_id,
        "primary_model": primary.model_id,
        "fallback": fallback.provider_id,
        "fallback_model": fallback.model_id,
        "reason": auto_select_reason(primary, use_case),
    }))
}

pub(crate) fn partner_hybrid_plan_value(use_case: &str) -> anyhow::Result<Value> {
    let auto = partner_auto_select_value(use_case)?;
    let selected_tools = selected_tools_for_use_case(use_case);
    let strategy = if selected_tools.is_empty() {
        "no_tools"
    } else {
        "dynamic_tools_then_model"
    };
    Ok(json!({
        "mode": "hybrid",
        "use_case": use_case,
        "strategy": strategy,
        "selected_tools": selected_tools,
        "selected_provider": auto["selected_provider"],
        "selected_model": auto["selected_model"],
        "provider": auto["selected_provider"],
        "model": auto["selected_model"],
        "reduction": if selected_tools.is_empty() { "minimal" } else { "30-82%" },
    }))
}

pub(crate) fn partner_models_inventory_value() -> anyhow::Result<Value> {
    let reports = build_partner_model_reports(None, None)?;
    let mut providers = Vec::new();

    for provider_id in ["ollama", "groq", "cerebras", "gemini", "openrouter"] {
        let provider_reports: Vec<_> = reports
            .iter()
            .filter(|report| report.provider_id == provider_id)
            .cloned()
            .collect();
        if provider_reports.is_empty() {
            continue;
        }

        let recommended = provider_reports
            .iter()
            .max_by_key(|report| preferred_model_score(report))
            .cloned()
            .unwrap_or_else(|| provider_reports[0].clone());

        let models: Vec<Value> = provider_reports
            .iter()
            .map(|report| {
                let mut value = json!({
                    "provider": report.provider_id,
                    "model": report.model_id,
                    "status": report.status,
                    "quality": report.quality,
                    "notes": report.notes,
                });
                if let Some(ref note) = report.deprecation_note {
                    value["deprecation_note"] = Value::String(note.clone());
                }
                value
            })
            .collect();

        providers.push(json!({
            "provider_id": provider_reports[0].provider_id,
            "display_name": provider_reports[0].display_name,
            "key_present": provider_reports[0].key_present,
            "auto_model_enabled": true,
            "recommended_model": recommended.model_id,
            "recommendation_reason": recommended.recommendation,
            "models": models,
        }));
    }

    Ok(json!({"providers": providers}))
}

pub(crate) fn partner_parity_entries() -> anyhow::Result<Vec<Value>> {
    let reports = build_partner_model_reports(None, None)?;
    Ok(reports
        .iter()
        .map(|report| {
            json!({
                "provider": report.provider_id,
                "model": report.model_id,
                "key_present": report.key_present,
                "schema_export": report.schema_export_supported,
                "live_loop": report.live_loop_status,
                "quality": report.quality,
                "recommendation": report.recommendation,
                "probe_status": report.probe_status,
                "probe_latency_ms": report.probe_latency_ms,
            })
        })
        .collect())
}

fn quality_matrix_entries() -> anyhow::Result<Vec<Value>> {
    let reports = build_partner_model_reports(None, None)?;
    let mut matrix = Vec::new();

    for use_case in PARTNER_USE_CASES {
        let auto = partner_auto_select_value(use_case)?;
        for report in &reports {
            matrix.push(json!({
                "provider": report.provider_id,
                "model": report.model_id,
                "use_case": use_case,
                "native_loop": report.live_loop_status,
                "quality": report.quality,
                "recommended": auto["selected_provider"] == report.provider_id && auto["selected_model"] == report.model_id,
            }));
        }
    }

    Ok(matrix)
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
    partner_parity_entries().unwrap_or_default()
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
    build_partner_model_reports(None, None)
        .map(|reports| {
            reports
                .into_iter()
                .map(|report| {
                    json!({
                        "provider": report.provider_id,
                        "model": report.model_id,
                        "quality": report.quality,
                        "loop_status": report.live_loop_status,
                        "notes": report.notes,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn run_workflow(
    use_case: &str,
    mock: bool,
    all: bool,
    json: bool,
    compact: bool,
    verbose_tools: bool,
) -> anyhow::Result<()> {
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

    let mut results: Vec<Value> = Vec::new();
    for case in &cases {
        let result = workflow_result_for_use_case(case, mock, compact || mock, verbose_tools);
        if json {
            results.push(result);
        } else {
            println!("  --- {} ---", case);
            println!(
                "  status: {}",
                result["status"].as_str().unwrap_or("unknown")
            );
            println!(
                "  compact_tools_used: {}",
                result["compact_tools_used"].as_bool().unwrap_or(false)
            );
            println!(
                "  compact_tool_results: {}",
                result["compact_tool_results"].as_u64().unwrap_or(0)
            );
            println!(
                "  estimated_context_tokens: {}",
                result["estimated_context_tokens"].as_u64().unwrap_or(0)
            );
            println!(
                "  raw_tool_tokens_avoided: {}",
                result["raw_tool_tokens_avoided"].as_u64().unwrap_or(0)
            );
            println!(
                "  safety_status: {}",
                result["safety_status"].as_str().unwrap_or("unknown")
            );
            println!(
                "  final_summary: {}",
                result["final_summary"].as_str().unwrap_or("")
            );
            println!();
        }
    }
    if json && !results.is_empty() {
        println!("{}", serde_json::to_string_pretty(&results)?);
    }
    Ok(())
}

pub fn run_quality_matrix(json: bool) -> anyhow::Result<()> {
    let matrix = quality_matrix_entries()?;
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
    let rec = partner_recommend_value(use_case)?;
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
    let filtered = build_partner_model_reports(provider, None)?;
    if json {
        let out: Vec<serde_json::Value> = filtered
            .iter()
            .map(|report| {
                let mut value = json!({
                    "provider": report.provider_id,
                    "model": report.model_id,
                    "status": report.status,
                    "quality": report.quality,
                    "notes": report.notes,
                });
                if let Some(ref note) = report.deprecation_note {
                    value["deprecation_note"] = Value::String(note.clone());
                }
                value
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!("=== Model Registry ===");
        for report in &filtered {
            let dn = if let Some(ref note) = report.deprecation_note {
                format!(" [{}]", note)
            } else {
                String::new()
            };
            println!(
                "  {} | {} | {} | {}{}",
                report.provider_id, report.model_id, report.quality, report.notes, dn
            );
        }
    }
    Ok(())
}

pub fn run_auto_select(use_case: &str, json: bool) -> anyhow::Result<()> {
    let out = partner_auto_select_value(use_case)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!(
            "  AUTO → {} / {} — {}",
            out["selected_provider"], out["selected_model"], out["reason"]
        );
    }
    Ok(())
}

pub fn run_hybrid_plan(use_case: &str, json: bool) -> anyhow::Result<()> {
    let out = partner_hybrid_plan_value(use_case)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!(
            "  HYBRID → {} tools: {:?}",
            out["strategy"], out["selected_tools"]
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        ExecutedPartnerToolCall, PartnerToolCall, model_recommendation, ollama_assistant_message,
        ollama_tool_message, workflow_result_for_use_case,
    };
    use serde_json::{Value, json};

    const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

    #[test]
    fn empty_output_recommendation_beats_missing_key_prompt() {
        assert_eq!(
            model_recommendation("openrouter", false, None, "empty_output", None),
            "use a named model instead"
        );
    }

    #[test]
    fn deprecated_recommendation_beats_missing_key_prompt() {
        assert_eq!(
            model_recommendation("cerebras", false, None, "deprecated", None),
            "avoid deprecated model for tool workflows"
        );
    }

    #[test]
    fn model_not_found_recommendation_is_provider_specific() {
        assert_eq!(
            model_recommendation("cerebras", true, None, "model_not_found", None),
            "configured model unavailable; requires model update"
        );
        assert_eq!(
            model_recommendation("openrouter", true, None, "model_not_found", None),
            "manual model selection required"
        );
    }

    #[test]
    fn rate_limited_recommendation_beats_healthy_fallback_text() {
        assert_eq!(
            model_recommendation("gemini", true, None, "rate_limited", None),
            "rate limited in latest live proof"
        );
    }

    #[test]
    fn ollama_assistant_message_keeps_arguments_as_object() {
        let message = ollama_assistant_message(
            "",
            &[PartnerToolCall {
                call_id: "call-1".into(),
                native_name: "project.git.status".into(),
                tool_id: "project.git.status".into(),
                arguments_json: json!({"path": "README.md"}),
            }],
        );

        assert_eq!(message["role"], json!("assistant"));
        assert_eq!(
            message["tool_calls"][0]["function"]["name"],
            json!("project.git.status")
        );
        assert_eq!(
            message["tool_calls"][0]["function"]["arguments"],
            json!({"path": "README.md"})
        );
        assert!(message["tool_calls"][0].get("id").is_none());
    }

    #[test]
    fn ollama_tool_message_uses_tool_name_and_string_content() {
        let message = ollama_tool_message(&ExecutedPartnerToolCall {
            call: PartnerToolCall {
                call_id: "call-1".into(),
                native_name: "project.git.status".into(),
                tool_id: "project.git.status".into(),
                arguments_json: json!({}),
            },
            result: crate::dynamic_tools::ToolResult {
                tool_id: "project.git.status".into(),
                status: "ok".into(),
                output_json: json!({"status": "M README.md"}),
                capped_text: String::new(),
                output_hash: "hash".into(),
                truncated: false,
                estimated_tokens: 1,
                duration_ms: 1,
                safety_level: "readonly".into(),
                error_kind: None,
                compact: cortex_core::types::CompactToolResult::error(
                    "project.git.status",
                    "M README.md",
                ),
            },
        });

        assert_eq!(message["role"], json!("tool"));
        assert_eq!(message["tool_name"], json!("project.git.status"));
        let content: Value = serde_json::from_str(message["content"].as_str().unwrap()).unwrap();
        assert_eq!(content["tool_id"], json!("project.git.status"));
        assert_eq!(content["summary"], json!("M README.md"));
        assert_eq!(content["safety"]["raw_output_stored"], json!(false));
        assert!(message.get("tool_call_id").is_none());
        assert!(message.get("name").is_none());
    }

    #[test]
    fn partner_workflow_repo_summary_uses_compact_result() {
        let result = workflow_result_for_use_case("repo_summary", true, true, false);

        assert_eq!(result["compact_tools_used"], json!(true));
        assert!(result["compact_tool_results"].as_u64().unwrap() > 0);
        assert!(result["estimated_context_tokens"].as_u64().unwrap() > 0);
        assert_eq!(result["safety_status"], json!("safe_readonly"));
        assert!(
            result["compact_tool_summaries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["tool_id"] == json!("project.files.list"))
        );
    }

    #[test]
    fn partner_workflow_provider_report_uses_compact_provider_health() {
        let result = workflow_result_for_use_case("provider_report", true, true, false);

        assert!(
            result["compact_tool_summaries"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["tool_id"] == json!("cortex.provider.health")
                    && entry["kind"] == json!("provider_health"))
        );
        assert!(result["raw_tool_tokens_avoided"].as_u64().is_some());
    }

    #[test]
    fn partner_workflow_diff_triage_uses_compact_diff_summary() {
        let result = workflow_result_for_use_case("diff_triage", true, true, false);

        assert!(
            result["compact_tool_summaries"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |entry| entry["tool_id"] == json!("project.git.diff_summary")
                        && entry["kind"] == json!("git_diff_summary")
                )
        );
        assert_eq!(result["compact_tools_used"], json!(true));
    }

    #[test]
    fn partner_workflow_small_task_can_skip_tools() {
        let result = workflow_result_for_use_case("small_task", true, true, false);

        assert_eq!(result["compact_tools_used"], json!(false));
        assert_eq!(result["compact_tool_results"], json!(0));
        assert_eq!(result["fallback_used"], json!(true));
    }

    #[test]
    fn partner_workflow_json_has_no_secret_marker() {
        let result = workflow_result_for_use_case("repo_summary", true, true, false);
        let rendered = serde_json::to_string(&result).unwrap();

        assert!(!rendered.contains(SECRET_LITERAL));
    }
}
