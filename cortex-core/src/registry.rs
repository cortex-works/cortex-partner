use std::collections::HashMap;

use crate::types::*;

pub struct ProviderRegistry {
    providers: HashMap<ProviderId, ProviderConfig>,
    models: HashMap<(ProviderId, ModelId), ModelConfig>,
    runtime: HashMap<ProviderId, ProviderRuntime>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            models: HashMap::new(),
            runtime: HashMap::new(),
        }
    }

    pub fn load_configs(&mut self, configs: Vec<ProviderConfig>) {
        for config in configs {
            let pid = config.provider_id.clone();
            for model in &config.models {
                self.models
                    .insert((pid.clone(), model.model_id.clone()), model.clone());
            }
            self.providers.insert(pid, config);
        }
    }

    pub fn load_runtime(&mut self, runtimes: Vec<ProviderRuntime>) {
        for rt in runtimes {
            self.runtime.insert(rt.provider_id.clone(), rt);
        }
    }

    pub fn get_provider(&self, id: &ProviderId) -> Option<&ProviderConfig> {
        self.providers.get(id)
    }

    pub fn get_model(&self, provider: &ProviderId, model: &ModelId) -> Option<&ModelConfig> {
        self.models.get(&(provider.clone(), model.clone()))
    }

    pub fn get_runtime(&self, provider: &ProviderId) -> Option<&ProviderRuntime> {
        self.runtime.get(provider)
    }

    pub fn get_runtime_mut(&mut self, provider: &ProviderId) -> Option<&mut ProviderRuntime> {
        self.runtime.get_mut(provider)
    }

    pub fn runtime_entries(&self) -> Vec<&ProviderRuntime> {
        self.runtime.values().collect()
    }

    pub fn get_runtime_entry_or_default(
        &mut self,
        provider_id: &ProviderId,
    ) -> &mut ProviderRuntime {
        self.runtime
            .entry(provider_id.clone())
            .or_insert_with(|| ProviderRuntime {
                provider_id: provider_id.clone(),
                observed: RuntimeObservedLimits::default(),
                user_override: None,
            })
    }

    pub fn list_provider_cards(&self) -> Vec<ProviderCard> {
        self.providers
            .values()
            .map(|config| {
                let runtime = self.runtime.get(&config.provider_id);
                let effective = self.effective_limits(&config.provider_id);
                ProviderCard {
                    provider: config.clone(),
                    runtime: runtime.cloned(),
                    effective_limits: effective,
                }
            })
            .collect()
    }

    pub fn effective_limits(&self, provider_id: &ProviderId) -> EffectiveLimits {
        let config = match self.providers.get(provider_id) {
            Some(c) => c,
            None => return EffectiveLimits::default(),
        };
        let runtime = self.runtime.get(provider_id);
        let lim = &config.limits;

        let mut eff = EffectiveLimits {
            requests_per_minute: lim.requests_per_minute,
            requests_per_hour: lim.requests_per_hour,
            requests_per_day: lim.requests_per_day,
            tokens_per_minute: lim.tokens_per_minute,
            tokens_per_day: lim.tokens_per_day,
            context_window: lim.context_window,
            max_output_tokens: lim.max_output_tokens,
            max_parallel: lim.max_parallel,
            enabled: config.enabled,
            ..Default::default()
        };

        if let Some(rt) = runtime {
            if let Some(ref ov) = rt.user_override {
                if let Some(v) = ov.requests_per_minute {
                    eff.requests_per_minute = Some(v);
                }
                if let Some(v) = ov.requests_per_hour {
                    eff.requests_per_hour = Some(v);
                }
                if let Some(v) = ov.requests_per_day {
                    eff.requests_per_day = Some(v);
                }
                if let Some(v) = ov.tokens_per_minute {
                    eff.tokens_per_minute = Some(v);
                }
                if let Some(v) = ov.tokens_per_day {
                    eff.tokens_per_day = Some(v);
                }
                if let Some(v) = ov.context_window {
                    eff.context_window = Some(v);
                }
                if let Some(v) = ov.max_output_tokens {
                    eff.max_output_tokens = Some(v);
                }
                if let Some(v) = ov.max_parallel {
                    eff.max_parallel = Some(v);
                }
                if let Some(e) = ov.enabled {
                    eff.enabled = e;
                }
                eff.source_label = LimitSource::UserOverride.to_string();
            } else {
                eff.source_label = LimitSource::DocsDefault.to_string();
            }
            eff.cooldown_until = rt.observed.cooldown_until;
        } else {
            eff.source_label = LimitSource::DocsDefault.to_string();
        }

        eff
    }

    pub fn providers_by_class(&self, class: &ProviderClass) -> Vec<&ProviderConfig> {
        self.providers
            .values()
            .filter(|p| p.class == *class)
            .collect()
    }

    pub fn enabled_providers(&self) -> Vec<&ProviderConfig> {
        self.providers.values().filter(|p| p.enabled).collect()
    }

    pub fn set_user_override(&mut self, provider_id: &ProviderId, ov: UserOverride) {
        let rt = self
            .runtime
            .entry(provider_id.clone())
            .or_insert_with(|| ProviderRuntime {
                provider_id: provider_id.clone(),
                observed: RuntimeObservedLimits::default(),
                user_override: None,
            });
        rt.user_override = Some(ov);
    }

    pub fn disable_provider(&mut self, provider_id: &ProviderId) {
        let rt = self
            .runtime
            .entry(provider_id.clone())
            .or_insert_with(|| ProviderRuntime {
                provider_id: provider_id.clone(),
                observed: RuntimeObservedLimits::default(),
                user_override: None,
            });
        let mut ov = rt.user_override.clone().unwrap_or_default();
        ov.enabled = Some(false);
        rt.user_override = Some(ov);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_provider(id: &str, class: ProviderClass) -> ProviderConfig {
        ProviderConfig {
            provider_id: ProviderId::new(id),
            kind: ProviderKind::OpenAiCompatible,
            class,
            display_name: id.to_string(),
            base_url: Some("http://localhost".into()),
            api_key_env: Some("TEST_KEY".into()),
            models: vec![ModelConfig {
                model_id: ModelId::new("test-model"),
                kind: ProviderKind::OpenAiCompatible,
                class,
                limits: LimitConfig {
                    requests_per_minute: Some(30),
                    requests_per_day: Some(100),
                    tokens_per_minute: Some(6000),
                    context_window: Some(16000),
                    max_output_tokens: Some(2048),
                    max_parallel: Some(1),
                    ..Default::default()
                },
                supports_tools: false,
                tags: vec![],
                metadata: HashMap::new(),
            }],
            limits: LimitConfig {
                requests_per_minute: Some(30),
                requests_per_day: Some(100),
                tokens_per_minute: Some(6000),
                context_window: Some(16000),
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
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_effective_limits_from_docs_default() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![make_provider("test-prov", ProviderClass::FreeCloud)]);
        let eff = reg.effective_limits(&ProviderId::new("test-prov"));
        assert!(eff.enabled);
        assert_eq!(eff.requests_per_minute, Some(30));
        assert_eq!(eff.source_label, "docs_default");
    }

    #[test]
    fn test_effective_limits_with_user_override() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![make_provider("test-prov", ProviderClass::FreeCloud)]);
        reg.set_user_override(
            &ProviderId::new("test-prov"),
            UserOverride {
                requests_per_minute: Some(60),
                ..Default::default()
            },
        );
        let eff = reg.effective_limits(&ProviderId::new("test-prov"));
        assert_eq!(eff.requests_per_minute, Some(60));
        assert_eq!(eff.source_label, "user_override");
    }

    #[test]
    fn test_disable_provider() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![make_provider("test-prov", ProviderClass::FreeCloud)]);
        reg.disable_provider(&ProviderId::new("test-prov"));
        let eff = reg.effective_limits(&ProviderId::new("test-prov"));
        assert!(!eff.enabled);
    }

    #[test]
    fn test_providers_by_class() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![
            make_provider("free-1", ProviderClass::FreeCloud),
            make_provider("local-1", ProviderClass::Local),
        ]);
        assert_eq!(reg.providers_by_class(&ProviderClass::FreeCloud).len(), 1);
        assert_eq!(reg.providers_by_class(&ProviderClass::Local).len(), 1);
    }
}
