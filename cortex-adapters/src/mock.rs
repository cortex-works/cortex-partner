use std::time::Instant;

use async_trait::async_trait;
use cortex_core::{types::*, valve::ContextFitter};

use crate::traits::{AdapterError, ModelAdapter};

pub struct MockAdapter {
    provider_id: ProviderId,
    model_id: ModelId,
    response_text: String,
    should_fail: bool,
    latency_ms: u64,
}

impl MockAdapter {
    pub fn new(provider_id: &str, model_id: &str) -> Self {
        Self {
            provider_id: ProviderId::new(provider_id),
            model_id: ModelId::new(model_id),
            response_text: String::new(),
            should_fail: false,
            latency_ms: 10,
        }
    }

    pub fn with_response(mut self, text: impl Into<String>) -> Self {
        self.response_text = text.into();
        self
    }

    pub fn with_failure(mut self) -> Self {
        self.should_fail = true;
        self
    }

    pub fn with_latency(mut self, ms: u64) -> Self {
        self.latency_ms = ms;
        self
    }
}

#[async_trait]
impl ModelAdapter for MockAdapter {
    fn provider_id(&self) -> ProviderId {
        self.provider_id.clone()
    }

    fn model_id(&self) -> ModelId {
        self.model_id.clone()
    }

    async fn health_check(&self) -> AdapterHealth {
        AdapterHealth {
            provider_id: self.provider_id.clone(),
            healthy: !self.should_fail,
            message: if self.should_fail {
                "mock failure".to_string()
            } else {
                "mock ok".to_string()
            },
            latency_ms: self.latency_ms,
        }
    }

    async fn complete(&self, request: ModelRequest) -> Result<ModelResponse, AdapterError> {
        let start = Instant::now();

        if self.should_fail {
            return Err(AdapterError::ModelError("mock failure".to_string()));
        }

        let text = if self.response_text.is_empty() {
            let preview = ContextFitter::compact_result(&request.user, 80);
            format!("Mock response to: {}", preview)
        } else {
            self.response_text.clone()
        };

        let elapsed = start.elapsed().as_millis() as u64 + self.latency_ms;

        Ok(ModelResponse {
            text,
            tool_calls: None,
            usage: Some(ModelUsage {
                prompt_tokens: Some(10),
                completion_tokens: Some(20),
                total_tokens: Some(30),
            }),
            raw_headers: None,
            finish_reason: Some("stop".to_string()),
            latency_ms: elapsed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_health_check() {
        let adapter = MockAdapter::new("mock", "mock-model");
        let health = adapter.health_check().await;
        assert!(health.healthy);
        assert_eq!(health.provider_id, ProviderId::new("mock"));
    }

    #[tokio::test]
    async fn test_mock_complete() {
        let adapter = MockAdapter::new("mock", "mock-model").with_response("Hello from mock");
        let req = ModelRequest {
            user: "test question".into(),
            ..Default::default()
        };
        let resp = adapter.complete(req).await.unwrap();
        assert_eq!(resp.text, "Hello from mock");
        assert_eq!(resp.finish_reason, Some("stop".to_string()));
    }

    #[tokio::test]
    async fn test_mock_failure() {
        let adapter = MockAdapter::new("mock", "mock-model").with_failure();
        let req = ModelRequest {
            user: "test question".into(),
            ..Default::default()
        };
        let resp = adapter.complete(req).await;
        assert!(resp.is_err());
    }

    #[tokio::test]
    async fn test_mock_raw_response() {
        let adapter = MockAdapter::new("mock", "mock-model");
        let req = ModelRequest {
            user: "What is the answer?".into(),
            ..Default::default()
        };
        let resp = adapter.complete(req).await.unwrap();
        assert!(resp.text.contains("Mock response"));
        assert!(resp.usage.is_some());
    }
}
