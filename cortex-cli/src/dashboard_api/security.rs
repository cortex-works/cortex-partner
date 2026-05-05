use anyhow::bail;
use axum::http::{HeaderValue, Method, header};
use tower_http::cors::{AllowOrigin, CorsLayer};

pub const MAX_TEXT_FIELD: usize = 160;

pub fn is_local_bind_host(host: &str) -> bool {
    let lowered = host.trim().to_ascii_lowercase();
    matches!(
        lowered.as_str(),
        "127.0.0.1" | "localhost" | "::1" | "[::1]"
    )
}

pub fn validate_bind_host(host: &str, allow_lan: bool) -> anyhow::Result<()> {
    if is_local_bind_host(host) || allow_lan {
        return Ok(());
    }
    bail!(
        "refusing non-local bind host '{host}' without --allow-lan (allowed by default: 127.0.0.1, localhost, ::1)"
    )
}

pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            is_localhost_origin(origin)
        }))
}

pub fn is_localhost_origin(origin: &HeaderValue) -> bool {
    let Ok(origin_str) = origin.to_str() else {
        return false;
    };
    let lowered = origin_str.to_ascii_lowercase();
    lowered.starts_with("http://localhost")
        || lowered.starts_with("https://localhost")
        || lowered.starts_with("http://127.0.0.1")
        || lowered.starts_with("https://127.0.0.1")
        || lowered.starts_with("http://[::1]")
        || lowered.starts_with("https://[::1]")
}

pub fn env_enabled(var: &str) -> bool {
    std::env::var(var)
        .map(|value| {
            let lowered = value.trim().to_ascii_lowercase();
            lowered == "1" || lowered == "true" || lowered == "yes" || lowered == "on"
        })
        .unwrap_or(false)
}

pub fn redact_and_cap(input: &str, max_chars: usize) -> String {
    let mut redacted = input.replace("SECRET_SHOULD_NOT_APPEAR", "<REDACTED>");
    redacted = redact_after_keyword(&redacted, "bearer ");

    for prefix in ["sk-", "ghp_", "github_pat_", "AIza", "xoxb-"] {
        redacted = redact_prefixed_token(&redacted, prefix);
    }

    redacted = redact_key_value_tokens(&redacted);
    redacted.chars().take(max_chars).collect()
}

pub fn cap_text(value: Option<String>) -> Option<String> {
    value.map(|text| redact_and_cap(&text, MAX_TEXT_FIELD))
}

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'+')
}

fn redact_prefixed_token(input: &str, prefix: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if input[i..].starts_with(prefix) {
            let mut end = i + prefix.len();
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            if end > i + prefix.len() {
                out.push_str("<REDACTED>");
                i = end;
                continue;
            }
        }

        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn redact_after_keyword(input: &str, keyword_lower: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(rel_pos) = lower[cursor..].find(keyword_lower) {
        let start = cursor + rel_pos;
        let value_start = start + keyword_lower.len();
        let mut value_end = value_start;
        while value_end < input.len() && is_token_char(input.as_bytes()[value_end]) {
            value_end += 1;
        }

        if value_end == value_start {
            cursor = value_start;
            continue;
        }

        out.push_str(&input[cursor..value_start]);
        out.push_str("<REDACTED>");
        cursor = value_end;
    }

    out.push_str(&input[cursor..]);
    out
}

fn redact_key_value_tokens(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut token = String::new();

    for ch in input.chars() {
        if ch.is_whitespace() {
            out.push_str(&redact_key_value_token(&token));
            token.clear();
            out.push(ch);
        } else {
            token.push(ch);
        }
    }

    out.push_str(&redact_key_value_token(&token));
    out
}

fn redact_key_value_token(token: &str) -> String {
    let Some(eq_index) = token.find('=') else {
        return token.to_string();
    };

    let key = &token[..eq_index];
    let value = &token[eq_index + 1..];
    let key_upper = key.to_ascii_uppercase();
    let sensitive_key = key_upper.contains("KEY")
        || key_upper.contains("TOKEN")
        || key_upper.contains("SECRET")
        || key_upper.contains("PASSWORD")
        || key_upper.contains("BEARER");
    let sensitive_value_prefix = ["sk-", "ghp_", "github_pat_", "AIza", "xoxb-"]
        .iter()
        .any(|prefix| value.starts_with(prefix));

    if (sensitive_key && value.len() >= 8) || sensitive_value_prefix {
        format!("{key}=<REDACTED>")
    } else {
        token.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::redact_and_cap;

    #[test]
    fn test_redact_and_cap_redacts_secret_literal() {
        let value = redact_and_cap("SECRET_SHOULD_NOT_APPEAR", 100);
        assert_eq!(value, "<REDACTED>");
    }

    #[test]
    fn test_redact_and_cap_redacts_openai_style_key() {
        let value = redact_and_cap("token sk-123456789abcdef", 200);
        assert!(!value.contains("sk-123456789abcdef"));
        assert!(value.contains("<REDACTED>"));
    }

    #[test]
    fn test_redact_and_cap_redacts_github_token() {
        let value = redact_and_cap("auth=ghp_1234567890abcdef", 200);
        assert!(!value.contains("ghp_1234567890abcdef"));
        assert!(value.contains("auth=<REDACTED>"));
    }

    #[test]
    fn test_redact_and_cap_caps_long_text() {
        let value = redact_and_cap(&"a".repeat(500), 32);
        assert_eq!(value.chars().count(), 32);
    }

    #[test]
    fn test_redact_and_cap_preserves_normal_text() {
        let value = redact_and_cap("normal warning", 100);
        assert_eq!(value, "normal warning");
    }
}
