use std::time::Instant;

use async_trait::async_trait;
use cortex_core::types::*;

use crate::traits::{AdapterError, ModelAdapter};

pub struct OllamaAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    base_url: String,
    client: reqwest::Client,
}

impl OllamaAdapter {
    pub fn new(provider_id: &str, model_id: &str, base_url: Option<&str>) -> Self {
        let base = base_url
            .unwrap_or("http://127.0.0.1:11434")
            .trim_end_matches('/')
            .to_string();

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
        let url = format!("{}/api/tags", self.base_url);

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
        let url = format!("{}/api/chat", self.base_url);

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

        if let Some(ref tools) = request.tool_schemas {
            // TODO: Ollama tool-calling loop
            body["tools"] = tools.clone();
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
            .map_err(|e| {
                if e.is_timeout() {
                    AdapterError::Timeout
                } else {
                    AdapterError::Http(e.to_string())
                }
            })?;

        let status = response.status();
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

        let text = json["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let tool_calls = json["message"]["tool_calls"].clone();
        let tool_calls =
            if tool_calls.is_null() || tool_calls.as_array().is_none_or(|a| a.is_empty()) {
                None
            } else {
                Some(tool_calls)
            };

        Ok(ModelResponse {
            text,
            tool_calls,
            usage: None, // Ollama doesn't always return token counts
            raw_headers: None,
            finish_reason: Some(json["done_reason"].as_str().unwrap_or("stop").to_string()),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }
}
