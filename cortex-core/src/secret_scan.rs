use std::{collections::BTreeSet, ops::Range};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const REDACTED_SECRET_PLACEHOLDER: &str = "[REDACTED_SECRET]";

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SecretScanStatus {
    Clean,
    Blocked,
    Redacted,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum SecretMatchKind {
    OpenAiSkToken,
    GeminiAIzaToken,
    GitHubPat,
    PrivateKeyHeader,
    RsaPrivateKeyHeader,
    OpenAiApiKeyEnv,
    AnthropicApiKeyEnv,
    GroqApiKeyEnv,
    GeminiApiKeyEnv,
    CerebrasApiKeyEnv,
    OpenRouterApiKeyEnv,
    GenericApiKeyEnv,
    GenericSecretKeyEnv,
    AccessTokenEnv,
    AuthTokenEnv,
    PasswordEnv,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub struct SecretScanReport {
    pub status: SecretScanStatus,
    pub matched_kinds: Vec<SecretMatchKind>,
    pub redacted_preview: String,
    pub raw_secret_present: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretScanMode {
    Block,
    Redact,
}

#[derive(Debug, Clone)]
struct SecretRange {
    start: usize,
    end: usize,
    kinds: BTreeSet<SecretMatchKind>,
}

pub fn scan_text(input: &str, mode: SecretScanMode) -> SecretScanReport {
    let mut matches = Vec::new();
    matches.extend(find_prefixed_tokens(
        input,
        "sk-",
        16,
        is_token_char,
        SecretMatchKind::OpenAiSkToken,
    ));
    matches.extend(find_prefixed_tokens(
        input,
        "AIza",
        20,
        is_token_char,
        SecretMatchKind::GeminiAIzaToken,
    ));
    matches.extend(find_prefixed_tokens(
        input,
        "ghp_",
        20,
        is_github_pat_char,
        SecretMatchKind::GitHubPat,
    ));
    matches.extend(find_case_insensitive_spans(
        input,
        "BEGIN PRIVATE KEY",
        SecretMatchKind::PrivateKeyHeader,
    ));
    matches.extend(find_case_insensitive_spans(
        input,
        "BEGIN RSA PRIVATE KEY",
        SecretMatchKind::RsaPrivateKeyHeader,
    ));

    for (marker, kind) in [
        ("OPENAI_API_KEY=", SecretMatchKind::OpenAiApiKeyEnv),
        ("ANTHROPIC_API_KEY=", SecretMatchKind::AnthropicApiKeyEnv),
        ("GROQ_API_KEY=", SecretMatchKind::GroqApiKeyEnv),
        ("GEMINI_API_KEY=", SecretMatchKind::GeminiApiKeyEnv),
        ("CEREBRAS_API_KEY=", SecretMatchKind::CerebrasApiKeyEnv),
        ("OPENROUTER_API_KEY=", SecretMatchKind::OpenRouterApiKeyEnv),
        ("API_KEY=", SecretMatchKind::GenericApiKeyEnv),
        ("SECRET_KEY=", SecretMatchKind::GenericSecretKeyEnv),
        ("ACCESS_TOKEN=", SecretMatchKind::AccessTokenEnv),
        ("AUTH_TOKEN=", SecretMatchKind::AuthTokenEnv),
        ("PASSWORD=", SecretMatchKind::PasswordEnv),
    ] {
        matches.extend(find_assignment_spans(input, marker, kind));
    }

    let merged_ranges = merge_secret_ranges(matches);
    let matched_kinds = merged_ranges
        .iter()
        .flat_map(|range| range.kinds.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let raw_secret_present = !matched_kinds.is_empty();
    let status = if raw_secret_present {
        match mode {
            SecretScanMode::Block => SecretScanStatus::Blocked,
            SecretScanMode::Redact => SecretScanStatus::Redacted,
        }
    } else {
        SecretScanStatus::Clean
    };

    SecretScanReport {
        status,
        matched_kinds,
        redacted_preview: redact_ranges(input, &merged_ranges),
        raw_secret_present,
    }
}

fn find_prefixed_tokens(
    input: &str,
    prefix: &str,
    min_tail_len: usize,
    is_tail_char: fn(char) -> bool,
    kind: SecretMatchKind,
) -> Vec<(Range<usize>, SecretMatchKind)> {
    let mut results = Vec::new();
    let mut search_start = 0;
    while let Some(relative_index) = input[search_start..].find(prefix) {
        let start = search_start + relative_index;
        let end_after_prefix = start + prefix.len();
        if !is_left_boundary(input, start) {
            search_start = end_after_prefix;
            continue;
        }

        let mut end = end_after_prefix;
        let mut tail_len = 0;
        for ch in input[end_after_prefix..].chars() {
            if !is_tail_char(ch) {
                break;
            }
            end += ch.len_utf8();
            tail_len += 1;
        }

        if tail_len >= min_tail_len && is_right_boundary(input, end) {
            results.push((start..end, kind.clone()));
        }
        search_start = end_after_prefix;
    }
    results
}

fn find_case_insensitive_spans(
    input: &str,
    marker: &str,
    kind: SecretMatchKind,
) -> Vec<(Range<usize>, SecretMatchKind)> {
    let upper_input = input.to_ascii_uppercase();
    let upper_marker = marker.to_ascii_uppercase();
    let mut results = Vec::new();
    let mut search_start = 0;
    while let Some(relative_index) = upper_input[search_start..].find(&upper_marker) {
        let start = search_start + relative_index;
        let end = start + upper_marker.len();
        results.push((start..end, kind.clone()));
        search_start = end;
    }
    results
}

fn find_assignment_spans(
    input: &str,
    marker: &str,
    kind: SecretMatchKind,
) -> Vec<(Range<usize>, SecretMatchKind)> {
    let upper_input = input.to_ascii_uppercase();
    let upper_marker = marker.to_ascii_uppercase();
    let mut results = Vec::new();
    let mut search_start = 0;
    while let Some(relative_index) = upper_input[search_start..].find(&upper_marker) {
        let start = search_start + relative_index;
        let mut end = start + upper_marker.len();
        for ch in input[end..].chars() {
            if ch == '\n' || ch == '\r' {
                break;
            }
            if ch.is_whitespace() {
                break;
            }
            end += ch.len_utf8();
        }
        results.push((start..end, kind.clone()));
        search_start = end;
    }
    results
}

fn merge_secret_ranges(matches: Vec<(Range<usize>, SecretMatchKind)>) -> Vec<SecretRange> {
    let mut sorted_matches = matches;
    sorted_matches.sort_by(|(left, _), (right, _)| {
        left.start.cmp(&right.start).then(right.end.cmp(&left.end))
    });

    let mut merged: Vec<SecretRange> = Vec::new();
    for (range, kind) in sorted_matches {
        if let Some(last) = merged.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
            last.kinds.insert(kind);
            continue;
        }

        let mut kinds = BTreeSet::new();
        kinds.insert(kind);
        merged.push(SecretRange {
            start: range.start,
            end: range.end,
            kinds,
        });
    }
    merged
}

fn redact_ranges(input: &str, ranges: &[SecretRange]) -> String {
    if ranges.is_empty() {
        return input.to_string();
    }

    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    for range in ranges {
        output.push_str(&input[cursor..range.start]);
        output.push_str(REDACTED_SECRET_PLACEHOLDER);
        cursor = range.end;
    }
    output.push_str(&input[cursor..]);
    output
}

fn is_token_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

fn is_github_pat_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
}

fn is_left_boundary(input: &str, index: usize) -> bool {
    if index == 0 {
        return true;
    }
    input[..index]
        .chars()
        .next_back()
        .is_none_or(|ch| !is_token_char(ch))
}

fn is_right_boundary(input: &str, index: usize) -> bool {
    if index >= input.len() {
        return true;
    }
    input[index..]
        .chars()
        .next()
        .is_none_or(|ch| !is_token_char(ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_mode_detects_raw_sk_and_ai_za_tokens() {
        let input = "token sk-1234567890abcdefXYZ and AIza1234567890abcdefghijklmnop";
        let report = scan_text(input, SecretScanMode::Block);

        assert_eq!(report.status, SecretScanStatus::Blocked);
        assert!(report.raw_secret_present);
        assert!(
            report
                .matched_kinds
                .contains(&SecretMatchKind::OpenAiSkToken)
        );
        assert!(
            report
                .matched_kinds
                .contains(&SecretMatchKind::GeminiAIzaToken)
        );
        assert!(!report.redacted_preview.contains("sk-1234567890abcdefXYZ"));
        assert!(
            !report
                .redacted_preview
                .contains("AIza1234567890abcdefghijklmnop")
        );
    }

    #[test]
    fn redact_mode_redacts_assignment_markers_and_github_tokens() {
        let input = "OPENROUTER_API_KEY=sk-secret-value ghp_1234567890abcdefghijklmn";
        let report = scan_text(input, SecretScanMode::Redact);

        assert_eq!(report.status, SecretScanStatus::Redacted);
        assert!(report.raw_secret_present);
        assert!(
            report
                .matched_kinds
                .contains(&SecretMatchKind::OpenRouterApiKeyEnv)
        );
        assert!(report.matched_kinds.contains(&SecretMatchKind::GitHubPat));
        assert!(
            report
                .redacted_preview
                .contains(REDACTED_SECRET_PLACEHOLDER)
        );
        assert!(
            !report
                .redacted_preview
                .contains("ghp_1234567890abcdefghijklmn")
        );
    }

    #[test]
    fn clean_input_stays_clean() {
        let report = scan_text("normal dry-run preview", SecretScanMode::Redact);
        assert_eq!(report.status, SecretScanStatus::Clean);
        assert!(!report.raw_secret_present);
        assert!(report.matched_kinds.is_empty());
        assert_eq!(report.redacted_preview, "normal dry-run preview");
    }
}
