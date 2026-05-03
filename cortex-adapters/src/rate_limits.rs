use std::collections::HashMap;

use cortex_core::types::ModelResponse;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RateLimitHeaders {
    pub retry_after_secs: Option<u64>,
    pub remaining_requests: Option<u64>,
    pub remaining_tokens: Option<u64>,
    pub reset_requests_secs: Option<u64>,
    pub reset_tokens_secs: Option<u64>,
    pub limit_requests: Option<u64>,
    pub limit_tokens: Option<u64>,
    pub provider_specific: serde_json::Value,
}

pub fn parse_rate_limit_headers(headers: &HashMap<String, String>) -> RateLimitHeaders {
    let normalized: HashMap<String, String> = headers
        .iter()
        .map(|(k, v)| (k.to_lowercase(), v.clone()))
        .collect();
    let known_headers = [
        "retry-after",
        "x-ratelimit-remaining-requests",
        "x-ratelimit-remaining-tokens",
        "x-ratelimit-reset-requests",
        "x-ratelimit-reset-tokens",
        "x-ratelimit-limit-requests",
        "x-ratelimit-limit-tokens",
    ];

    let provider_specific = normalized
        .iter()
        .filter(|(key, _)| !known_headers.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), serde_json::json!(value)))
        .collect();

    RateLimitHeaders {
        retry_after_secs: parse_u64(&normalized, "retry-after"),
        remaining_requests: parse_u64(&normalized, "x-ratelimit-remaining-requests"),
        remaining_tokens: parse_u64(&normalized, "x-ratelimit-remaining-tokens"),
        reset_requests_secs: parse_u64(&normalized, "x-ratelimit-reset-requests"),
        reset_tokens_secs: parse_u64(&normalized, "x-ratelimit-reset-tokens"),
        limit_requests: parse_u64(&normalized, "x-ratelimit-limit-requests"),
        limit_tokens: parse_u64(&normalized, "x-ratelimit-limit-tokens"),
        provider_specific: serde_json::Value::Object(provider_specific),
    }
}

pub fn parse_model_response_rate_limits(response: &ModelResponse) -> RateLimitHeaders {
    response
        .raw_headers
        .as_ref()
        .map(parse_rate_limit_headers)
        .unwrap_or_default()
}

fn parse_u64(headers: &HashMap<String, String>, name: &str) -> Option<u64> {
    headers
        .get(name)
        .and_then(|value| value.parse::<u64>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(k: &str, v: &str) -> HashMap<String, String> {
        let mut m = HashMap::new();
        m.insert(k.to_string(), v.to_string());
        m
    }

    #[test]
    fn test_retry_after_seconds() {
        let headers = h("retry-after", "30");
        let rl = parse_rate_limit_headers(&headers);
        assert_eq!(rl.retry_after_secs, Some(30));
    }

    #[test]
    fn test_case_insensitive() {
        let headers = h("Retry-After", "15");
        let rl = parse_rate_limit_headers(&headers);
        assert_eq!(rl.retry_after_secs, Some(15));
    }

    #[test]
    fn test_ratelimit_headers() {
        let mut headers = HashMap::new();
        headers.insert("x-ratelimit-remaining-requests".into(), "42".into());
        headers.insert("x-ratelimit-limit-tokens".into(), "6000".into());
        headers.insert("x-ratelimit-reset-requests".into(), "60".into());
        let rl = parse_rate_limit_headers(&headers);
        assert_eq!(rl.remaining_requests, Some(42));
        assert_eq!(rl.limit_tokens, Some(6000));
        assert_eq!(rl.reset_requests_secs, Some(60));
        assert_eq!(rl.remaining_tokens, None);
    }

    #[test]
    fn test_missing_headers() {
        let headers = HashMap::new();
        let rl = parse_rate_limit_headers(&headers);
        assert!(rl.retry_after_secs.is_none());
        assert!(rl.remaining_requests.is_none());
    }

    #[test]
    fn test_invalid_numeric_values_are_ignored() {
        let mut headers = HashMap::new();
        headers.insert("Retry-After".into(), "later".into());
        headers.insert("X-RateLimit-Limit-Requests".into(), "many".into());
        headers.insert("X-Provider-Limit-Bucket".into(), "alpha".into());

        let rl = parse_rate_limit_headers(&headers);
        assert_eq!(rl.retry_after_secs, None);
        assert_eq!(rl.limit_requests, None);
        assert_eq!(
            rl.provider_specific["x-provider-limit-bucket"],
            serde_json::json!("alpha")
        );
    }
}
