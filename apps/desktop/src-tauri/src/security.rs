use serde_json::Value;

pub const SECRET_LITERAL: &str = "SECRET_SHOULD_NOT_APPEAR";
pub const MAX_WARNING_CHARS: usize = 160;
pub const MAX_REASON_CHARS: usize = 160;
pub const MAX_WARNING_ITEMS: usize = 8;
pub const MAX_DIAGNOSTIC_CHARS: usize = 512;
pub const MAX_DIAGNOSTIC_ARRAY_ITEMS: usize = 64;

pub fn redact_secret_literals(input: &str) -> String {
    input.replace(SECRET_LITERAL, "[REDACTED_SECRET]")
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
