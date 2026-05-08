use std::{collections::HashMap, time::Instant};

use async_trait::async_trait;
use cortex_core::types::*;
use serde_json::Value;

use crate::rate_limits::parse_rate_limit_headers;
use crate::traits::{AdapterError, ModelAdapter};

pub struct OpenAICompatibleAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    base_url: String,
    api_key: String,
    client: reqwest::Client,
}

impl OpenAICompatibleAdapter {
    pub fn new(
        provider_id: &str,
        model_id: &str,
        base_url: &str,
        api_key_env: &str,
    ) -> Result<Self, AdapterError> {
        let api_key = std::env::var(api_key_env).map_err(|_| AdapterError::AuthError)?;

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|e| AdapterError::Http(e.to_string()))?;

        Ok(Self {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key,
            client,
        })
    }

    pub fn new_with_key(
        provider_id: &str,
        model_id: &str,
        base_url: &str,
        api_key: &str,
    ) -> Result<Self, AdapterError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|e| AdapterError::Http(e.to_string()))?;

        Ok(Self {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            client,
        })
    }

    pub fn health_url(&self) -> String {
        format!("{}/models", self.base_url)
    }

    pub fn completion_url(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    fn authorization_header(&self) -> String {
        format!("Bearer {}", self.api_key)
    }

    fn request_messages(request: &ModelRequest) -> Vec<Value> {
        if let Some(messages) = request
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("messages"))
            .and_then(|messages| messages.as_array())
        {
            return messages.clone();
        }

        let mut messages = Vec::new();
        if let Some(system) = &request.system {
            messages.push(serde_json::json!({
                "role": "system",
                "content": system,
            }));
        }
        messages.push(serde_json::json!({
            "role": "user",
            "content": request.user,
        }));
        messages
    }

    fn request_tools(request: &ModelRequest) -> Option<Value> {
        request.tool_schemas.as_ref().and_then(|tools| {
            tools
                .get("tools")
                .cloned()
                .or_else(|| tools.as_array().map(|_| tools.clone()))
        })
    }

    fn build_request_body(&self, request: &ModelRequest) -> Value {
        let mut body = serde_json::json!({
            "model": self.model_id.0,
            "messages": Self::request_messages(request),
            "stream": false,
        });

        if let Some(max_tokens) = request.max_output_tokens {
            body["max_tokens"] = serde_json::json!(max_tokens);
        }
        if let Some(temp) = request.temperature {
            body["temperature"] = serde_json::json!(temp);
        }
        if let Some(tools) = Self::request_tools(request) {
            body["tools"] = tools;
        }
        if let Some(ref schema) = request.response_schema {
            body["response_format"] = serde_json::json!({
                "type": "json_schema",
                "json_schema": schema,
            });
        }

        body
    }

    fn collect_raw_headers(response: &reqwest::Response) -> HashMap<String, String> {
        let mut raw_headers = HashMap::new();
        for (name, value) in response.headers() {
            if let Ok(v) = value.to_str() {
                raw_headers.insert(name.to_string(), v.to_string());
            }
        }
        raw_headers
    }

    fn parse_assistant_text(content: &Value) -> String {
        if let Some(text) = content.as_str() {
            return text.to_string();
        }

        if let Some(parts) = content.as_array() {
            let text = parts
                .iter()
                .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                .collect::<Vec<_>>()
                .join("");
            if !text.is_empty() {
                return text;
            }
        }

        String::new()
    }

    fn parse_model_response(
        json: Value,
        raw_headers: HashMap<String, String>,
        latency_ms: u64,
    ) -> Result<ModelResponse, AdapterError> {
        let choice = json
            .get("choices")
            .and_then(|choices| choices.as_array())
            .and_then(|choices| choices.first())
            .ok_or_else(|| {
                AdapterError::ProviderError("response missing choices[0]".to_string())
            })?;

        let message = choice.get("message").cloned().unwrap_or(Value::Null);
        let text = Self::parse_assistant_text(message.get("content").unwrap_or(&Value::Null));

        let tool_calls = message.get("tool_calls").cloned();
        let tool_calls = if tool_calls.as_ref().is_none_or(|value| {
            value.is_null() || value.as_array().is_some_and(|items| items.is_empty())
        }) {
            None
        } else {
            tool_calls
        };

        let usage = json
            .get("usage")
            .and_then(|usage| usage.as_object())
            .map(|usage| ModelUsage {
                prompt_tokens: usage.get("prompt_tokens").and_then(|value| value.as_u64()),
                completion_tokens: usage
                    .get("completion_tokens")
                    .and_then(|value| value.as_u64()),
                total_tokens: usage.get("total_tokens").and_then(|value| value.as_u64()),
            });

        let finish_reason = choice
            .get("finish_reason")
            .and_then(|value| value.as_str())
            .map(str::to_string);

        Ok(ModelResponse {
            text,
            tool_calls,
            usage,
            raw_headers: Some(raw_headers),
            finish_reason,
            latency_ms,
        })
    }
}

#[async_trait]
impl ModelAdapter for OpenAICompatibleAdapter {
    fn provider_id(&self) -> ProviderId {
        self.provider_id.clone()
    }

    fn model_id(&self) -> ModelId {
        self.model_id.clone()
    }

    async fn health_check(&self) -> AdapterHealth {
        let start = Instant::now();
        let url = self.health_url();

        match self
            .client
            .get(&url)
            .header("Authorization", self.authorization_header())
            .send()
            .await
        {
            Ok(resp) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                let healthy = resp.status().is_success();
                AdapterHealth {
                    provider_id: self.provider_id.clone(),
                    healthy,
                    message: if healthy {
                        "ok".into()
                    } else {
                        format!("HTTP {}", resp.status())
                    },
                    latency_ms,
                }
            }
            Err(e) => AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: e.to_string(),
                latency_ms: start.elapsed().as_millis() as u64,
            },
        }
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        let start = Instant::now();
        let url = self.completion_url();
        let body = self.build_request_body(&request);

        let response = self
            .client
            .post(&url)
            .header("Authorization", self.authorization_header())
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    AdapterError::Timeout
                } else {
                    AdapterError::Http(e.to_string())
                }
            })?;

        let status = response.status();
        let raw_headers = Self::collect_raw_headers(&response);
        let parsed_rate_limits = parse_rate_limit_headers(&raw_headers);

        if !status.is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(match status {
                reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN => {
                    AdapterError::AuthError
                }
                reqwest::StatusCode::TOO_MANY_REQUESTS => AdapterError::RateLimited {
                    retry_after_secs: parsed_rate_limits.retry_after_secs,
                    rate_limits: Some(Box::new(parsed_rate_limits)),
                },
                reqwest::StatusCode::PAYMENT_REQUIRED => {
                    AdapterError::ProviderError("billing_or_quota: HTTP 402".to_string())
                }
                _ if status.is_server_error() => {
                    AdapterError::ProviderError(format!("HTTP {}: {}", status.as_u16(), error_body))
                }
                _ => {
                    AdapterError::ProviderError(format!("HTTP {}: {}", status.as_u16(), error_body))
                }
            });
        }

        let json: Value = response
            .json()
            .await
            .map_err(|err| AdapterError::ProviderError(format!("invalid JSON response: {err}")))?;

        Self::parse_model_response(json, raw_headers, start.elapsed().as_millis() as u64)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };

    use super::*;
    use crate::rate_limits::parse_model_response_rate_limits;

    #[derive(Debug)]
    struct CapturedRequest {
        path: String,
        headers: HashMap<String, String>,
        body: String,
    }

    struct MockHttpResponse {
        status: u16,
        reason: &'static str,
        headers: Vec<(String, String)>,
        body: String,
    }

    fn header_end(buffer: &[u8]) -> Option<usize> {
        buffer.windows(4).position(|window| window == b"\r\n\r\n")
    }

    fn content_length(buffer: &[u8]) -> usize {
        let Some(end) = header_end(buffer) else {
            return 0;
        };
        let headers = String::from_utf8_lossy(&buffer[..end]);
        headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }

    fn parse_request(buffer: &[u8]) -> CapturedRequest {
        let end = header_end(buffer).unwrap();
        let headers_raw = String::from_utf8(buffer[..end].to_vec()).unwrap();
        let body = String::from_utf8(buffer[end + 4..].to_vec()).unwrap();
        let mut lines = headers_raw.lines();
        let request_line = lines.next().unwrap();
        let path = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or("/")
            .to_string();
        let mut headers = HashMap::new();
        for line in lines {
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
            }
        }

        CapturedRequest {
            path,
            headers,
            body,
        }
    }

    fn serve_once(
        response: MockHttpResponse,
    ) -> (
        String,
        Arc<Mutex<Option<CapturedRequest>>>,
        thread::JoinHandle<()>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(None));
        let captured_clone = Arc::clone(&captured);

        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();

            let mut buffer = Vec::new();
            loop {
                let mut chunk = [0_u8; 1024];
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(read) => {
                        buffer.extend_from_slice(&chunk[..read]);
                        if let Some(end) = header_end(&buffer) {
                            let expected_len = end + 4 + content_length(&buffer);
                            while buffer.len() < expected_len {
                                let read = stream.read(&mut chunk).unwrap();
                                if read == 0 {
                                    break;
                                }
                                buffer.extend_from_slice(&chunk[..read]);
                            }
                            break;
                        }
                    }
                    Err(err)
                        if matches!(
                            err.kind(),
                            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                        ) =>
                    {
                        break;
                    }
                    Err(err) => panic!("failed to read mock request: {err}"),
                }
            }

            *captured_clone.lock().unwrap() = Some(parse_request(&buffer));

            let mut wire = format!("HTTP/1.1 {} {}\r\n", response.status, response.reason);
            for (name, value) in response.headers {
                wire.push_str(&format!("{name}: {value}\r\n"));
            }
            wire.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
            wire.push_str("Connection: close\r\n\r\n");
            wire.push_str(&response.body);

            stream.write_all(wire.as_bytes()).unwrap();
        });

        (format!("http://{}", addr), captured, handle)
    }

    #[test]
    fn test_new_adapter_requires_api_key() {
        let adapter = OpenAICompatibleAdapter::new(
            "openrouter",
            "test-model",
            "https://openrouter.ai/api",
            "NONEXISTENT_KEY_ENV",
        );
        assert!(adapter.is_err());
    }

    #[test]
    fn test_new_with_key_succeeds() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            "https://openrouter.ai/api",
            "sk-fake-key",
        );
        assert!(adapter.is_ok());
    }

    #[test]
    fn test_provider_id() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            "https://openrouter.ai/api",
            "sk-key",
        )
        .unwrap();
        assert_eq!(adapter.provider_id(), ProviderId::new("openrouter"));
        assert_eq!(adapter.model_id(), ModelId::new("test-model"));
    }

    #[test]
    fn test_url_construction_with_v1() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            "https://openrouter.ai/api/v1",
            "sk-key",
        )
        .unwrap();
        assert_eq!(adapter.health_url(), "https://openrouter.ai/api/v1/models");
        assert_eq!(
            adapter.completion_url(),
            "https://openrouter.ai/api/v1/chat/completions"
        );
    }

    #[test]
    fn test_url_construction_groq() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "groq",
            "test-model",
            "https://api.groq.com/openai/v1",
            "sk-key",
        )
        .unwrap();
        assert_eq!(
            adapter.health_url(),
            "https://api.groq.com/openai/v1/models"
        );
        assert_eq!(
            adapter.completion_url(),
            "https://api.groq.com/openai/v1/chat/completions"
        );
    }

    #[test]
    fn test_url_construction_cerebras() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "cerebras",
            "test-model",
            "https://api.cerebras.ai/v1",
            "sk-key",
        )
        .unwrap();
        assert_eq!(adapter.health_url(), "https://api.cerebras.ai/v1/models");
        assert_eq!(
            adapter.completion_url(),
            "https://api.cerebras.ai/v1/chat/completions"
        );
    }

    #[test]
    fn test_url_no_trailing_slash() {
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "test",
            "model",
            "https://example.com/api/v1/",
            "sk-key",
        )
        .unwrap();
        assert_eq!(adapter.health_url(), "https://example.com/api/v1/models");
        assert_eq!(
            adapter.completion_url(),
            "https://example.com/api/v1/chat/completions"
        );
    }

    #[tokio::test]
    async fn test_completion_request_and_response_parsing() {
        let response_body = serde_json::json!({
            "choices": [
                {
                    "message": {
                        "content": "hello world"
                    },
                    "finish_reason": "stop"
                }
            ],
            "usage": {
                "prompt_tokens": 5,
                "completion_tokens": 7,
                "total_tokens": 12
            }
        })
        .to_string();
        let (base_url, captured, handle) = serve_once(MockHttpResponse {
            status: 200,
            reason: "OK",
            headers: vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                (
                    "x-ratelimit-remaining-requests".to_string(),
                    "9".to_string(),
                ),
                ("x-ratelimit-limit-tokens".to_string(), "1000".to_string()),
            ],
            body: response_body,
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let response = adapter
            .complete(ModelRequest {
                system: Some("system rule".to_string()),
                user: "say hi".to_string(),
                max_output_tokens: Some(128),
                temperature: Some(0.2),
                ..Default::default()
            })
            .await
            .unwrap();

        handle.join().unwrap();
        let captured = captured.lock().unwrap().take().unwrap();
        let request_body: Value = serde_json::from_str(&captured.body).unwrap();

        assert_eq!(captured.path, "/chat/completions");
        assert_eq!(captured.headers["authorization"], "Bearer sk-secret");
        assert_eq!(request_body["model"], "test-model");
        assert_eq!(request_body["messages"][0]["role"], "system");
        assert_eq!(request_body["messages"][0]["content"], "system rule");
        assert_eq!(request_body["messages"][1]["role"], "user");
        assert_eq!(request_body["messages"][1]["content"], "say hi");
        assert_eq!(request_body["max_tokens"], 128);
        assert!(
            (request_body["temperature"].as_f64().unwrap() - 0.2).abs() < 1e-6,
            "temperature should be serialized"
        );
        assert_eq!(response.text, "hello world");
        assert_eq!(response.finish_reason.as_deref(), Some("stop"));
        let usage = response.usage.as_ref().unwrap();
        assert_eq!(usage.prompt_tokens, Some(5));
        assert_eq!(usage.completion_tokens, Some(7));
        assert_eq!(usage.total_tokens, Some(12));
        assert_eq!(
            response.raw_headers.as_ref().unwrap()["x-ratelimit-remaining-requests"],
            "9"
        );
        let rate_limits = parse_model_response_rate_limits(&response);
        assert_eq!(rate_limits.remaining_requests, Some(9));
        assert_eq!(rate_limits.limit_tokens, Some(1000));
    }

    #[tokio::test]
    async fn test_metadata_messages_and_wrapped_tools_are_forwarded() {
        let (base_url, captured, handle) = serve_once(MockHttpResponse {
            status: 200,
            reason: "OK",
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: serde_json::json!({
                "choices": [{
                    "message": { "content": "done" },
                    "finish_reason": "stop"
                }]
            })
            .to_string(),
        });
        let adapter =
            OpenAICompatibleAdapter::new_with_key("groq", "test-model", &base_url, "sk-secret")
                .unwrap();

        adapter
            .complete(ModelRequest {
                user: "ignored".to_string(),
                tool_schemas: Some(serde_json::json!({
                    "provider": "groq",
                    "tools": [{
                        "type": "function",
                        "function": {
                            "name": "project_git_status",
                            "parameters": {"type": "object", "properties": {}}
                        }
                    }]
                })),
                metadata: Some(serde_json::json!({
                    "messages": [
                        {"role": "user", "content": "first"},
                        {"role": "assistant", "content": "second"}
                    ]
                })),
                ..Default::default()
            })
            .await
            .unwrap();

        handle.join().unwrap();
        let captured = captured.lock().unwrap().take().unwrap();
        let request_body: Value = serde_json::from_str(&captured.body).unwrap();

        assert_eq!(request_body["messages"][0]["content"], "first");
        assert_eq!(request_body["messages"][1]["content"], "second");
        assert!(request_body["tools"].is_array());
        assert_eq!(
            request_body["tools"][0]["function"]["name"],
            "project_git_status"
        );
    }

    #[tokio::test]
    async fn test_rate_limit_error_maps_and_captures_headers() {
        let (base_url, _, handle) = serve_once(MockHttpResponse {
            status: 429,
            reason: "Too Many Requests",
            headers: vec![
                ("Content-Type".to_string(), "application/json".to_string()),
                ("Retry-After".to_string(), "15".to_string()),
                (
                    "x-ratelimit-remaining-requests".to_string(),
                    "0".to_string(),
                ),
            ],
            body: serde_json::json!({"error": "rate limited"}).to_string(),
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        handle.join().unwrap();

        match err {
            AdapterError::RateLimited {
                retry_after_secs,
                rate_limits,
            } => {
                assert_eq!(retry_after_secs, Some(15));
                let rate_limits = rate_limits.unwrap();
                assert_eq!(rate_limits.retry_after_secs, Some(15));
                assert_eq!(rate_limits.remaining_requests, Some(0));
            }
            other => panic!("expected rate limit error, got {other}"),
        }
    }

    #[tokio::test]
    async fn test_auth_error_does_not_leak_api_key() {
        let (base_url, _, handle) = serve_once(MockHttpResponse {
            status: 401,
            reason: "Unauthorized",
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: serde_json::json!({"error": "unauthorized"}).to_string(),
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        handle.join().unwrap();

        assert!(matches!(err, AdapterError::AuthError));
        assert!(!err.to_string().contains("sk-secret"));
    }

    #[tokio::test]
    async fn test_server_error_maps_to_provider_error() {
        let (base_url, _, handle) = serve_once(MockHttpResponse {
            status: 503,
            reason: "Service Unavailable",
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: "upstream unavailable".to_string(),
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        handle.join().unwrap();

        match err {
            AdapterError::ProviderError(message) => {
                assert!(message.contains("503"));
            }
            other => panic!("expected provider error, got {other}"),
        }
    }

    #[tokio::test]
    async fn test_invalid_json_maps_to_provider_error() {
        let (base_url, _, handle) = serve_once(MockHttpResponse {
            status: 200,
            reason: "OK",
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: "not-json".to_string(),
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        handle.join().unwrap();

        match err {
            AdapterError::ProviderError(message) => {
                assert!(message.contains("invalid JSON response"));
            }
            other => panic!("expected provider error, got {other}"),
        }
    }

    #[tokio::test]
    async fn test_402_payment_required_maps_to_billing_error() {
        let (base_url, _, handle) = serve_once(MockHttpResponse {
            status: 402,
            reason: "Payment Required",
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: "Insufficient credits".to_string(),
        });
        let adapter = OpenAICompatibleAdapter::new_with_key(
            "openrouter",
            "test-model",
            &base_url,
            "sk-secret",
        )
        .unwrap();

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        handle.join().unwrap();

        match err {
            AdapterError::ProviderError(message) => {
                assert!(message.contains("billing_or_quota"));
            }
            other => panic!("expected billing error, got {other}"),
        }
    }
}
