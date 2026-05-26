use std::time::Instant;

use async_trait::async_trait;
use cortex_core::types::*;
use serde_json::Value;

use crate::traits::{AdapterError, ModelAdapter};

pub struct GeminiAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    base_url: String,
    api_key: String,
    client: reqwest::Client,
}

impl GeminiAdapter {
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
    ) -> GeminiAdapter {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .expect("client builder");
        GeminiAdapter {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            base_url: base_url.to_string(),
            api_key: api_key.to_string(),
            client,
        }
    }

    fn generate_content_url(&self) -> String {
        format!(
            "{}/models/{}:generateContent",
            self.base_url, self.model_id.0
        )
    }

    fn request_contents(request: &ModelRequest) -> Vec<Value> {
        if let Some(contents) = request
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.get("contents"))
            .and_then(|contents| contents.as_array())
        {
            return contents.clone();
        }

        vec![serde_json::json!({
            "role": "user",
            "parts": [{"text": request.user}]
        })]
    }

    fn sanitize_schema_value(value: &Value) -> Value {
        match value {
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .map(Self::sanitize_schema_value)
                    .collect::<Vec<_>>(),
            ),
            Value::Object(map) => Value::Object(
                map.iter()
                    .filter(|(key, _)| key.as_str() != "additionalProperties")
                    .map(|(key, value)| (key.clone(), Self::sanitize_schema_value(value)))
                    .collect(),
            ),
            _ => value.clone(),
        }
    }

    fn build_request_body(&self, request: &ModelRequest) -> Value {
        let mut generation_config = serde_json::json!({});
        if let Some(temp) = request.temperature {
            generation_config["temperature"] = serde_json::json!(temp);
        } else {
            generation_config["temperature"] = serde_json::json!(0.1);
        }
        if let Some(max_tokens) = request.max_output_tokens {
            generation_config["maxOutputTokens"] = serde_json::json!(max_tokens);
        }

        let mut body = serde_json::json!({
            "contents": Self::request_contents(request),
            "generationConfig": generation_config
        });

        if let Some(system) = &request.system {
            body["systemInstruction"] = serde_json::json!({
                "parts": [{"text": system}]
            });
        }

        if let Some(functions) = request
            .tool_schemas
            .as_ref()
            .and_then(|schema| schema.get("functionDeclarations"))
            .and_then(|functions| functions.as_array())
        {
            let sanitized_functions: Vec<Value> = functions
                .iter()
                .map(Self::sanitize_schema_value)
                .collect();
            body["tools"] = serde_json::json!([{
                "functionDeclarations": sanitized_functions,
            }]);
            body["toolConfig"] = serde_json::json!({
                "functionCallingConfig": {
                    "mode": "AUTO"
                }
            });
        }

        body
    }

    fn classify_status(status: u16, body: &str) -> AdapterError {
        match status {
            401 | 403 => AdapterError::AuthError,
            429 => AdapterError::RateLimited {
                retry_after_secs: None,
                rate_limits: None,
            },
            400 => AdapterError::ModelError(compact_error_body(body, "bad request")),
            500..=599 => AdapterError::ProviderError(compact_error_body(body, "server error")),
            _ => AdapterError::Http(format!("HTTP {}", status)),
        }
    }

    fn parse_response(&self, body: &str, latency_ms: u64) -> Result<ModelResponse, AdapterError> {
        let parsed: Value =
            serde_json::from_str(body).map_err(|e| AdapterError::Serialization(e.to_string()))?;

        let candidates = parsed["candidates"]
            .as_array()
            .ok_or_else(|| AdapterError::ProviderError("no candidates in response".into()))?;

        if candidates.is_empty() {
            return Err(AdapterError::ProviderError("empty candidates".into()));
        }

        let mut text_parts: Vec<String> = Vec::new();
        let mut tool_calls: Vec<Value> = Vec::new();
        for candidate in candidates {
            if let Some(content) = candidate["content"]["parts"].as_array() {
                for (index, part) in content.iter().enumerate() {
                    if let Some(text) = part["text"].as_str() {
                        text_parts.push(text.to_string());
                    }
                    if let Some(function_call) = part.get("functionCall") {
                        let name = function_call
                            .get("name")
                            .and_then(|value| value.as_str())
                            .unwrap_or("unknown_function");
                        let args = function_call.get("args").cloned().unwrap_or(Value::Null);
                        tool_calls.push(serde_json::json!({
                            "id": format!("gemini-call-{}", index + 1),
                            "type": "function",
                            "function": {
                                "name": name,
                                "arguments": args,
                            }
                        }));
                    }
                }
            }
        }

        if text_parts.is_empty() && tool_calls.is_empty() {
            return Err(AdapterError::ProviderError(
                "no text parts in response".into(),
            ));
        }

        let text = text_parts.join("");

        let usage = parsed.get("usageMetadata").map(|metadata| ModelUsage {
            prompt_tokens: metadata["promptTokenCount"].as_u64(),
            completion_tokens: metadata["candidatesTokenCount"].as_u64(),
            total_tokens: metadata["totalTokenCount"].as_u64(),
        });

        let finish_reason = candidates
            .first()
            .and_then(|c| c["finishReason"].as_str())
            .map(|s| s.to_string());

        Ok(ModelResponse {
            text,
            tool_calls: if tool_calls.is_empty() {
                None
            } else {
                Some(Value::Array(tool_calls))
            },
            usage,
            raw_headers: None,
            finish_reason,
            latency_ms,
        })
    }
}

fn compact_error_body(body: &str, default: &str) -> String {
    let cap = 200;
    if body.is_empty() {
        return default.to_string();
    }
    let trimmed: String = body
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect();
    if trimmed.len() <= cap {
        return trimmed;
    }
    format!("{}...", &trimmed[..cap])
}

#[async_trait]
impl ModelAdapter for GeminiAdapter {
    fn provider_id(&self) -> ProviderId {
        self.provider_id.clone()
    }

    async fn health_check(&self) -> AdapterHealth {
        let start = Instant::now();
        let url = format!("{}/models/{}", self.base_url, self.model_id.0);
        match self
            .client
            .get(&url)
            .header("x-goog-api-key", &self.api_key)
            .send()
            .await
        {
            Ok(resp) => {
                let latency = start.elapsed().as_millis() as u64;
                if resp.status().is_success() {
                    AdapterHealth {
                        provider_id: self.provider_id.clone(),
                        healthy: true,
                        message: "reachable".into(),
                        latency_ms: latency,
                    }
                } else {
                    AdapterHealth {
                        provider_id: self.provider_id.clone(),
                        healthy: false,
                        message: format!("HTTP {}", resp.status()),
                        latency_ms: latency,
                    }
                }
            }
            Err(e) => AdapterHealth {
                provider_id: self.provider_id.clone(),
                healthy: false,
                message: format!("unreachable: {}", e),
                latency_ms: start.elapsed().as_millis() as u64,
            },
        }
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        let url = self.generate_content_url();
        let body = self.build_request_body(&request);
        let start = Instant::now();

        let resp = self
            .client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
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

        let latency = start.elapsed().as_millis() as u64;
        let status = resp.status().as_u16();

        let resp_body = resp
            .text()
            .await
            .map_err(|e| AdapterError::Http(e.to_string()))?;

        if !(200..300).contains(&status) {
            return Err(Self::classify_status(status, &resp_body));
        }

        self.parse_response(&resp_body, latency)
    }

    fn model_id(&self) -> ModelId {
        self.model_id.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_adapter() -> GeminiAdapter {
        GeminiAdapter::new_with_key("gemini", "test", "http://localhost", "test-key")
    }

    #[test]
    fn test_auth_error_classified() {
        let err = GeminiAdapter::classify_status(401, "");
        assert!(matches!(err, AdapterError::AuthError));
    }

    #[test]
    fn test_rate_limit_classified() {
        let err = GeminiAdapter::classify_status(429, "");
        assert!(matches!(err, AdapterError::RateLimited { .. }));
    }

    #[test]
    fn test_empty_candidates_maps_error() {
        let adapter = test_adapter();
        let result = adapter.parse_response(r#"{"candidates":[]}"#, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_no_text_parts_maps_error() {
        let adapter = test_adapter();
        let result = adapter.parse_response(
            r#"{"candidates":[{"content":{"parts":[{"notText":"value"}]}}]}"#,
            0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_success_response() {
        let adapter = test_adapter();
        let response = r#"{
            "candidates": [
                {
                    "content": {
                        "parts": [{"text": "Hello"}],
                        "role": "model"
                    },
                    "finishReason": "STOP"
                }
            ],
            "usageMetadata": {
                "promptTokenCount": 10,
                "candidatesTokenCount": 5,
                "totalTokenCount": 15
            }
        }"#;
        let result = adapter.parse_response(response, 50);
        assert!(result.is_ok());
        let resp = result.unwrap();
        assert_eq!(resp.text, "Hello");
        assert_eq!(resp.finish_reason.as_deref(), Some("STOP"));
        assert!(resp.usage.is_some());
        let usage = resp.usage.unwrap();
        assert_eq!(usage.prompt_tokens, Some(10));
        assert_eq!(usage.completion_tokens, Some(5));
        assert_eq!(usage.total_tokens, Some(15));
    }

    #[test]
    fn test_malformed_json_classified() {
        let adapter = test_adapter();
        let result = adapter.parse_response("not json", 0);
        assert!(matches!(result, Err(AdapterError::Serialization(_))));
    }

    #[test]
    fn test_usage_fallback_when_missing() {
        let adapter = test_adapter();
        let result = adapter.parse_response(
            r#"{"candidates":[{"content":{"parts":[{"text":"Hi"}]}}]}"#,
            10,
        );
        assert!(result.is_ok());
        assert!(result.unwrap().usage.is_none());
    }

    #[test]
    fn test_no_api_key_leak_in_error() {
        let err = GeminiAdapter::classify_status(503, "internal error");
        let msg = err.to_string();
        assert!(!msg.contains("GEMINI_API_KEY"));
        assert!(!msg.contains("sk-"));
    }

    #[test]
    fn test_request_body_contains_user_text() {
        let adapter = test_adapter();
        let body = adapter.build_request_body(&ModelRequest {
            user: "hello".into(),
            ..Default::default()
        });
        assert!(body.to_string().contains("hello"));
        assert!(!body.to_string().contains("test-key"));
    }

    #[test]
    fn test_request_body_includes_function_declarations() {
        let adapter = test_adapter();
        let body = adapter.build_request_body(&ModelRequest {
            user: "hello".into(),
            tool_schemas: Some(serde_json::json!({
                "functionDeclarations": [{
                    "name": "project_git_status",
                    "description": "Show git status",
                    "parameters": {"type": "object", "properties": {}}
                }]
            })),
            ..Default::default()
        });

        assert_eq!(
            body["tools"][0]["functionDeclarations"][0]["name"],
            "project_git_status"
        );
        assert_eq!(body["toolConfig"]["functionCallingConfig"]["mode"], "AUTO");
    }

    #[test]
    fn test_request_body_strips_additional_properties_from_function_declarations() {
        let adapter = test_adapter();
        let body = adapter.build_request_body(&ModelRequest {
            user: "hello".into(),
            tool_schemas: Some(serde_json::json!({
                "functionDeclarations": [{
                    "name": "project_files_read",
                    "description": "Read project file",
                    "parameters": {
                        "type": "object",
                        "additionalProperties": false,
                        "properties": {
                            "path": {
                                "type": "string"
                            }
                        },
                        "required": ["path"]
                    }
                }]
            })),
            ..Default::default()
        });

        assert!(body["tools"][0]["functionDeclarations"][0]["parameters"]
            .get("additionalProperties")
            .is_none());
        assert_eq!(
            body["tools"][0]["functionDeclarations"][0]["parameters"]["required"][0],
            "path"
        );
    }

    #[test]
    fn test_parse_function_call_response() {
        let adapter = test_adapter();
        let result = adapter.parse_response(
            r#"{
                "candidates": [
                    {
                        "content": {
                            "parts": [
                                {
                                    "functionCall": {
                                        "name": "project_git_status",
                                        "args": {"path": "."}
                                    }
                                }
                            ],
                            "role": "model"
                        },
                        "finishReason": "STOP"
                    }
                ]
            }"#,
            25,
        );

        assert!(result.is_ok());
        let response = result.unwrap();
        assert_eq!(response.text, "");
        assert!(response.tool_calls.is_some());
        let tool_calls = response.tool_calls.unwrap();
        assert_eq!(tool_calls[0]["function"]["name"], "project_git_status");
        assert_eq!(tool_calls[0]["function"]["arguments"]["path"], ".");
    }

    #[test]
    fn test_generate_content_url_construction() {
        let adapter = GeminiAdapter::new_with_key(
            "gemini",
            "gemini-2.0-flash-lite",
            "https://generativelanguage.googleapis.com/v1beta",
            "test-key",
        );
        assert_eq!(
            adapter.generate_content_url(),
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash-lite:generateContent"
        );
    }
}
