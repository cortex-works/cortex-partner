use serde_json::Value;

pub const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";
pub const MAX_WARNING_CHARS: usize = 160;
pub const MAX_REASON_CHARS: usize = 160;
pub const MAX_WARNING_ITEMS: usize = 8;
pub const MAX_DIAGNOSTIC_CHARS: usize = 512;
pub const MAX_DIAGNOSTIC_ARRAY_ITEMS: usize = 64;

const PATTERN_REDACTED: &str = "[REDACTED_SECRET_PATTERN]";

fn is_sensitive_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

fn redact_prefixed_tokens(input: &str, prefix: &str, min_len: usize) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while index < input.len() {
        if input[index..].starts_with(prefix) {
            let start = index;
            let mut end = start + prefix.len();
            while end < input.len() {
                let mut iter = input[end..].chars();
                let Some(ch) = iter.next() else {
                    break;
                };
                if !is_sensitive_char(ch) {
                    break;
                }
                end += ch.len_utf8();
            }

            if end - start >= min_len {
                output.push_str(PATTERN_REDACTED);
                index = end;
                continue;
            }
        }

        let mut chars = input[index..].chars();
        let Some(ch) = chars.next() else {
            break;
        };
        output.push(ch);
        index += ch.len_utf8();
    }

    output
}

fn redact_bearer_tokens(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while index < input.len() {
        let remaining = &input[index..];
        let lower = remaining.to_ascii_lowercase();
        if lower.starts_with("bearer ") {
            output.push_str("Bearer ");
            index += "bearer ".len();

            let start = index;
            while index < input.len() {
                let mut chars = input[index..].chars();
                let Some(ch) = chars.next() else {
                    break;
                };
                if !(is_sensitive_char(ch) || ch == '.') {
                    break;
                }
                index += ch.len_utf8();
            }

            if index > start {
                output.push_str(PATTERN_REDACTED);
            }
            continue;
        }

        let mut chars = remaining.chars();
        let Some(ch) = chars.next() else {
            break;
        };
        output.push(ch);
        index += ch.len_utf8();
    }

    output
}

fn redact_key_value_patterns(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut index = 0;

    while index < input.len() {
        let remaining = &input[index..];
        let mut key_end = index;

        while key_end < input.len() {
            let mut chars = input[key_end..].chars();
            let Some(ch) = chars.next() else {
                break;
            };
            if !(ch.is_ascii_uppercase() || ch == '_' || ch.is_ascii_digit()) {
                break;
            }
            key_end += ch.len_utf8();
        }

        if key_end > index
            && key_end < input.len()
            && input[key_end..].starts_with('=')
            && input[index..key_end].chars().any(|ch| ch.is_ascii_alphabetic())
        {
            let mut value_end = key_end + 1;
            while value_end < input.len() {
                let mut chars = input[value_end..].chars();
                let Some(ch) = chars.next() else {
                    break;
                };
                if !(is_sensitive_char(ch) || ch == '.') {
                    break;
                }
                value_end += ch.len_utf8();
            }

            let value = &input[key_end + 1..value_end];
            if value.chars().count() >= 16 {
                output.push_str(&input[index..key_end]);
                output.push('=');
                output.push_str(PATTERN_REDACTED);
                index = value_end;
                continue;
            }
        }

        let mut chars = remaining.chars();
        let Some(ch) = chars.next() else {
            break;
        };
        output.push(ch);
        index += ch.len_utf8();
    }

    output
}

pub fn redact_sensitive_patterns(input: &str) -> String {
    let mut output = input.to_string();
    output = redact_prefixed_tokens(&output, "sk-", 20);
    output = redact_prefixed_tokens(&output, "ghp_", 20);
    output = redact_prefixed_tokens(&output, "github_pat_", 24);
    output = redact_prefixed_tokens(&output, "AIza", 20);
    output = redact_prefixed_tokens(&output, "xoxb-", 18);
    output = redact_bearer_tokens(&output);
    output = redact_key_value_patterns(&output);
    output
}

pub fn redact_secret_literals(input: &str) -> String {
    redact_sensitive_patterns(input).replace(SECRET_LITERAL, "[REDACTED_SECRET]")
}

pub fn cap_chars(input: &str, max_chars: usize) -> String {
    input.chars().take(max_chars).collect()
}

pub fn cap_and_redact(input: &str, max_chars: usize) -> String {
    cap_chars(&redact_secret_literals(input), max_chars)
}

pub fn sanitize_warnings(warnings: Vec<String>) -> Vec<String> {
    warnings
        .into_iter()
        .take(MAX_WARNING_ITEMS)
        .map(|warning| cap_and_redact(&warning, MAX_WARNING_CHARS))
        .collect()
}

pub fn sanitize_reason(reason: Option<String>) -> Option<String> {
    reason.map(|value| cap_and_redact(&value, MAX_REASON_CHARS))
}

pub fn sanitize_json_value(
    value: Value,
    max_chars: usize,
    max_array_items: usize,
) -> Value {
    match value {
        Value::String(text) => Value::String(cap_and_redact(&text, max_chars)),
        Value::Array(values) => Value::Array(
            values
                .into_iter()
                .take(max_array_items)
                .map(|item| sanitize_json_value(item, max_chars, max_array_items))
                .collect(),
        ),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, sanitize_json_value(item, max_chars, max_array_items)))
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redacts_openai_like_key() {
        let input = "token sk-1234567890abcdefghijklmnop";
        let output = redact_secret_literals(input);
        assert!(!output.contains("sk-1234567890abcdefghijklmnop"));
        assert!(output.contains(PATTERN_REDACTED));
    }

    #[test]
    fn test_redacts_github_token() {
        let input = "ghp_1234567890abcdefghijklmnop";
        let output = redact_secret_literals(input);
        assert!(!output.contains("ghp_1234567890abcdefghijklmnop"));
        assert!(output.contains(PATTERN_REDACTED));
    }

    #[test]
    fn test_redacts_google_ai_key() {
        let input = "AIza1234567890abcdefghijklmnop";
        let output = redact_secret_literals(input);
        assert!(!output.contains("AIza1234567890abcdefghijklmnop"));
        assert!(output.contains(PATTERN_REDACTED));
    }

    #[test]
    fn test_redacts_bearer_token() {
        let input = "Authorization: Bearer verylongtokenvalue1234567890";
        let output = redact_secret_literals(input);
        assert!(!output.contains("verylongtokenvalue1234567890"));
        assert!(output.contains("Bearer [REDACTED_SECRET_PATTERN]"));
    }

    #[test]
    fn test_redacts_generic_key_value_pattern() {
        let input = "API_KEY=1234567890abcdefghijklmnop";
        let output = redact_secret_literals(input);
        assert_eq!(output, "API_KEY=[REDACTED_SECRET_PATTERN]");
    }

    #[test]
    fn test_normal_short_text_not_over_redacted() {
        let input = "status ok; token none";
        let output = redact_secret_literals(input);
        assert_eq!(output, input);
    }

    #[test]
    fn test_secret_literal_is_redacted() {
        let input = format!("prefix {} suffix", SECRET_LITERAL);
        let output = redact_secret_literals(&input);
        assert!(!output.contains(SECRET_LITERAL));
        assert!(output.contains("[REDACTED_SECRET]"));
    }
}
