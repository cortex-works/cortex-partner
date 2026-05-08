use std::{collections::HashMap, time::Instant};

use async_trait::async_trait;
use cortex_core::{types::*, valve::ContextFitter};
use serde_json::Value;

use crate::traits::{AdapterError, ModelAdapter};

pub struct OllamaAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    base_url: String,
    client: reqwest::Client,
}

impl OllamaAdapter {
    pub fn new(provider_id: &str, model_id: &str, base_url: Option<&str>) -> Self {
        let base = Self::normalize_base_url(base_url);

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(300))
            .build()
            .unwrap_or_default();

        Self {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            base_url: base,
            client,
        }
    }

    fn normalize_base_url(base_url: Option<&str>) -> String {
        let trimmed = base_url
            .unwrap_or("http://localhost:11434")
            .trim_end_matches('/');
        trimmed.strip_suffix("/api").unwrap_or(trimmed).to_string()
    }

    fn tags_url(&self) -> String {
        format!("{}/api/tags", self.base_url)
    }

    fn chat_url(&self) -> String {
        format!("{}/api/chat", self.base_url)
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

    fn parse_model_tags(json: &Value) -> Vec<String> {
        json.get("models")
            .and_then(|models| models.as_array())
            .into_iter()
            .flatten()
            .filter_map(|model| model.get("name").and_then(|value| value.as_str()))
            .map(str::to_string)
            .collect()
    }

    fn parse_chat_response(
        request: &ModelRequest,
        json: Value,
        raw_headers: HashMap<String, String>,
        latency_ms: u64,
    ) -> ModelResponse {
        let text = json
            .get("message")
            .and_then(|message| message.get("content"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();

        let tool_calls = json
            .get("message")
            .and_then(|message| message.get("tool_calls"))
            .cloned();
        let tool_calls = if tool_calls.as_ref().is_none_or(|value| {
            value.is_null() || value.as_array().is_some_and(|items| items.is_empty())
        }) {
            None
        } else {
            tool_calls
        };

        let prompt_tokens = json
            .get("prompt_eval_count")
            .and_then(|value| value.as_u64())
            .or_else(|| {
                let mut estimate = ContextFitter::estimate_tokens(&request.user);
                if let Some(system) = request.system.as_deref() {
                    estimate += ContextFitter::estimate_tokens(system);
                }
                Some(estimate)
            });
        let completion_tokens = json
            .get("eval_count")
            .and_then(|value| value.as_u64())
            .or_else(|| Some(ContextFitter::estimate_tokens(&text)));
        let total_tokens = match (prompt_tokens, completion_tokens) {
            (Some(prompt), Some(completion)) => Some(prompt + completion),
            _ => None,
        };

        ModelResponse {
            text,
            tool_calls,
            usage: Some(ModelUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens,
            }),
            raw_headers: Some(raw_headers),
            finish_reason: Some(
                json.get("done_reason")
                    .and_then(|value| value.as_str())
                    .unwrap_or("stop")
                    .to_string(),
            ),
            latency_ms,
        }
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

    pub async fn list_models(&self) -> Result<Vec<String>, AdapterError> {
        let response = self
            .client
            .get(self.tags_url())
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    AdapterError::Timeout
                } else if err.is_connect() {
                    AdapterError::NotConnected
                } else {
                    AdapterError::Http(err.to_string())
                }
            })?;

        let status = response.status();
        if !status.is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AdapterError::ProviderError(format!(
                "HTTP {}: {}",
                status.as_u16(),
                error_body
            )));
        }

        let json: Value = response
            .json()
            .await
            .map_err(|err| AdapterError::ProviderError(format!("invalid JSON response: {err}")))?;

        Ok(Self::parse_model_tags(&json))
    }
}

#[async_trait]
impl ModelAdapter for OllamaAdapter {
    fn provider_id(&self) -> ProviderId {
        self.provider_id.clone()
    }

    fn model_id(&self) -> ModelId {
        self.model_id.clone()
    }

    async fn health_check(&self) -> AdapterHealth {
        let start = Instant::now();
        let url = self.tags_url();

        match self.client.get(&url).send().await {
            Ok(resp) => {
                let latency_ms = start.elapsed().as_millis() as u64;
                AdapterHealth {
                    provider_id: self.provider_id.clone(),
                    healthy: resp.status().is_success(),
                    message: if resp.status().is_success() {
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
        let url = self.chat_url();

        let mut body = serde_json::json!({
            "model": self.model_id.0,
            "messages": Self::request_messages(&request),
            "stream": false,
        });

        if let Some(tools) = Self::request_tools(&request) {
            body["tools"] = tools;
        }
        if let Some(ref schema) = request.response_schema {
            body["format"] = schema.clone();
        }

        let response = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|err| {
                if err.is_timeout() {
                    AdapterError::Timeout
                } else if err.is_connect() {
                    AdapterError::NotConnected
                } else {
                    AdapterError::Http(err.to_string())
                }
            })?;

        let status = response.status();
        let raw_headers = Self::collect_raw_headers(&response);
        if !status.is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AdapterError::ProviderError(format!(
                "HTTP {}: {}",
                status.as_u16(),
                error_body
            )));
        }

        let json: Value = response
            .json()
            .await
            .map_err(|err| AdapterError::ProviderError(format!("invalid JSON response: {err}")))?;

        Ok(Self::parse_chat_response(
            &request,
            json,
            raw_headers,
            start.elapsed().as_millis() as u64,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_model_list_json() {
        let json = serde_json::json!({
            "models": [
                {"name": "llama3.2"},
                {"name": "qwen3"},
                {"name": "codellama"}
            ]
        });

        let models = OllamaAdapter::parse_model_tags(&json);

        assert_eq!(models, vec!["llama3.2", "qwen3", "codellama"]);
    }

    #[test]
    fn test_parse_chat_response_json() {
        let request = ModelRequest {
            system: Some("system rule".to_string()),
            user: "say hi".to_string(),
            ..Default::default()
        };
        let json = serde_json::json!({
            "message": {
                "content": "hello from ollama"
            },
            "done_reason": "stop",
            "prompt_eval_count": 4,
            "eval_count": 6
        });

        let response = OllamaAdapter::parse_chat_response(&request, json, HashMap::new(), 42);

        assert_eq!(response.text, "hello from ollama");
        assert_eq!(response.finish_reason.as_deref(), Some("stop"));
        let usage = response.usage.unwrap();
        assert_eq!(usage.prompt_tokens, Some(4));
        assert_eq!(usage.completion_tokens, Some(6));
        assert_eq!(usage.total_tokens, Some(10));
    }

    #[test]
    fn test_parse_chat_response_estimates_usage_when_missing() {
        let request = ModelRequest {
            user: "estimate this response".to_string(),
            ..Default::default()
        };
        let json = serde_json::json!({
            "message": {
                "content": "estimated output"
            },
            "done_reason": "stop"
        });

        let response = OllamaAdapter::parse_chat_response(&request, json, HashMap::new(), 12);
        let usage = response.usage.unwrap();

        assert!(usage.prompt_tokens.unwrap() > 0);
        assert!(usage.completion_tokens.unwrap() > 0);
        assert!(usage.total_tokens.unwrap() > 0);
    }

    #[tokio::test]
    async fn test_unreachable_ollama_maps_to_clean_error() {
        let adapter = OllamaAdapter::new("ollama", "llama3.2", Some("http://127.0.0.1:9"));

        let err = adapter
            .complete(ModelRequest {
                user: "say hi".to_string(),
                ..Default::default()
            })
            .await
            .unwrap_err();

        assert!(matches!(err, AdapterError::NotConnected));
    }

    #[test]
    fn test_url_construction_avoids_double_api() {
        let adapter = OllamaAdapter::new("ollama", "llama3.2", Some("http://localhost:11434/api"));
        let default_adapter = OllamaAdapter::new("ollama", "llama3.2", None);

        assert_eq!(adapter.tags_url(), "http://localhost:11434/api/tags");
        assert_eq!(adapter.chat_url(), "http://localhost:11434/api/chat");
        assert_eq!(
            default_adapter.tags_url(),
            "http://localhost:11434/api/tags"
        );
    }
}
