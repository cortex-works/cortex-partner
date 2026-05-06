use crate::{limits::LimitOracle, registry::ProviderRegistry, types::*};

pub struct RouteBrain;

impl RouteBrain {
    pub fn select_candidates(
        registry: &ProviderRegistry,
        oracle: &LimitOracle,
        estimated_input_tokens: u64,
        estimated_output_tokens: u64,
        policy: &RoutePolicy,
    ) -> Vec<ProviderScore> {
        let mut scores: Vec<ProviderScore> = vec![];

        for config in registry.enabled_providers() {
            for model in &config.models {
                let decision = oracle.can_dispatch(
                    registry,
                    &config.provider_id,
                    estimated_input_tokens,
                    estimated_output_tokens,
                );

                if !decision.allowed {
                    continue;
                }

                // Check model-level context window (model limit is authoritative)
                if let Some(ctx_win) = model.context_window()
                    && estimated_input_tokens + estimated_output_tokens > ctx_win
                {
                    continue;
                }

                let quota_remaining = Self::quota_remaining_pct(registry, &config.provider_id);
                let failure_rate = registry
                    .get_runtime(&config.provider_id)
                    .map(|rt| {
                        if rt.observed.consecutive_failures > 0 {
                            0.5
                        } else {
                            0.0
                        }
                    })
                    .unwrap_or(0.0);

                let mut score = 0.0;

                // Base score from class
                score += match (policy, &config.class) {
                    (RoutePolicy::FreeFirst, ProviderClass::FreeCloud) => 100.0,
                    (RoutePolicy::FreeFirst, ProviderClass::Local) => 80.0,
                    (RoutePolicy::FreeFirst, ProviderClass::CheapCloud) => 60.0,
                    (RoutePolicy::LocalFirst, ProviderClass::Local) => 100.0,
                    (RoutePolicy::LocalFirst, ProviderClass::FreeCloud) => 80.0,
                    (RoutePolicy::LocalFirst, ProviderClass::CheapCloud) => 60.0,
                    (RoutePolicy::PrivacyFirst, ProviderClass::Local) => 100.0,
                    (RoutePolicy::PrivacyFirst, ProviderClass::FreeCloud) => 50.0,
                    (RoutePolicy::Fastest, ProviderClass::FreeCloud) => 80.0,
                    (RoutePolicy::Fastest, ProviderClass::Local) => 70.0,
                    _ => match &config.class {
                        ProviderClass::FreeCloud => 100.0,
                        ProviderClass::Local => 90.0,
                        ProviderClass::CheapCloud => 70.0,
                        ProviderClass::Cli => 60.0,
                        ProviderClass::Premium => 50.0,
                    },
                };

                // Bonus for remaining quota
                score += quota_remaining * 20.0;

                // Penalty for failures
                score -= failure_rate * 30.0;

                // Bonus for matching task tags (simplified)
                if model.supports_tools {
                    score += 10.0;
                }

                scores.push(ProviderScore {
                    provider_id: config.provider_id.clone(),
                    model_id: model.model_id.clone(),
                    score,
                    quota_remaining_pct: quota_remaining,
                    latencies_ms: vec![],
                    failure_rate,
                });
            }
        }

        // Sort by score descending
        scores.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        scores
    }

    fn quota_remaining_pct(registry: &ProviderRegistry, provider_id: &ProviderId) -> f64 {
        let eff = registry.effective_limits(provider_id);
        let rt = registry.get_runtime(provider_id);

        let rpm_usage = rt.map(|r| r.observed.rpm_usage).unwrap_or(0);
        let rpd_usage = rt.map(|r| r.observed.rpd_usage).unwrap_or(0);

        let rpm_pct = eff
            .requests_per_minute
            .map(|limit| {
                if limit == 0 {
                    1.0
                } else {
                    1.0 - (rpm_usage as f64 / limit as f64)
                }
            })
            .unwrap_or(1.0);

        let rpd_pct = eff
            .requests_per_day
            .map(|limit| {
                if limit == 0 {
                    1.0
                } else {
                    1.0 - (rpd_usage as f64 / limit as f64)
                }
            })
            .unwrap_or(1.0);

        rpm_pct.min(rpd_pct).max(0.0)
    }
}

trait ModelContext {
    fn context_window(&self) -> Option<u64>;
}

impl ModelContext for ModelConfig {
    fn context_window(&self) -> Option<u64> {
        self.limits.context_window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> ProviderRegistry {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![
            ProviderConfig {
                provider_id: ProviderId::new("free-prov"),
                kind: ProviderKind::OpenAiCompatible,
                class: ProviderClass::FreeCloud,
                display_name: "Free Provider".into(),
                base_url: Some("http://localhost".into()),
                api_key_env: None,
                models: vec![
                    ModelConfig {
                        model_id: ModelId::new("small-model"),
                        kind: ProviderKind::OpenAiCompatible,
                        class: ProviderClass::FreeCloud,
                        limits: LimitConfig {
                            context_window: Some(4096),
                            ..Default::default()
                        },
                        supports_tools: true,
                        tags: vec![],
                        metadata: Default::default(),
                    },
                    ModelConfig {
                        model_id: ModelId::new("large-model"),
                        kind: ProviderKind::OpenAiCompatible,
                        class: ProviderClass::FreeCloud,
                        limits: LimitConfig {
                            context_window: Some(1048576),
                            ..Default::default()
                        },
                        supports_tools: true,
                        tags: vec![],
                        metadata: Default::default(),
                    },
                ],
                limits: LimitConfig {
                    requests_per_minute: Some(30),
                    requests_per_day: Some(50),
                    context_window: Some(1048576),
                    max_output_tokens: Some(2048),
                    max_parallel: Some(1),
                    ..Default::default()
                },
                privacy_tags: vec![],
                enabled: true,
                user_configurable: true,
                free_first: false,
                requires_api_key: true,
                safe_for_alpha_probe: false,
                probe_model: None,
                metadata: Default::default(),
            },
            ProviderConfig {
                provider_id: ProviderId::new("local-prov"),
                kind: ProviderKind::LocalOllama,
                class: ProviderClass::Local,
                display_name: "Local Provider".into(),
                base_url: Some("http://127.0.0.1:11434".into()),
                api_key_env: None,
                models: vec![ModelConfig {
                    model_id: ModelId::new("llama3"),
                    kind: ProviderKind::LocalOllama,
                    class: ProviderClass::Local,
                    limits: LimitConfig {
                        context_window: Some(32000),
                        max_parallel: Some(1),
                        ..Default::default()
                    },
                    supports_tools: false,
                    tags: vec![],
                    metadata: Default::default(),
                }],
                limits: LimitConfig {
                    context_window: Some(32000),
                    max_parallel: Some(1),
                    ..Default::default()
                },
                privacy_tags: vec![],
                enabled: true,
                user_configurable: true,
                free_first: false,
                requires_api_key: true,
                safe_for_alpha_probe: false,
                probe_model: None,
                metadata: Default::default(),
            },
        ]);
        reg
    }

    #[test]
    fn test_auto_policy_prefers_free() {
        let reg = setup();
        let oracle = LimitOracle::new();
        let candidates = RouteBrain::select_candidates(&reg, &oracle, 100, 200, &RoutePolicy::Auto);
        assert!(!candidates.is_empty());
        assert_eq!(candidates[0].provider_id, ProviderId::new("free-prov"));
    }

    #[test]
    fn test_local_first_policy_prefers_local() {
        let reg = setup();
        let oracle = LimitOracle::new();
        let candidates =
            RouteBrain::select_candidates(&reg, &oracle, 100, 200, &RoutePolicy::LocalFirst);
        assert!(!candidates.is_empty());
        assert_eq!(candidates[0].provider_id, ProviderId::new("local-prov"));
    }

    #[test]
    fn test_skips_unavailable() {
        let mut reg = setup();
        reg.disable_provider(&ProviderId::new("free-prov"));
        let oracle = LimitOracle::new();
        let candidates = RouteBrain::select_candidates(&reg, &oracle, 100, 200, &RoutePolicy::Auto);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].provider_id, ProviderId::new("local-prov"));
    }

    #[test]
    fn test_model_level_context_skips_small_model() {
        let reg = setup();
        let oracle = LimitOracle::new();
        // 5000 tokens - small-model has only 4096 context, so it should be skipped
        // but large-model has 1M context, so it should be included
        let candidates =
            RouteBrain::select_candidates(&reg, &oracle, 5000, 100, &RoutePolicy::Auto);
        // small-model should be filtered out, large-model should remain
        let has_small = candidates
            .iter()
            .any(|c| c.model_id == ModelId::new("small-model"));
        let has_large = candidates
            .iter()
            .any(|c| c.model_id == ModelId::new("large-model"));
        assert!(!has_small, "small-model should be excluded due to context");
        assert!(has_large, "large-model should still be included");
    }
}
