use crate::types::{MatchmakerRole, TaskComplexity};

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRoleClassification {
    pub role: MatchmakerRole,
    pub complexity: TaskComplexity,
    pub confidence: f64,
    pub signals: Vec<String>,
}

pub fn classify_task(prompt_preview: &str, role_hint: Option<&str>) -> TaskRoleClassification {
    if let Some(hint) = role_hint {
        let role = MatchmakerRole::from_hint(hint);
        if !matches!(role, MatchmakerRole::Unknown) {
            return TaskRoleClassification {
                role,
                complexity: infer_complexity(prompt_preview, true, false),
                confidence: 0.95,
                signals: vec![format!("hint={hint}")],
            };
        }
    }

    let input = prompt_preview.to_ascii_lowercase();
    let mut signals = Vec::new();

    let high_risk = contains_any(&input, &["delete", "secret", "token", "credential"]);
    if high_risk {
        signals.push("high_risk_signal".to_string());
    }

    let role = if contains_any(&input, &["json schema", "invalid json", "repair schema"]) {
        signals.push("schema_keywords".to_string());
        MatchmakerRole::SchemaRepair
    } else if contains_any(&input, &["which file", "rank files", "where should i look"]) {
        signals.push("rank_file_keywords".to_string());
        MatchmakerRole::RankFiles
    } else if contains_any(&input, &["compress", "summarize context", "shorten"]) {
        signals.push("compression_keywords".to_string());
        MatchmakerRole::CompressContext
    } else if contains_any(&input, &["diff", "pr", "review patch"]) {
        signals.push("diff_keywords".to_string());
        MatchmakerRole::ReviewDiff
    } else if contains_any(&input, &["stacktrace", "error output", "extract errors"]) {
        signals.push("extract_error_keywords".to_string());
        MatchmakerRole::ExtractErrors
    } else if contains_any(&input, &["log", "ci", "build failed"]) {
        signals.push("log_keywords".to_string());
        MatchmakerRole::SummarizeLogs
    } else if high_risk {
        signals.push("safety_keywords".to_string());
        MatchmakerRole::SafetyCheck
    } else {
        signals.push("default_answer_simple".to_string());
        MatchmakerRole::AnswerSimple
    };

    let complexity = infer_complexity(prompt_preview, false, high_risk);
    let confidence = if matches!(role, MatchmakerRole::AnswerSimple) {
        0.45
    } else if high_risk {
        0.85
    } else {
        0.75
    };

    TaskRoleClassification {
        role,
        complexity,
        confidence,
        signals,
    }
}

fn contains_any(input: &str, terms: &[&str]) -> bool {
    terms.iter().any(|term| input.contains(term))
}

fn infer_complexity(prompt_preview: &str, from_hint: bool, high_risk: bool) -> TaskComplexity {
    if high_risk {
        return TaskComplexity::HighRisk;
    }

    let len = prompt_preview.chars().count();
    if from_hint {
        if len > 1200 {
            return TaskComplexity::Complex;
        }
        if len > 320 {
            return TaskComplexity::Medium;
        }
        return TaskComplexity::Simple;
    }

    if len > 1800 {
        TaskComplexity::Complex
    } else if len > 700 {
        TaskComplexity::Medium
    } else if len > 180 {
        TaskComplexity::Simple
    } else {
        TaskComplexity::Trivial
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_log_prompt_classified_correctly() {
        let result = classify_task("Debug this CI log and summarize root cause", None);
        assert!(matches!(result.role, MatchmakerRole::SummarizeLogs));
    }

    #[test]
    fn test_diff_prompt_classified_correctly() {
        let result = classify_task("Review this PR diff for regressions", None);
        assert!(matches!(result.role, MatchmakerRole::ReviewDiff));
    }

    #[test]
    fn test_schema_repair_prompt_classified_correctly() {
        let result = classify_task("Repair schema for invalid JSON payload", None);
        assert!(matches!(result.role, MatchmakerRole::SchemaRepair));
    }

    #[test]
    fn test_high_risk_prompt_flagged() {
        let result = classify_task("Delete secret token and rotate credential", None);
        assert!(matches!(result.complexity, TaskComplexity::HighRisk));
        assert!(
            result
                .signals
                .iter()
                .any(|signal| signal == "high_risk_signal")
        );
    }

    #[test]
    fn test_hint_overrides_classifier() {
        let result = classify_task(
            "Debug this CI log and summarize root cause",
            Some("schema_repair"),
        );
        assert!(matches!(result.role, MatchmakerRole::SchemaRepair));
        assert!(
            result
                .signals
                .iter()
                .any(|signal| signal == "hint=schema_repair")
        );
    }

    #[test]
    fn test_unknown_prompt_safe_default() {
        let result = classify_task("hello", None);
        assert!(matches!(result.role, MatchmakerRole::AnswerSimple));
        assert!(matches!(result.complexity, TaskComplexity::Trivial));
    }

    #[test]
    fn test_unknown_hint_falls_back_to_prompt_classification() {
        let result = classify_task("Review this PR diff for regressions", Some("not_a_role"));
        assert!(matches!(result.role, MatchmakerRole::ReviewDiff));
        assert!(
            result
                .signals
                .iter()
                .any(|signal| signal == "diff_keywords")
        );
    }
}
