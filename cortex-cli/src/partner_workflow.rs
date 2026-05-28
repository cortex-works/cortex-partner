use std::{fs, path::Path, sync::Arc, time::Instant};

use cortex_adapters::{
    gemini::GeminiAdapter, ollama::OllamaAdapter, openai_compat::OpenAICompatibleAdapter,
    registry::RegisteredAdapter,
};
use cortex_core::{
    registry::ProviderRegistry,
    types::{
        ContextBudget, ContextBudgetDecision, ContextPack, ContextPackItem, ModelConfig, ModelId,
        ModelRequest, ModelResponse, ModelUsage, ProviderConfig, ProviderId, ProviderKind,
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

const MAX_NATIVE_TOOL_TURNS: usize = 8;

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

#[derive(Debug, Clone, serde::Serialize)]
struct NativeToolCallReport {
    turn: usize,
    call_id: String,
    native_name: String,
    tool_id: String,
    status: String,
    summary: String,
    token_estimate: u64,
    duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_kind: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct NativeToolLoopReport {
    status: String,
    provider: String,
    model: String,
    turns: usize,
    max_turns: usize,
    total_duration_ms: u64,
    tool_result_tokens: u64,
    tool_calls: Vec<NativeToolCallReport>,
    final_answer: String,
    final_answer_preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    provider_usage: Option<ModelUsage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug)]
struct NativeToolLoopExecution {
    turns: usize,
    total_duration_ms: u64,
    tool_result_tokens: u64,
    tool_calls: Vec<NativeToolCallReport>,
    final_answer: String,
    provider_usage: Option<ModelUsage>,
    error: Option<String>,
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

fn add_usage_field(total: &mut Option<u64>, value: Option<u64>) {
    if let Some(value) = value {
        *total = Some(total.unwrap_or(0) + value);
    }
}

fn accumulate_model_usage(total: &mut Option<ModelUsage>, usage: Option<&ModelUsage>) {
    if let Some(usage) = usage {
        let aggregate = total.get_or_insert_with(ModelUsage::default);
        add_usage_field(&mut aggregate.prompt_tokens, usage.prompt_tokens);
        add_usage_field(&mut aggregate.completion_tokens, usage.completion_tokens);
        add_usage_field(&mut aggregate.total_tokens, usage.total_tokens);
    }
}

fn build_tool_call_report(turn: usize, executed: &ExecutedPartnerToolCall) -> NativeToolCallReport {
    NativeToolCallReport {
        turn,
        call_id: executed.call.call_id.clone(),
        native_name: executed.call.native_name.clone(),
        tool_id: executed.call.tool_id.clone(),
        status: executed.result.status.clone(),
        summary: executed.result.compact.summary.clone(),
        token_estimate: executed.result.compact.token_estimate,
        duration_ms: executed.result.duration_ms,
        error_kind: executed.result.error_kind.clone(),
    }
}

fn finalize_native_tool_loop_report(
    provider: &str,
    model: &str,
    execution: NativeToolLoopExecution,
) -> NativeToolLoopReport {
    NativeToolLoopReport {
        status: if execution.error.is_some() {
            "error".to_string()
        } else {
            "success".to_string()
        },
        provider: provider.to_string(),
        model: model.to_string(),
        turns: execution.turns,
        max_turns: MAX_NATIVE_TOOL_TURNS,
        total_duration_ms: execution.total_duration_ms,
        tool_result_tokens: execution.tool_result_tokens,
        tool_calls: execution.tool_calls,
        final_answer_preview: if execution.final_answer.is_empty() {
            "no final answer captured".to_string()
        } else {
            cap_text(&execution.final_answer, 300)
        },
        final_answer: execution.final_answer,
        provider_usage: execution.provider_usage,
        error: execution.error,
    }
}

fn print_native_tool_loop_report(report: &NativeToolLoopReport, json: bool) -> anyhow::Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(report)?);
        return Ok(());
    }

    println!("=== Native Tool Loop ===");
    println!("  provider: {}", report.provider);
    println!("  model: {}", report.model);

    for turn in 1..=report.turns {
        let turn_calls: Vec<&NativeToolCallReport> = report
            .tool_calls
            .iter()
            .filter(|call| call.turn == turn)
            .collect();
        if turn_calls.is_empty() {
            continue;
        }

        println!("  turn {} requested {} tool calls", turn, turn_calls.len());
        for call in turn_calls {
            println!("  tool_call: {}", call.tool_id);
            println!("  result: {}", cap_text(&call.summary, 140));
        }
    }

    if !report.final_answer.is_empty() {
        println!("  final_answer: {}", report.final_answer_preview);
    }
    println!("  turns: {}", report.turns);
    println!("  total_duration: {}ms", report.total_duration_ms);
    println!("  tool_result_tokens: {}", report.tool_result_tokens);
    if let Some(usage) = &report.provider_usage {
        println!(
            "  provider_usage: prompt={} completion={} total={}",
            usage.prompt_tokens.unwrap_or(0),
            usage.completion_tokens.unwrap_or(0),
            usage.total_tokens.unwrap_or(0)
        );
    }
    if let Some(error) = &report.error {
        println!("  error: {}", error);
    }
    Ok(())
}

fn task_mentions_project_paths(text: &str) -> bool {
    text.split(|char: char| {
        char.is_whitespace() || matches!(char, ',' | ':' | ';' | '(' | ')' | '"' | '\'')
    })
    .any(|token| {
        token.contains('/')
            || token.ends_with(".md")
            || token.ends_with(".json")
            || token.ends_with(".rs")
            || token.ends_with(".toml")
    })
}

fn concise_rewrite_instruction() -> &'static str {
    "Rewrite your last answer as exactly one concise paragraph that directly answers only the requested facts. Do not add headings, tables, bullet lists, disclaimers, recommendations, or follow-up questions."
}

fn needs_concise_rewrite(prompt: &str, answer: &str) -> bool {
    let prompt = prompt.to_ascii_lowercase();
    let answer = answer.trim();
    if answer.is_empty() || !prompt.contains("one concise paragraph") {
        return false;
    }

    answer.len() > 450
        || answer.contains('\n')
        || answer.contains('|')
        || answer.contains("##")
        || answer.contains("Would you like")
}

fn maybe_rewrite_final_answer_with_messages(
    adapter: RegisteredAdapter,
    prompt: &str,
    messages: &[Value],
    response: &ModelResponse,
) -> anyhow::Result<(ModelResponse, bool)> {
    if !needs_concise_rewrite(prompt, &response.text) {
        return Ok((response.clone(), false));
    }

    let mut rewrite_messages = messages.to_vec();
    rewrite_messages.push(json!({"role": "assistant", "content": response.text.clone()}));
    rewrite_messages.push(json!({"role": "user", "content": concise_rewrite_instruction()}));
    let rewritten = complete_with_adapter(
        adapter,
        ModelRequest {
            user: prompt.to_string(),
            max_output_tokens: Some(192),
            tool_schemas: None,
            metadata: Some(json!({"messages": rewrite_messages})),
            ..Default::default()
        },
    )?;

    Ok((rewritten, true))
}

fn maybe_rewrite_final_answer_with_contents(
    adapter: RegisteredAdapter,
    prompt: &str,
    contents: &[Value],
    response: &ModelResponse,
) -> anyhow::Result<(ModelResponse, bool)> {
    if !needs_concise_rewrite(prompt, &response.text) {
        return Ok((response.clone(), false));
    }

    let mut rewrite_contents = contents.to_vec();
    rewrite_contents.push(json!({
        "role": "model",
        "parts": [{"text": response.text.clone()}],
    }));
    rewrite_contents.push(json!({
        "role": "user",
        "parts": [{"text": concise_rewrite_instruction()}],
    }));
    let rewritten = complete_with_adapter(
        adapter,
        ModelRequest {
            user: prompt.to_string(),
            max_output_tokens: Some(192),
            tool_schemas: None,
            metadata: Some(json!({"contents": rewrite_contents})),
            ..Default::default()
        },
    )?;

    Ok((rewritten, true))
}

fn partner_prompt(text: &str) -> String {
    format!(
        "Use the available read-only tools when they reduce uncertainty. If the task already names exact project files or directories, inspect those exact paths in the order given before broader exploration. Read named files directly; only list a named directory when you need its children. When several paths are named, treat later paths as fallback evidence and only open them if earlier paths are insufficient or conflicting. If a path may be a directory and was not named explicitly, list it before reading files. Prefer README, requirements, and generated report files before large raw datasets when they can answer the task faster. Once you have enough evidence, stop calling tools and answer directly. Follow the output shape requested by the task exactly. If the task asks for one concise paragraph, return one concise paragraph only with the requested facts and no tables, headings, recommendations, or extra analysis.{} Task: {}",
        if task_mentions_project_paths(text) {
            " The task already contains project paths, so avoid rediscovering them from parent directories first."
        } else {
            ""
        },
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
) -> anyhow::Result<NativeToolLoopExecution> {
    let start = Instant::now();
    let mut messages = vec![json!({"role": "user", "content": prompt})];
    let mut total_tool_tokens = 0u64;
    let mut provider_usage = None;
    let mut tool_reports = Vec::new();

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
        accumulate_model_usage(&mut provider_usage, response.usage.as_ref());
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            let (final_response, rewritten) = maybe_rewrite_final_answer_with_messages(
                adapter.clone(),
                prompt,
                &messages,
                &response,
            )?;
            if rewritten {
                accumulate_model_usage(&mut provider_usage, final_response.usage.as_ref());
            }
            return Ok(NativeToolLoopExecution {
                turns: turn + 1 + usize::from(rewritten),
                total_duration_ms: start.elapsed().as_millis() as u64,
                tool_result_tokens: total_tool_tokens,
                tool_calls: tool_reports,
                final_answer: final_response.text,
                provider_usage,
                error: None,
            });
        }

        let executed_calls = execute_partner_tool_calls(&tool_calls);
        messages.push(openai_assistant_message(&response.text, &tool_calls));

        for executed in &executed_calls {
            total_tool_tokens += executed.result.compact.token_estimate;
            tool_reports.push(build_tool_call_report(turn + 1, executed));
            messages.push(json!({
                "role": "tool",
                "tool_call_id": executed.call.call_id,
                "name": executed.call.native_name,
                "content": serde_json::to_string(&executed.result.compact)?,
            }));
        }
    }

    Ok(NativeToolLoopExecution {
        turns: MAX_NATIVE_TOOL_TURNS,
        total_duration_ms: start.elapsed().as_millis() as u64,
        tool_result_tokens: total_tool_tokens,
        tool_calls: tool_reports,
        final_answer: String::new(),
        provider_usage,
        error: Some(format!(
            "native tool loop exceeded {} turns without a final answer",
            MAX_NATIVE_TOOL_TURNS
        )),
    })
}

fn run_ollama_native_tool_loop(
    adapter: RegisteredAdapter,
    tool_schema: Value,
    prompt: &str,
) -> anyhow::Result<NativeToolLoopExecution> {
    let start = Instant::now();
    let mut messages = vec![json!({"role": "user", "content": prompt})];
    let mut total_tool_tokens = 0u64;
    let mut provider_usage = None;
    let mut tool_reports = Vec::new();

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
        accumulate_model_usage(&mut provider_usage, response.usage.as_ref());
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            let (final_response, rewritten) = maybe_rewrite_final_answer_with_messages(
                adapter.clone(),
                prompt,
                &messages,
                &response,
            )?;
            if rewritten {
                accumulate_model_usage(&mut provider_usage, final_response.usage.as_ref());
            }
            return Ok(NativeToolLoopExecution {
                turns: turn + 1 + usize::from(rewritten),
                total_duration_ms: start.elapsed().as_millis() as u64,
                tool_result_tokens: total_tool_tokens,
                tool_calls: tool_reports,
                final_answer: final_response.text,
                provider_usage,
                error: None,
            });
        }

        let executed_calls = execute_partner_tool_calls(&tool_calls);
        messages.push(ollama_assistant_message(&response.text, &tool_calls));

        for executed in &executed_calls {
            total_tool_tokens += executed.result.compact.token_estimate;
            tool_reports.push(build_tool_call_report(turn + 1, executed));
            messages.push(ollama_tool_message(executed));
        }
    }

    Ok(NativeToolLoopExecution {
        turns: MAX_NATIVE_TOOL_TURNS,
        total_duration_ms: start.elapsed().as_millis() as u64,
        tool_result_tokens: total_tool_tokens,
        tool_calls: tool_reports,
        final_answer: String::new(),
        provider_usage,
        error: Some(format!(
            "native tool loop exceeded {} turns without a final answer",
            MAX_NATIVE_TOOL_TURNS
        )),
    })
}

fn run_gemini_native_tool_loop(
    adapter: RegisteredAdapter,
    tool_schema: Value,
    prompt: &str,
) -> anyhow::Result<NativeToolLoopExecution> {
    let start = Instant::now();
    let mut contents = vec![json!({
        "role": "user",
        "parts": [{"text": prompt}],
    })];
    let mut total_tool_tokens = 0u64;
    let mut provider_usage = None;
    let mut tool_reports = Vec::new();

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
        accumulate_model_usage(&mut provider_usage, response.usage.as_ref());
        let tool_calls = response
            .tool_calls
            .as_ref()
            .map(parse_partner_tool_calls)
            .unwrap_or_default();

        if tool_calls.is_empty() {
            let (final_response, rewritten) = maybe_rewrite_final_answer_with_contents(
                adapter.clone(),
                prompt,
                &contents,
                &response,
            )?;
            if rewritten {
                accumulate_model_usage(&mut provider_usage, final_response.usage.as_ref());
            }
            return Ok(NativeToolLoopExecution {
                turns: turn + 1 + usize::from(rewritten),
                total_duration_ms: start.elapsed().as_millis() as u64,
                tool_result_tokens: total_tool_tokens,
                tool_calls: tool_reports,
                final_answer: final_response.text,
                provider_usage,
                error: None,
            });
        }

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
            tool_reports.push(build_tool_call_report(turn + 1, executed));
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

    Ok(NativeToolLoopExecution {
        turns: MAX_NATIVE_TOOL_TURNS,
        total_duration_ms: start.elapsed().as_millis() as u64,
        tool_result_tokens: total_tool_tokens,
        tool_calls: tool_reports,
        final_answer: String::new(),
        provider_usage,
        error: Some(format!(
            "native tool loop exceeded {} turns without a final answer",
            MAX_NATIVE_TOOL_TURNS
        )),
    })
}

fn run_provider_native_tools(
    text: &str,
    provider: &str,
    model: &str,
    json: bool,
) -> anyhow::Result<()> {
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

    let prompt = partner_prompt(text);
    let execution = match provider_config.kind {
        ProviderKind::Gemini => run_gemini_native_tool_loop(adapter, tool_schema, &prompt),
        ProviderKind::OpenAiCompatible => {
            run_openai_native_tool_loop(adapter, tool_schema, &prompt)
        }
        ProviderKind::LocalOllama => run_ollama_native_tool_loop(adapter, tool_schema, &prompt),
        _ => anyhow::bail!(
            "provider kind {:?} is not supported for native tools",
            provider_config.kind
        ),
    }?;

    let report =
        finalize_native_tool_loop_report(display_provider, &model_config.model_id.0, execution);
    print_native_tool_loop_report(&report, json)?;
    if let Some(error) = &report.error {
        anyhow::bail!(error.clone());
    }
    Ok(())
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

fn canonical_workflow_id(workflow: &str) -> String {
    match workflow {
        "provider_report" | "provider_selection" => "provider_health_report".to_string(),
        "issue_report" | "coding_help_readonly" => "bug_investigation_readonly".to_string(),
        "acceptance_summary" | "local_data" => "release_readiness_check".to_string(),
        "small_task" | "quick_answer" | "simple_answer" => "small_task".to_string(),
        other if PARTNER_USE_CASES.contains(&other) => other.to_string(),
        _ => "repo_summary".to_string(),
    }
}

fn workflow_size(workflow: &str) -> &'static str {
    match canonical_workflow_id(workflow).as_str() {
        "repo_summary"
        | "diff_triage"
        | "release_readiness_check"
        | "docs_consistency_check"
        | "dependency_surface_review"
        | "mcp_tool_audit" => "large",
        "bug_investigation_readonly" | "failing_test_triage" | "code_search_and_explain" => {
            "medium"
        }
        "provider_health_report" => "medium",
        "small_task" => "small",
        _ => "medium",
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PartnerPlannerGuardrails {
    pub max_input_tokens: Option<u64>,
    pub reserved_output_tokens: Option<u64>,
    pub tool_context_budget: Option<u64>,
    pub max_context_items: Option<u64>,
    pub max_preview_lines: Option<u64>,
}

#[derive(Debug, Clone)]
struct ResolvedPartnerPlannerGuardrails {
    budget: ContextBudget,
    max_context_items: usize,
    max_preview_lines: usize,
}

impl PartnerPlannerGuardrails {
    pub(crate) fn is_active(&self) -> bool {
        self.max_input_tokens.is_some()
            || self.reserved_output_tokens.is_some()
            || self.tool_context_budget.is_some()
            || self.max_context_items.is_some()
            || self.max_preview_lines.is_some()
    }

    fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(value) = self.max_input_tokens {
            parts.push(format!("max_input_tokens={value}"));
        }
        if let Some(value) = self.reserved_output_tokens {
            parts.push(format!("reserved_output_tokens={value}"));
        }
        if let Some(value) = self.tool_context_budget {
            parts.push(format!("tool_context_budget={value}"));
        }
        if let Some(value) = self.max_context_items {
            parts.push(format!("max_context_items={value}"));
        }
        if let Some(value) = self.max_preview_lines {
            parts.push(format!("max_preview_lines={value}"));
        }
        if parts.is_empty() {
            "workflow defaults".into()
        } else {
            parts.join(", ")
        }
    }
}

fn default_budget_for_workflow(workflow: &str, max_input_tokens: Option<u64>) -> ContextBudget {
    let budget = match workflow_size(workflow) {
        "small" => ContextBudget::small(),
        "large" => ContextBudget::large(),
        _ => ContextBudget::medium(),
    };
    max_input_tokens
        .map(|tokens| budget.clone().with_max_input_tokens(tokens))
        .unwrap_or(budget)
}

fn resolve_partner_planner_guardrails(
    workflow: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> ResolvedPartnerPlannerGuardrails {
    let mut budget = default_budget_for_workflow(
        workflow,
        guardrails.and_then(|value| value.max_input_tokens),
    );

    if let Some(reserved_output_tokens) = guardrails.and_then(|value| value.reserved_output_tokens)
    {
        let max_reserved = budget.max_input_tokens.saturating_sub(100).max(50);
        budget.reserved_output_tokens = reserved_output_tokens.min(max_reserved).max(50);
    }

    let available_tool_budget = budget
        .max_input_tokens
        .saturating_sub(budget.reserved_output_tokens)
        .max(100);
    budget.tool_context_budget = guardrails
        .and_then(|value| value.tool_context_budget)
        .map(|value| value.min(available_tool_budget).max(100))
        .unwrap_or_else(|| {
            budget
                .tool_context_budget
                .min(available_tool_budget)
                .max(100)
        });

    ResolvedPartnerPlannerGuardrails {
        budget,
        max_context_items: guardrails
            .and_then(|value| value.max_context_items)
            .map(|value| value.min(8) as usize)
            .unwrap_or(5),
        max_preview_lines: guardrails
            .and_then(|value| value.max_preview_lines)
            .map(|value| value.min(8) as usize)
            .unwrap_or(3),
    }
}

fn task_text_for_use_case(use_case: &str) -> &'static str {
    match canonical_workflow_id(use_case).as_str() {
        "repo_summary" => "Summarize the current repository status",
        "diff_triage" => "Review recent git changes and summarize",
        "bug_investigation_readonly" => {
            "Investigate a suspected bug using read-only project context"
        }
        "failing_test_triage" => "Triage failing tests without running arbitrary commands",
        "code_search_and_explain" => "Search code and explain relevant matches",
        "provider_health_report" => "Show provider health and recommendations",
        "release_readiness_check" => "Summarize release readiness evidence",
        "docs_consistency_check" => "Check docs for consistency with current workflow behavior",
        "dependency_surface_review" => "Review dependency and package surface",
        "mcp_tool_audit" => "Audit exposed MCP dynamic tools and compact outputs",
        "backlog_todo_scan" => "Scan backlog markers and summarize actionable TODO hotspots",
        "single_file_write_preview" => {
            "Prepare a bounded single-file dry-run write preview without mutating the repository"
        }
        "fixture_write_drill" => {
            "Drill a fixture-only write apply and rollback flow outside the repository root"
        }
        "small_task" => "Answer a small task without extra project context",
        _ => "Summarize project status",
    }
}

fn should_skip_tools_for_use_case(use_case: &str) -> bool {
    canonical_workflow_id(use_case) == "small_task"
}

fn args_for_compact_tool(
    tool_id: &str,
    use_case: Option<&str>,
    text: &str,
    prior_results: &[crate::dynamic_tools::ToolResult],
) -> Value {
    let workflow = use_case
        .map(canonical_workflow_id)
        .unwrap_or_else(|| "repo_summary".to_string());
    match tool_id {
        "project.files.read" => {
            let path = match workflow.as_str() {
                "release_readiness_check" => "docs/install.md",
                "docs_consistency_check" => "docs/configuration.md",
                "dependency_surface_review" => "Cargo.toml",
                "mcp_tool_audit" => "cortex-mcp/src/handlers.rs",
                "bug_investigation_readonly" | "code_search_and_explain" => {
                    "cortex-cli/src/partner_workflow.rs"
                }
                "failing_test_triage" => "scripts/partner-workflow-proof.sh",
                _ => "README.md",
            };
            json!({ "path": path })
        }
        "project.search_text" => {
            let query = match workflow.as_str() {
                "bug_investigation_readonly" => "TODO",
                "failing_test_triage" => "fail",
                "code_search_and_explain" => "compact",
                "release_readiness_check" => "PASS",
                "docs_consistency_check" => "normal mode",
                "dependency_surface_review" => "workspace",
                "mcp_tool_audit" => "tools/call",
                _ if text.to_lowercase().contains("provider") => "provider",
                _ => "cortex",
            };
            json!({ "query": query })
        }
        "project.todo.scan" => json!({}),
        "project.files.write_plan" => match workflow.as_str() {
            "fixture_write_drill" => json!({
                "path": "partner-fixture-drill.txt",
                "kind": "create",
                "summary": "fixture-only partner write drill",
                "proposed_text": "partner fixture drill\n\nThis file exists only in dry-run planning and temp fixtures.\n",
                "max_preview_lines": 24,
            }),
            _ => json!({
                "path": "partner-write-preview.txt",
                "kind": "create",
                "summary": "partner single-file write preview",
                "proposed_text": "partner write preview\n\nThis file is proposed only in the dry-run plan.\n",
                "max_preview_lines": 24,
            }),
        },
        "project.files.fixture_apply" => prior_results
            .iter()
            .rev()
            .find(|result| result.tool_id == "project.files.write_plan")
            .and_then(|result| result.compact.machine_data.get("plan"))
            .cloned()
            .map(|plan| json!({ "plan": plan }))
            .unwrap_or_else(|| json!({})),
        "project.files.fixture_rollback" => prior_results
            .iter()
            .rev()
            .find(|result| result.tool_id == "project.files.fixture_apply")
            .and_then(|result| result.compact.machine_data.get("execution"))
            .cloned()
            .map(|execution| json!({ "execution": execution }))
            .unwrap_or_else(|| json!({})),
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
    let mut results = Vec::new();
    for tool_id in tools.iter().take(5) {
        let args = args_for_compact_tool(tool_id, use_case, text, &results);
        results.push(execute_compact_tool(tool_id, &args));
    }
    results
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
            let raw_estimate = result
                .compact
                .byte_count
                .div_ceil(4)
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
        "fixture_mutation_only"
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
        "{} used {} compact tool results: {}",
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
    let workflow_id = canonical_workflow_id(use_case);
    let text = task_text_for_use_case(&workflow_id);
    let skip_tools = should_skip_tools_for_use_case(&workflow_id) || (!mock_tools && !compact);
    let selected_tools: Vec<String> = if skip_tools {
        Vec::new()
    } else {
        enabled_selected_tools_for_use_case(&workflow_id)
    };
    let results = execute_compact_tools(&selected_tools, text, Some(&workflow_id));
    let compact_tokens = compact_context_tokens(&results);
    let estimated_context_tokens = estimate_text_tokens(text).saturating_add(compact_tokens);
    let avoided = raw_tool_tokens_avoided(&results);
    let compact_tool_summaries: Vec<Value> = results
        .iter()
        .map(|result| compact_tool_summary_value(result, verbose_tools))
        .collect();
    let compact_context_pack = context_pack_for_workflow(&workflow_id, None);
    let budget_decision = compact_context_pack.decision.clone();

    json!({
        "use_case": workflow_id,
        "status": if skip_tools { "skipped_tools" } else { "mock_executed" },
        "tools_selected": selected_tools,
        "tools_executed": results.len(),
        "compact_tools_used": !results.is_empty(),
        "compact_tool_results": results.len(),
        "compact_tool_summaries": compact_tool_summaries,
        "estimated_context_tokens": estimated_context_tokens,
        "raw_tool_tokens_avoided": avoided,
        "compact_context_pack": &compact_context_pack,
        "budget_decision": &budget_decision,
        "context_items_count": compact_context_pack.items.len(),
        "omitted_items_count": compact_context_pack.decision.omitted_count,
        "raw_context_avoided_tokens": compact_context_pack.raw_context_avoided_tokens,
        "compact_context_tokens": compact_context_pack.compact_context_tokens,
        "final_prompt_estimate_tokens": compact_context_pack.final_prompt_estimate_tokens,
        "savings_estimate_percent": compact_context_pack.savings_estimate_percent,
        "workflow_ready_for_model": compact_context_pack.workflow_ready_for_model,
        "final_summary": final_summary_for_workflow(&workflow_id, &results),
        "safety_status": workflow_safety_status(&results),
        "fallback_used": skip_tools,
    })
}

fn workflow_mode(workflow: &str) -> &'static str {
    if should_skip_tools_for_use_case(workflow)
        || enabled_selected_tools_for_use_case(workflow).is_empty()
    {
        "no_tools"
    } else if workflow_size(workflow) == "large" {
        "hybrid"
    } else {
        "auto"
    }
}

fn workflow_task_classification(workflow: &str) -> String {
    match canonical_workflow_id(workflow).as_str() {
        "repo_summary" => "repo_context".into(),
        "diff_triage" => "change_review".into(),
        "bug_investigation_readonly" => "bug_investigation_readonly".into(),
        "failing_test_triage" => "test_failure_triage_readonly".into(),
        "code_search_and_explain" => "code_search_explanation".into(),
        "provider_health_report" => "provider_health".into(),
        "release_readiness_check" => "release_readiness_readonly".into(),
        "docs_consistency_check" => "documentation_consistency".into(),
        "dependency_surface_review" => "dependency_surface".into(),
        "mcp_tool_audit" => "mcp_tool_audit".into(),
        "backlog_todo_scan" => "backlog_processing".into(),
        "single_file_write_preview" => "single_file_write_preview".into(),
        "fixture_write_drill" => "fixture_write_drill".into(),
        _ => "safe_fallback".into(),
    }
}

fn workflow_next_actions(workflow: &str) -> Vec<String> {
    match canonical_workflow_id(workflow).as_str() {
        "repo_summary" => vec![
            "read compact git status".into(),
            "list top-level files".into(),
            "summarize repo shape without raw dumps".into(),
        ],
        "diff_triage" => vec![
            "read compact git status".into(),
            "read compact diff summary".into(),
            "triage changed areas".into(),
        ],
        "failing_test_triage" => vec![
            "search for failure markers".into(),
            "read proof or test docs preview".into(),
            "suggest targeted tests only".into(),
        ],
        "provider_health_report" => vec![
            "read compact provider metadata".into(),
            "reject unhealthy tool providers".into(),
        ],
        "backlog_todo_scan" => vec![
            "scan backlog markers".into(),
            "group TODO hotspots".into(),
            "suggest bounded cleanup follow-ups".into(),
        ],
        "single_file_write_preview" => vec![
            "build dry-run write plan".into(),
            "review bounded diff preview".into(),
            "stop before repo mutation".into(),
        ],
        "fixture_write_drill" => vec![
            "build dry-run write plan".into(),
            "apply only inside temp fixture root".into(),
            "rollback fixture result".into(),
        ],
        _ => vec![
            "select read-only tools".into(),
            "build compact context pack".into(),
            "answer from summaries and resource refs".into(),
        ],
    }
}

pub(crate) fn workflow_plan_value_with_guardrails(
    text: Option<&str>,
    workflow: Option<&str>,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> Value {
    let workflow_id = workflow
        .map(canonical_workflow_id)
        .unwrap_or_else(|| canonical_workflow_id(classify_use_case(text.unwrap_or(""))));
    let task_text = text.unwrap_or_else(|| task_text_for_use_case(&workflow_id));
    let selected_tools: Vec<String> = enabled_selected_tools_for_use_case(&workflow_id);
    let all_tools: Vec<String> = crate::dynamic_tools::supported_tool_ids();
    let skipped_tools: Vec<String> = all_tools
        .into_iter()
        .filter(|tool| !selected_tools.iter().any(|selected| selected == tool))
        .collect();
    let resolved = resolve_partner_planner_guardrails(&workflow_id, guardrails);
    let budget = resolved.budget;
    let route = route_value_for_workflow_with_guardrails(&workflow_id, guardrails);
    let estimated_input_tokens = estimate_text_tokens(task_text)
        .saturating_add(selected_tools.len() as u64 * 160)
        .min(budget.max_input_tokens);
    let expected_savings_tokens = match workflow_size(&workflow_id) {
        "large" => 1_200 + selected_tools.len() as u64 * 250,
        "medium" => 500 + selected_tools.len() as u64 * 160,
        _ => selected_tools.len() as u64 * 120,
    };
    let mut safety_notes = vec![
        "read-only tools only".to_string(),
        "no arbitrary shell".to_string(),
        ".env and key material denied".to_string(),
        "compact previews only".to_string(),
    ];
    if let Some(active_guardrails) = guardrails.filter(|value| value.is_active()) {
        safety_notes.push(format!(
            "guardrails active: {}",
            active_guardrails.summary()
        ));
    }

    json!({
        "workflow_id": workflow_id,
        "task_classification": workflow_task_classification(&workflow_id),
        "mode": workflow_mode(&workflow_id),
        "selected_tools": selected_tools,
        "skipped_tools": skipped_tools,
        "provider_recommendation": route["selected_provider"].clone(),
        "model_recommendation": route["selected_model"].clone(),
        "context_budget_tokens": budget.tool_context_budget,
        "estimated_input_tokens": estimated_input_tokens,
        "expected_savings_tokens": expected_savings_tokens,
        "safety_notes": safety_notes,
        "reason": format!(
            "{} mapped to {} with {} selected read-only tools",
            workflow_task_classification(&workflow_id),
            workflow_mode(&workflow_id),
            selected_tools.len()
        ),
        "next_actions": workflow_next_actions(&workflow_id),
    })
}

pub(crate) fn workflow_plan_value(text: Option<&str>, workflow: Option<&str>) -> Value {
    workflow_plan_value_with_guardrails(text, workflow, None)
}

fn compact_raw_token_estimate(result: &cortex_core::types::CompactToolResult) -> u64 {
    result
        .byte_count
        .div_ceil(4)
        .max(result.token_estimate)
        .saturating_add(result.omitted_count.saturating_mul(6))
}

fn context_item_from_result(
    result: &crate::dynamic_tools::ToolResult,
    priority: u8,
    remaining_tokens: u64,
    max_preview_lines: usize,
) -> Option<ContextPackItem> {
    let compact = &result.compact;
    let mut preview_lines = Vec::new();
    let mut token_estimate = estimate_text_tokens(&compact.summary).saturating_add(12);
    if remaining_tokens < token_estimate {
        return None;
    }

    for line in compact.preview_lines.iter().take(max_preview_lines) {
        let line_tokens = estimate_text_tokens(line).saturating_add(2);
        if token_estimate.saturating_add(line_tokens) > remaining_tokens
            || token_estimate.saturating_add(line_tokens) > 320
        {
            break;
        }
        preview_lines.push(line.clone());
        token_estimate = token_estimate.saturating_add(line_tokens);
    }

    let raw_estimate = compact_raw_token_estimate(compact);
    Some(ContextPackItem {
        item_id: format!("{}:{}", priority, compact.tool_id),
        tool_id: compact.tool_id.clone(),
        kind: compact.kind,
        priority,
        summary: compact.summary.clone(),
        preview_lines,
        token_estimate,
        raw_tokens_avoided: raw_estimate.saturating_sub(token_estimate),
        omitted_tokens: compact.token_estimate.saturating_sub(token_estimate),
        resource_ref: compact.resource_ref.clone(),
        resource_uri: compact.resource_uri.clone(),
    })
}

pub(crate) fn context_pack_for_workflow(
    workflow: &str,
    max_input_tokens: Option<u64>,
) -> ContextPack {
    let guardrails = max_input_tokens.map(|value| PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..PartnerPlannerGuardrails::default()
    });
    context_pack_for_workflow_with_guardrails(workflow, guardrails.as_ref())
}

pub(crate) fn context_pack_for_workflow_with_guardrails(
    workflow: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> ContextPack {
    let workflow_id = canonical_workflow_id(workflow);
    let resolved = resolve_partner_planner_guardrails(&workflow_id, guardrails);
    let budget = resolved.budget;
    let task_text = task_text_for_use_case(&workflow_id);
    let selected_tools: Vec<String> = if should_skip_tools_for_use_case(&workflow_id) {
        Vec::new()
    } else {
        enabled_selected_tools_for_use_case(&workflow_id)
    };
    let results = execute_compact_tools(&selected_tools, task_text, Some(&workflow_id));

    let mut used_tokens = 0u64;
    let mut omitted_tokens = 0u64;
    let mut selected_items = Vec::new();
    let mut omitted_items = Vec::new();
    let mut items = Vec::new();
    let mut raw_total = 0u64;

    for (index, result) in results.iter().enumerate() {
        let raw_estimate = compact_raw_token_estimate(&result.compact);
        raw_total = raw_total.saturating_add(raw_estimate);
        let remaining = budget.tool_context_budget.saturating_sub(used_tokens);
        let item_id = format!("{}:{}", index + 1, result.compact.tool_id);
        if index >= resolved.max_context_items {
            omitted_tokens = omitted_tokens.saturating_add(result.compact.token_estimate);
            omitted_items.push(item_id);
            continue;
        }
        if let Some(item) = context_item_from_result(
            result,
            (index + 1) as u8,
            remaining,
            resolved.max_preview_lines,
        ) {
            used_tokens = used_tokens.saturating_add(item.token_estimate);
            omitted_tokens = omitted_tokens.saturating_add(item.omitted_tokens);
            selected_items.push(item.item_id.clone());
            items.push(item);
        } else {
            omitted_tokens = omitted_tokens.saturating_add(result.compact.token_estimate);
            omitted_items.push(item_id);
        }
    }

    let final_prompt_estimate_tokens = estimate_text_tokens(task_text)
        .saturating_add(used_tokens)
        .saturating_add(80);
    let raw_context_avoided_tokens = raw_total.saturating_sub(used_tokens);
    let savings_estimate_percent = if raw_total == 0 {
        0.0
    } else {
        (raw_context_avoided_tokens as f64 / raw_total as f64) * 100.0
    };
    let compression_ratio = if raw_total == 0 {
        1.0
    } else {
        used_tokens as f64 / raw_total as f64
    };

    let decision = ContextBudgetDecision {
        max_input_tokens: budget.max_input_tokens,
        reserved_output_tokens: budget.reserved_output_tokens,
        tool_context_budget: budget.tool_context_budget,
        used_tokens,
        omitted_tokens,
        selected_items,
        omitted_items: omitted_items.clone(),
        omitted_count: omitted_items.len() as u64,
        compression_ratio,
        reason: if omitted_items.is_empty() {
            "selected summaries and capped previews within budget".into()
        } else {
            "omitted lower-priority tool context to stay within budget".into()
        },
    };
    let workflow_ready_for_model = final_prompt_estimate_tokens <= budget.max_input_tokens;

    ContextPack {
        workflow_id,
        budget,
        decision,
        items,
        safety_status: workflow_safety_status(&results).to_string(),
        raw_context_avoided_tokens,
        compact_context_tokens: used_tokens,
        final_prompt_estimate_tokens,
        savings_estimate_percent,
        workflow_ready_for_model,
    }
}

pub(crate) fn context_budget_value(workflow: &str, max_input_tokens: Option<u64>) -> Value {
    let guardrails = max_input_tokens.map(|value| PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..PartnerPlannerGuardrails::default()
    });
    context_budget_value_with_guardrails(workflow, guardrails.as_ref())
}

pub(crate) fn context_budget_value_with_guardrails(
    workflow: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> Value {
    let pack = context_pack_for_workflow_with_guardrails(workflow, guardrails);
    json!({
        "workflow_id": &pack.workflow_id,
        "context_budget": &pack.budget,
        "budget_decision": &pack.decision,
        "compact_context_pack": &pack,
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
    json: bool,
) -> anyhow::Result<()> {
    if native_tools {
        return run_provider_native_tools(text, provider, model, json);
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

pub fn classify_use_case(text: &str) -> &str {
    let lower = text.to_lowercase();
    if lower.contains("fixture")
        || lower.contains("rollback drill")
        || lower.contains("sandbox write")
    {
        "fixture_write_drill"
    } else if lower.contains("write plan")
        || lower.contains("edit file")
        || lower.contains("update file")
        || lower.contains("create file")
        || lower.contains("patch file")
        || lower.contains("draft change")
    {
        "single_file_write_preview"
    } else if lower.contains("todo") || lower.contains("backlog") || lower.contains("fixme") {
        "backlog_todo_scan"
    } else if lower.contains("failing test")
        || lower.contains("test failure")
        || lower.contains("failed test")
    {
        "failing_test_triage"
    } else if lower.contains("diff")
        || lower.contains("change")
        || lower.contains("triage")
        || lower.contains("review")
    {
        "diff_triage"
    } else if lower.contains("bug") || lower.contains("investigate") || lower.contains("issue") {
        "bug_investigation_readonly"
    } else if lower.contains("search") || lower.contains("explain") || lower.contains("where is") {
        "code_search_and_explain"
    } else if lower.contains("provider") || lower.contains("health") || lower.contains("recommend")
    {
        "provider_health_report"
    } else if lower.contains("release") || lower.contains("readiness") || lower.contains("proof") {
        "release_readiness_check"
    } else if lower.contains("docs") || lower.contains("documentation") {
        "docs_consistency_check"
    } else if lower.contains("dependency")
        || lower.contains("dependencies")
        || lower.contains("cargo")
    {
        "dependency_surface_review"
    } else if lower.contains("mcp") || lower.contains("tool audit") || lower.contains("tools/call")
    {
        "mcp_tool_audit"
    } else {
        "repo_summary"
    }
}

const PARTNER_PROVIDER_ORDER: [&str; 5] =
    ["ollama_local", "groq", "cerebras", "gemini", "openrouter"];
const PARTNER_USE_CASES: [&str; 13] = [
    "repo_summary",
    "diff_triage",
    "bug_investigation_readonly",
    "failing_test_triage",
    "code_search_and_explain",
    "provider_health_report",
    "release_readiness_check",
    "docs_consistency_check",
    "dependency_surface_review",
    "mcp_tool_audit",
    "backlog_todo_scan",
    "single_file_write_preview",
    "fixture_write_drill",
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
        ("openrouter", "google/gemini-2.5-flash-lite") => "current OpenRouter default, tool-capable".into(),
        ("openrouter", "meta-llama/llama-3.2-3b-instruct:free") => {
            "named free model currently lacks tool-use endpoints".into()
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
        crate::dynamic_tools::provider_native_supported_tool_ids().len() as u64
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
        return "tool call worked, but final answer was empty; keep as fallback only".into();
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
            "openrouter" => "shared-route fallback (healthy)".into(),
            _ => "healthy".into(),
        };
    }
    match provider_id {
        "ollama" => "best for local native tools".into(),
        "groq" => "fast cloud".into(),
        "cerebras" => "large free fallback".into(),
        "gemini" => "long-context free tier".into(),
        "openrouter" => "shared-route fallback only".into(),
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
        canonical_workflow_id(use_case).as_str(),
        "repo_summary"
            | "diff_triage"
            | "bug_investigation_readonly"
            | "failing_test_triage"
            | "code_search_and_explain"
            | "release_readiness_check"
            | "docs_consistency_check"
            | "dependency_surface_review"
            | "mcp_tool_audit"
            | "backlog_todo_scan"
            | "single_file_write_preview"
            | "fixture_write_drill"
    )
}

fn selected_tools_for_use_case(use_case: &str) -> Vec<&'static str> {
    match canonical_workflow_id(use_case).as_str() {
        "repo_summary" => vec![
            "project.git.status",
            "project.files.list",
            "project.search_text",
        ],
        "diff_triage" => vec!["project.git.status", "project.git.diff_summary"],
        "bug_investigation_readonly" => vec!["project.search_text", "project.files.read"],
        "failing_test_triage" => vec!["project.search_text", "project.files.read"],
        "code_search_and_explain" => vec!["project.search_text", "project.files.read"],
        "provider_health_report" => vec!["cortex.provider.health"],
        "release_readiness_check" => vec![
            "project.git.status",
            "project.files.read",
            "project.search_text",
        ],
        "docs_consistency_check" => vec!["project.search_text", "project.files.read"],
        "dependency_surface_review" => vec!["project.files.read", "project.search_text"],
        "mcp_tool_audit" => vec!["project.files.read", "project.search_text"],
        "backlog_todo_scan" => vec!["project.todo.scan"],
        "single_file_write_preview" => vec!["project.files.write_plan"],
        "fixture_write_drill" => vec![
            "project.files.write_plan",
            "project.files.fixture_apply",
            "project.files.fixture_rollback",
        ],
        "small_task" => Vec::new(),
        _ => vec!["project.git.status"],
    }
}

fn enabled_selected_tools_for_use_case(use_case: &str) -> Vec<String> {
    let enabled = crate::dynamic_tools::supported_tool_ids();
    selected_tools_for_use_case(use_case)
        .into_iter()
        .filter(|tool_id| enabled.iter().any(|enabled_id| enabled_id == tool_id))
        .map(str::to_string)
        .collect()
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
    let workflow = canonical_workflow_id(use_case);
    if report.provider_id == "groq" && workflow == "provider_health_report" {
        score += 5;
    }
    if report.provider_id == "gemini" && workflow == "docs_consistency_check" {
        score += 4;
    }

    score
}

fn route_rejection_reason(report: &PartnerModelReport) -> Option<String> {
    if report.model_id == "openrouter/free" {
        return Some("unstable free OpenRouter alias".into());
    }
    if !report.key_present && !report.local {
        return Some("missing API key".into());
    }
    match report.quality.as_str() {
        "unsupported_tools" => Some("unsupported tool calling".into()),
        "model_not_found" => Some("model not found".into()),
        "rate_limited" => Some("rate limited in latest evidence".into()),
        "auth_error" => Some("authentication failed".into()),
        "provider_error" => Some("provider error in latest evidence".into()),
        "timeout" => Some("latest proof timed out".into()),
        "denied_tool" => Some("provider denied native tool call".into()),
        _ => None,
    }
}

fn route_score(report: &PartnerModelReport, workflow: &str) -> i32 {
    let mut score = rank_report_for_use_case(report, workflow);
    if use_case_prefers_local(workflow) && report.local {
        score += 80;
    }
    if report.provider_id == "groq" {
        score += 20;
    }
    if report.model_id == "qwen3.5:4b" {
        score += 20;
    }
    if report.model_id == "openrouter/free" {
        score -= 100;
    }
    score
}

#[cfg(test)]
fn route_value_from_reports(
    workflow: &str,
    reports: &[PartnerModelReport],
    max_input_tokens: Option<u64>,
) -> Value {
    let guardrails = max_input_tokens.map(|value| PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..PartnerPlannerGuardrails::default()
    });
    route_value_from_reports_with_guardrails(workflow, reports, guardrails.as_ref())
}

fn route_value_from_reports_with_guardrails(
    workflow: &str,
    reports: &[PartnerModelReport],
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> Value {
    let workflow_id = canonical_workflow_id(workflow);
    let context_pack = context_pack_for_workflow_with_guardrails(&workflow_id, guardrails);
    let budget_decision =
        serde_json::to_value(&context_pack.decision).unwrap_or_else(|_| json!({}));
    let mut accepted = reports
        .iter()
        .filter(|report| route_rejection_reason(report).is_none())
        .cloned()
        .collect::<Vec<_>>();
    accepted.sort_by(|left, right| {
        route_score(right, &workflow_id).cmp(&route_score(left, &workflow_id))
    });
    let rejected_candidates = reports
        .iter()
        .filter_map(|report| {
            route_rejection_reason(report).map(|reason| {
                json!({
                    "provider": report.provider_id,
                    "model": report.model_id,
                    "quality": report.quality,
                    "reason": reason,
                })
            })
        })
        .collect::<Vec<_>>();

    let selected = accepted.first();
    let fallback_chain = accepted
        .iter()
        .skip(1)
        .take(3)
        .map(|report| {
            json!({
                "provider": report.provider_id,
                "model": report.model_id,
                "quality": report.quality,
            })
        })
        .collect::<Vec<_>>();
    let selected_mode = workflow_mode(&workflow_id);

    json!({
        "workflow_id": workflow_id,
        "selected_provider": selected.map(|report| report.provider_id.clone()).unwrap_or_else(|| "none".into()),
        "selected_model": selected.map(|report| report.model_id.clone()).unwrap_or_else(|| "none".into()),
        "selected_mode": selected_mode,
        "tools_first": selected_mode == "hybrid" || selected_mode == "auto",
        "reason": selected
            .map(|report| auto_select_reason(report, &workflow_id))
            .unwrap_or_else(|| "no healthy provider candidate available".into()),
        "fallback_chain": fallback_chain,
        "rejected_candidates": rejected_candidates,
        "budget_decision": budget_decision,
    })
}

pub(crate) fn route_value_for_workflow(workflow: &str, max_input_tokens: Option<u64>) -> Value {
    let guardrails = max_input_tokens.map(|value| PartnerPlannerGuardrails {
        max_input_tokens: Some(value),
        ..PartnerPlannerGuardrails::default()
    });
    route_value_for_workflow_with_guardrails(workflow, guardrails.as_ref())
}

pub(crate) fn route_value_for_workflow_with_guardrails(
    workflow: &str,
    guardrails: Option<&PartnerPlannerGuardrails>,
) -> Value {
    match build_partner_model_reports(None, None) {
        Ok(reports) => route_value_from_reports_with_guardrails(workflow, &reports, guardrails),
        Err(error) => {
            let context_pack = context_pack_for_workflow_with_guardrails(workflow, guardrails);
            json!({
                "workflow_id": canonical_workflow_id(workflow),
                "selected_provider": "none",
                "selected_model": "none",
                "selected_mode": workflow_mode(workflow),
                "tools_first": !enabled_selected_tools_for_use_case(workflow).is_empty(),
                "reason": format!("provider registry unavailable: {}", error),
                "fallback_chain": [],
                "rejected_candidates": [],
                "budget_decision": context_pack.decision,
            })
        }
    }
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
    let selected_tools = enabled_selected_tools_for_use_case(use_case);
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

pub fn run_plan(text: Option<&str>, workflow: Option<&str>, json: bool) -> anyhow::Result<()> {
    let out = workflow_plan_value(text, workflow);
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!(
            "  PLAN → {} | mode={} | tools={}",
            out["workflow_id"].as_str().unwrap_or("repo_summary"),
            out["mode"].as_str().unwrap_or("auto"),
            out["selected_tools"].as_array().map(Vec::len).unwrap_or(0)
        );
        println!(
            "  provider: {} / {}",
            out["provider_recommendation"].as_str().unwrap_or("none"),
            out["model_recommendation"].as_str().unwrap_or("none")
        );
        println!(
            "  budget: {} tokens | estimate: {} tokens",
            out["context_budget_tokens"].as_u64().unwrap_or(0),
            out["estimated_input_tokens"].as_u64().unwrap_or(0)
        );
    }
    Ok(())
}

pub fn run_budget(workflow: &str, max_input_tokens: Option<u64>, json: bool) -> anyhow::Result<()> {
    let out = context_budget_value(workflow, max_input_tokens);
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        let decision = &out["budget_decision"];
        println!(
            "  BUDGET → {} | used={}/{} | omitted={}",
            out["workflow_id"].as_str().unwrap_or(workflow),
            decision["used_tokens"].as_u64().unwrap_or(0),
            decision["tool_context_budget"].as_u64().unwrap_or(0),
            decision["omitted_count"].as_u64().unwrap_or(0)
        );
    }
    Ok(())
}

pub fn run_route(workflow: &str, max_input_tokens: Option<u64>, json: bool) -> anyhow::Result<()> {
    let out = route_value_for_workflow(workflow, max_input_tokens);
    if json {
        println!("{}", serde_json::to_string_pretty(&out)?);
    } else {
        println!(
            "  ROUTE → {} / {} | mode={} | tools_first={}",
            out["selected_provider"].as_str().unwrap_or("none"),
            out["selected_model"].as_str().unwrap_or("none"),
            out["selected_mode"].as_str().unwrap_or("auto"),
            out["tools_first"].as_bool().unwrap_or(false)
        );
        println!("  reason: {}", out["reason"].as_str().unwrap_or("-"));
    }
    Ok(())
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
        PARTNER_USE_CASES.iter().map(|s| s.to_string()).collect()
    } else {
        vec![canonical_workflow_id(use_case)]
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
        ExecutedPartnerToolCall, PartnerModelReport, PartnerToolCall, accumulate_model_usage,
        context_budget_value, model_recommendation, needs_concise_rewrite,
        ollama_assistant_message, ollama_tool_message, partner_prompt, route_value_from_reports,
        workflow_plan_value, workflow_result_for_use_case,
    };
    use crate::test_support::cwd_lock;
    use cortex_core::types::ModelUsage;
    use serde_json::{Value, json};
    use tempfile::tempdir;

    const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";

    fn with_temp_cwd<T>(f: impl FnOnce() -> T) -> T {
        let _guard = cwd_lock().lock().unwrap();
        let original = std::env::current_dir().unwrap();
        let dir = tempdir().unwrap();
        std::env::set_current_dir(dir.path()).unwrap();
        let result = f();
        std::env::set_current_dir(original).unwrap();
        result
    }

    #[test]
    fn empty_output_recommendation_beats_missing_key_prompt() {
        assert_eq!(
            model_recommendation("openrouter", false, None, "empty_output", None),
            "tool call worked, but final answer was empty; keep as fallback only"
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
    fn accumulate_model_usage_sums_present_fields() {
        let mut total = None;

        accumulate_model_usage(
            &mut total,
            Some(&ModelUsage {
                prompt_tokens: Some(11),
                completion_tokens: Some(17),
                total_tokens: Some(28),
            }),
        );
        accumulate_model_usage(
            &mut total,
            Some(&ModelUsage {
                prompt_tokens: Some(5),
                completion_tokens: None,
                total_tokens: Some(5),
            }),
        );

        let total = total.unwrap();
        assert_eq!(total.prompt_tokens, Some(16));
        assert_eq!(total.completion_tokens, Some(17));
        assert_eq!(total.total_tokens, Some(33));
    }

    #[test]
    fn partner_prompt_prioritizes_named_paths() {
        let prompt = partner_prompt(
            "Review benchmarks/thai-election-2026/README.md and benchmarks/thai-election-2026/reports/feb-2026-election-report.md",
        );

        assert!(prompt.contains("inspect those exact paths in the order given"));
        assert!(prompt.contains("treat later paths as fallback evidence"));
        assert!(prompt.contains("Read named files directly"));
        assert!(prompt.contains("avoid rediscovering them from parent directories first"));
        assert!(prompt.contains("one concise paragraph only"));
    }

    #[test]
    fn concise_rewrite_detects_verbose_paragraph_request_violations() {
        let prompt = partner_prompt(
            "Answer in one concise paragraph with the majority threshold and coalition.",
        );
        let verbose_answer =
            "## Analysis\n\n| Field | Value |\n| --- | --- |\nWould you like more details?";

        assert!(needs_concise_rewrite(&prompt, verbose_answer));
        assert!(!needs_concise_rewrite(
            &prompt,
            "The data is synthetic and the majority threshold is 251 seats."
        ));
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

    #[test]
    fn workflow_planner_repo_summary_selects_status_and_files() {
        let plan = workflow_plan_value(Some("summarize this repo and current git status"), None);
        let tools = plan["selected_tools"].as_array().unwrap();

        assert_eq!(plan["workflow_id"], json!("repo_summary"));
        assert!(tools.iter().any(|tool| tool == "project.git.status"));
        assert!(tools.iter().any(|tool| tool == "project.files.list"));
        assert!(plan["context_budget_tokens"].as_u64().unwrap() > 0);
    }

    #[test]
    fn workflow_planner_diff_triage_selects_diff_tools() {
        let plan = workflow_plan_value(None, Some("diff_triage"));
        let tools = plan["selected_tools"].as_array().unwrap();

        assert_eq!(plan["workflow_id"], json!("diff_triage"));
        assert!(tools.iter().any(|tool| tool == "project.git.diff_summary"));
        assert!(tools.iter().any(|tool| tool == "project.git.status"));
    }

    #[test]
    fn workflow_planner_provider_health_selects_provider_tool() {
        let plan = workflow_plan_value(None, Some("provider_health_report"));
        let tools = plan["selected_tools"].as_array().unwrap();

        assert_eq!(plan["workflow_id"], json!("provider_health_report"));
        assert!(tools.iter().any(|tool| tool == "cortex.provider.health"));
    }

    #[test]
    fn workflow_planner_failing_test_triage_has_no_shell_tool() {
        let plan = workflow_plan_value(Some("triage a failing test"), None);
        let rendered = serde_json::to_string(&plan).unwrap();

        assert_eq!(plan["workflow_id"], json!("failing_test_triage"));
        assert!(!rendered.contains("project.shell"));
        assert!(rendered.contains("no arbitrary shell"));
    }

    #[test]
    fn workflow_planner_unknown_text_uses_safe_fallback() {
        let plan = workflow_plan_value(Some("please help with an unclear task"), None);

        assert_eq!(plan["workflow_id"], json!("repo_summary"));
        assert!(plan["safety_notes"].as_array().unwrap().iter().any(|note| {
            note.as_str()
                .is_some_and(|text| text.contains("read-only tools"))
        }));
    }

    #[test]
    fn context_budget_trims_to_requested_budget_without_raw_output() {
        let budget = context_budget_value("repo_summary", Some(200));
        let rendered = serde_json::to_string(&budget).unwrap();
        let decision = &budget["budget_decision"];

        assert!(decision["used_tokens"].as_u64().unwrap() <= 200);
        assert!(decision["tool_context_budget"].as_u64().unwrap() <= 200);
        assert!(
            !budget["compact_context_pack"]["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(!rendered.contains("output_json"));
        assert!(!rendered.contains(SECRET_LITERAL));
    }

    #[test]
    fn workflow_json_includes_budgeted_context_pack() {
        let result = workflow_result_for_use_case("diff_triage", true, true, false);

        assert!(result["compact_context_pack"]["items"].as_array().is_some());
        assert!(result["budget_decision"]["used_tokens"].as_u64().unwrap() > 0);
        assert!(result["workflow_ready_for_model"].as_bool().unwrap());
    }

    #[test]
    fn partner_workflow_backlog_scan_uses_processing_tool() {
        with_temp_cwd(|| {
            std::fs::write(
                "notes.md",
                "TODO: tighten proof coverage\nplain text\nFIXME: verify fixture drill\n",
            )
            .unwrap();

            let result = workflow_result_for_use_case("backlog_todo_scan", true, true, false);

            assert_eq!(result["use_case"], json!("backlog_todo_scan"));
            assert_eq!(result["safety_status"], json!("safe_readonly"));
            assert!(
                result["compact_tool_summaries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|entry| entry["tool_id"] == json!("project.todo.scan"))
            );
        });
    }

    #[test]
    fn workflow_planner_write_preview_selects_dry_run_tool() {
        let plan = workflow_plan_value(Some("prepare a write plan for one file"), None);
        let tools = plan["selected_tools"].as_array().unwrap();

        assert_eq!(plan["workflow_id"], json!("single_file_write_preview"));
        assert!(tools.iter().any(|tool| tool == "project.files.write_plan"));
    }

    #[test]
    fn partner_workflow_write_preview_stays_readonly() {
        with_temp_cwd(|| {
            let result =
                workflow_result_for_use_case("single_file_write_preview", true, true, false);

            assert_eq!(result["use_case"], json!("single_file_write_preview"));
            assert_eq!(result["safety_status"], json!("safe_readonly"));
            assert!(
                result["compact_tool_summaries"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|entry| entry["tool_id"] == json!("project.files.write_plan"))
            );
        });
    }

    #[test]
    fn partner_workflow_fixture_write_drill_reports_fixture_only_mutation() {
        with_temp_cwd(|| {
            let result = workflow_result_for_use_case("fixture_write_drill", true, true, false);
            let summaries = result["compact_tool_summaries"].as_array().unwrap();

            assert_eq!(result["use_case"], json!("fixture_write_drill"));
            assert_eq!(result["safety_status"], json!("fixture_mutation_only"));
            assert!(
                summaries
                    .iter()
                    .any(|entry| entry["tool_id"] == json!("project.files.write_plan"))
            );
            assert!(
                summaries
                    .iter()
                    .any(|entry| entry["tool_id"] == json!("project.files.fixture_apply"))
            );
            assert!(
                summaries
                    .iter()
                    .any(|entry| entry["tool_id"] == json!("project.files.fixture_rollback"))
            );
        });
    }

    fn synthetic_report(
        provider: &str,
        model: &str,
        quality: &str,
        local: bool,
    ) -> PartnerModelReport {
        PartnerModelReport {
            provider_id: provider.into(),
            display_name: provider.into(),
            model_id: model.into(),
            status: "available".into(),
            quality: quality.into(),
            key_present: true,
            schema_export_supported: true,
            live_loop_status: "implemented".into(),
            notes: "test".into(),
            recommendation: "test".into(),
            deprecation_note: None,
            probe_status: Some("success".into()),
            probe_latency_ms: Some(10),
            local,
        }
    }

    #[test]
    fn route_prefers_local_for_repo_workflows() {
        let reports = vec![
            synthetic_report("groq", "llama-3.3-70b-versatile", "good", false),
            synthetic_report("ollama", "qwen3.5:4b", "usable_local_no_native_tool", true),
        ];
        let route = route_value_from_reports("repo_summary", &reports, None);

        assert_eq!(route["selected_provider"], json!("ollama"));
        assert_eq!(route["tools_first"], json!(true));
    }

    #[test]
    fn route_uses_groq_when_local_candidate_unavailable() {
        let reports = vec![
            synthetic_report("ollama", "qwen3.5:4b", "model_not_found", true),
            synthetic_report("groq", "llama-3.3-70b-versatile", "good", false),
        ];
        let route = route_value_from_reports("repo_summary", &reports, None);

        assert_eq!(route["selected_provider"], json!("groq"));
        assert!(
            route["rejected_candidates"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| {
                    entry["provider"] == json!("ollama")
                        && entry["reason"] == json!("model not found")
                })
        );
    }

    #[test]
    fn route_rejects_rate_limited_and_openrouter_free() {
        let reports = vec![
            synthetic_report("gemini", "gemini-2.5-flash-lite", "rate_limited", false),
            synthetic_report("openrouter", "openrouter/free", "good", false),
            synthetic_report("groq", "llama-3.3-70b-versatile", "good", false),
        ];
        let route = route_value_from_reports("provider_health_report", &reports, None);

        assert_eq!(route["selected_provider"], json!("groq"));
        let rejected = route["rejected_candidates"].as_array().unwrap();
        assert!(
            rejected
                .iter()
                .any(|entry| entry["provider"] == json!("gemini"))
        );
        assert!(
            rejected
                .iter()
                .any(|entry| entry["model"] == json!("openrouter/free"))
        );
    }
}
