use std::time::Instant;

use async_trait::async_trait;
use cortex_core::types::*;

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
        let url = format!("{}/models", self.base_url);

        match self
            .client
            .get(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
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
        let url = format!("{}/chat/completions", self.base_url);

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

        let mut body = serde_json::json!({
            "model": self.model_id.0,
            "messages": messages,
            "stream": false,
        });

        if let Some(max_tokens) = request.max_output_tokens {
            body["max_tokens"] = serde_json::json!(max_tokens);
        }
        if let Some(temp) = request.temperature {
            body["temperature"] = serde_json::json!(temp);
        }
        if let Some(ref tools) = request.tool_schemas {
            body["tools"] = tools.clone();
        }
        if let Some(ref schema) = request.response_schema {
            body["response_format"] = serde_json::json!({
                "type": "json_schema",
                "json_schema": schema,
            });
        }

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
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
        let mut raw_headers = std::collections::HashMap::new();
        for (name, value) in response.headers() {
            if let Ok(v) = value.to_str() {
                raw_headers.insert(name.to_string(), v.to_string());
            }
        }
        let parsed_rate_limits = parse_rate_limit_headers(&raw_headers);

        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(AdapterError::RateLimited {
                retry_after_secs: parsed_rate_limits.retry_after_secs,
            });
        }

        if !status.is_success() {
            let error_body = response.text().await.unwrap_or_default();
            return Err(AdapterError::Http(format!(
                "HTTP {}: {}",
                status.as_u16(),
                error_body
            )));
        }

        let json: serde_json::Value = response
            .json()
            .await
            .map_err(|e| AdapterError::Serialization(e.to_string()))?;

        let text = json["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let tool_calls = json["choices"][0]["message"]["tool_calls"].clone();
        let tool_calls =
            if tool_calls.is_null() || tool_calls.as_array().is_none_or(|a| a.is_empty()) {
                None
            } else {
                Some(tool_calls)
            };

        let usage = json["usage"].as_object().map(|u| ModelUsage {
            prompt_tokens: u.get("prompt_tokens").and_then(|v| v.as_u64()),
            completion_tokens: u.get("completion_tokens").and_then(|v| v.as_u64()),
            total_tokens: u.get("total_tokens").and_then(|v| v.as_u64()),
        });

        let finish_reason = json["choices"][0]["finish_reason"]
            .as_str()
            .map(|s| s.to_string());

        Ok(ModelResponse {
            text,
            tool_calls,
            usage,
            raw_headers: Some(raw_headers),
            finish_reason,
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    impl OpenAICompatibleAdapter {
        fn health_url(&self) -> String {
            format!("{}/models", self.base_url)
        }

        fn completion_url(&self) -> String {
            format!("{}/chat/completions", self.base_url)
        }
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
}
