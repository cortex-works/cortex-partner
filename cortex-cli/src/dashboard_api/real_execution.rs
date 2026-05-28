use crate::reliability::CostProfile;

const DEFAULT_DASHBOARD_PROVIDER: &str = "groq";
const DEFAULT_GROQ_MODEL: &str = "llama-3.1-8b-instant";

#[derive(Debug, Clone)]
pub struct DashboardExecutionTarget {
    pub requested_provider_id: String,
    pub execution_provider_id: String,
    pub model_id: String,
    pub model_overridden: bool,
    pub cost_profile: CostProfile,
}

pub fn resolve_dashboard_execution_target(
    provider_id: Option<&str>,
    model_id: Option<&str>,
) -> DashboardExecutionTarget {
    let requested_provider_id = provider_id
        .filter(|provider| !provider.trim().is_empty())
        .unwrap_or(DEFAULT_DASHBOARD_PROVIDER)
        .to_string();
    let model_override = model_id.filter(|model| !model.trim().is_empty());
    let model_overridden = model_override.is_some();
    let resolved_model_id = model_override
        .unwrap_or_else(|| default_dashboard_model(&requested_provider_id))
        .to_string();
    let execution_provider_id = normalize_execution_provider(&requested_provider_id).to_string();
    let cost_profile = CostProfile::for_provider(&requested_provider_id, &resolved_model_id);

    DashboardExecutionTarget {
        requested_provider_id,
        execution_provider_id,
        model_id: resolved_model_id,
        model_overridden,
        cost_profile,
    }
}

fn normalize_execution_provider(provider_id: &str) -> &str {
    match provider_id {
        "ollama" => "ollama_local",
        other => other,
    }
}

fn default_dashboard_model(provider_id: &str) -> &'static str {
    match provider_id {
        "ollama" | "ollama_local" => "qwen3.5:4b",
        "gemini" => "gemini-2.5-flash-lite",
        "cerebras" => "llama3.1-8b",
        "openrouter" => "google/gemini-2.5-flash-lite",
        _ => DEFAULT_GROQ_MODEL,
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_dashboard_execution_target;

    #[test]
    fn target_defaults_to_groq() {
        let target = resolve_dashboard_execution_target(None, None);

        assert_eq!(target.requested_provider_id, "groq");
        assert_eq!(target.execution_provider_id, "groq");
        assert_eq!(target.model_id, "llama-3.1-8b-instant");
        assert!(!target.model_overridden);
        assert_eq!(target.cost_profile.provider_id, "groq");
    }

    #[test]
    fn target_normalizes_ollama_execution_provider() {
        let target = resolve_dashboard_execution_target(Some("ollama"), None);

        assert_eq!(target.requested_provider_id, "ollama");
        assert_eq!(target.execution_provider_id, "ollama_local");
        assert_eq!(target.model_id, "qwen3.5:4b");
    }

    #[test]
    fn target_preserves_explicit_model_override() {
        let target = resolve_dashboard_execution_target(Some("gemini"), Some("custom-model"));

        assert_eq!(target.requested_provider_id, "gemini");
        assert_eq!(target.execution_provider_id, "gemini");
        assert_eq!(target.model_id, "custom-model");
        assert!(target.model_overridden);
    }
}
