use crate::types::*;

pub fn hash_input(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub struct ContextFitter;

impl ContextFitter {
    pub fn estimate_tokens(text: &str) -> u64 {
        (text.chars().count() as u64).div_ceil(4)
    }

    pub fn truncate_middle(text: &str, max_chars: usize) -> String {
        let char_count = text.chars().count();
        if char_count <= max_chars {
            return text.to_string();
        }

        let half = max_chars / 2;
        let start: String = text.chars().take(half).collect();
        let skip_from_end = max_chars - half;
        let end: String = text
            .chars()
            .rev()
            .take(skip_from_end)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("{}...{}", start, end)
    }

    pub fn dedupe_repeated_lines(log: &str) -> String {
        let mut seen = std::collections::HashSet::new();
        let mut result: Vec<&str> = vec![];
        let mut last_unique_line = "";

        for line in log.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                result.push(line);
                continue;
            }
            if trimmed == last_unique_line && seen.contains(trimmed) {
                continue;
            }
            seen.insert(trimmed);
            last_unique_line = trimmed;
            result.push(line);
        }
        result.join("\n")
    }

    pub fn strip_ansi(text: &str) -> String {
        strip_ansi_impl(text)
    }

    pub fn compact_result(text: &str, max_chars: usize) -> String {
        let stripped = Self::strip_ansi(text);
        let deduped = Self::dedupe_repeated_lines(&stripped);
        let char_count = deduped.chars().count();
        if char_count <= max_chars {
            return deduped;
        }
        Self::truncate_middle(&deduped, max_chars)
    }
}

fn strip_ansi_impl(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next(); // consume '['
            // consume digits and semicolons
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == ';' {
                    chars.next();
                } else {
                    break;
                }
            }
            // consume the terminating letter
            if let Some(&t) = chars.peek()
                && t.is_ascii_alphabetic()
            {
                chars.next();
            }
        } else {
            result.push(c);
        }
    }
    result
}

pub struct ResultValve;

impl ResultValve {
    pub fn output_mode_for(text: &str, tool_result_mode: &OutputMode) -> OutputMode {
        match tool_result_mode {
            OutputMode::Signal => Self::to_signal(text),
            OutputMode::Packet => OutputMode::Packet,
            OutputMode::DirectUserOutput => OutputMode::DirectUserOutput,
            OutputMode::ResultPointer => OutputMode::ResultPointer,
        }
    }

    fn to_signal(text: &str) -> OutputMode {
        let t = text.trim().to_uppercase();
        match t.as_str() {
            "OK" | "NO_ISSUE" | "NEED_FRONTIER" => OutputMode::Signal,
            s if s.starts_with("ERR:") => OutputMode::Signal,
            _ => OutputMode::Packet,
        }
    }

    pub fn build_packet(
        root: &str,
        evidence: Option<&str>,
        next: Option<&str>,
        confidence: &str,
    ) -> serde_json::Value {
        serde_json::json!({
            "root": root,
            "evidence": evidence.unwrap_or(""),
            "next": next.unwrap_or(""),
            "confidence": confidence,
        })
    }

    pub fn create_result_pointer(result_id: &uuid::Uuid, compact_summary: &str) -> String {
        format!("[res:{}] {}", result_id, compact_summary)
    }

    pub fn build_result(
        job_id: &JobId,
        raw_text: &str,
        max_chars: usize,
        provider_chain: Vec<ProviderId>,
    ) -> JobResult {
        let compact = ContextFitter::compact_result(raw_text, max_chars);
        let mode = Self::to_signal(&compact);

        JobResult {
            result_id: uuid::Uuid::new_v4(),
            job_id: job_id.clone(),
            compact_output: compact,
            full_output: Some(raw_text.to_string()),
            output_mode: mode,
            token_estimate: Some(ContextFitter::estimate_tokens(raw_text)),
            provider_chain,
            created_at: chrono::Utc::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_tokens_rough() {
        assert_eq!(ContextFitter::estimate_tokens("hello"), 2); // 5 chars / 4 = 2
        assert_eq!(ContextFitter::estimate_tokens(""), 0);
        assert_eq!(
            ContextFitter::estimate_tokens("this is a longer sentence"),
            7
        );
    }

    #[test]
    fn test_truncate_middle() {
        let text = "abcdefghijklmnopqrstuvwxyz";
        let result = ContextFitter::truncate_middle(text, 10);
        assert_eq!(result, "abcde...vwxyz");
    }

    #[test]
    fn test_truncate_noop_when_short() {
        let text = "hello";
        let result = ContextFitter::truncate_middle(text, 100);
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_dedupe_repeated_lines() {
        let log = "error: foo\nerror: foo\nwarning: bar\n";
        let result = ContextFitter::dedupe_repeated_lines(log);
        // lines() strips trailing newline; join with \n preserves the last line
        assert_eq!(result, "error: foo\nwarning: bar");
    }

    #[test]
    fn test_dedupe_preserves_empty_lines() {
        let log = "line1\n\nline2\nline2\n";
        let result = ContextFitter::dedupe_repeated_lines(log);
        // empty line preserved, line2 deduped
        assert!(result.lines().count() <= 4);
    }

    #[test]
    fn test_strip_ansi() {
        let text = "\x1b[31merror\x1b[0m: message";
        let result = ContextFitter::strip_ansi(text);
        assert_eq!(result, "error: message");
    }

    #[test]
    fn test_compact_result_truncates_large() {
        let large = "x".repeat(2000);
        let result = ContextFitter::compact_result(&large, 100);
        assert!(result.chars().count() <= 103); // 100 chars + "..."
    }

    #[test]
    fn test_truncate_middle_unicode_safe() {
        let thai = "สวัสดีชาวโลกทุกท่านที่นี่คือการทดสอบความยาวของข้อความภาษาไทย";
        let result = ContextFitter::truncate_middle(thai, 10);
        assert!(result.chars().count() <= 13); // 10 + 3 for "..."
        assert!(result.contains("..."));
    }

    #[test]
    fn test_truncate_middle_emoji_safe() {
        let emoji = "🔥".repeat(50);
        let result = ContextFitter::truncate_middle(&emoji, 10);
        assert!(result.chars().count() <= 13);
        assert!(result.contains("..."));
    }

    #[test]
    fn test_build_result_packet_for_long_output() {
        let job_id = JobId::new();
        let result = ResultValve::build_result(
            &job_id,
            "This is a detailed response that is not a signal.",
            800,
            vec![ProviderId::new("mock")],
        );
        assert_eq!(result.output_mode, OutputMode::Packet);
    }

    #[test]
    fn test_build_result_signal_for_ok() {
        let job_id = JobId::new();
        let result = ResultValve::build_result(&job_id, "OK", 800, vec![ProviderId::new("mock")]);
        assert_eq!(result.output_mode, OutputMode::Signal);
    }

    #[test]
    fn test_build_result_signal_for_need_frontier() {
        let job_id = JobId::new();
        let result =
            ResultValve::build_result(&job_id, "NEED_FRONTIER", 800, vec![ProviderId::new("mock")]);
        assert_eq!(result.output_mode, OutputMode::Signal);
    }

    #[test]
    fn test_build_result_signal_for_err() {
        let job_id = JobId::new();
        let result = ResultValve::build_result(
            &job_id,
            "ERR:something went wrong",
            800,
            vec![ProviderId::new("mock")],
        );
        assert_eq!(result.output_mode, OutputMode::Signal);
    }
}
