use chrono::Utc;

use crate::{registry::ProviderRegistry, types::*};

#[derive(Default)]
pub struct LimitOracle {
    reservations: Vec<Reservation>,
}

impl LimitOracle {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn can_dispatch(
        &self,
        registry: &ProviderRegistry,
        provider_id: &ProviderId,
        estimated_input_tokens: u64,
        estimated_output_tokens: u64,
    ) -> DispatchDecision {
        let provider = match registry.get_provider(provider_id) {
            Some(p) => p,
            None => {
                return DispatchDecision {
                    allowed: false,
                    deny_reason: Some(DenyReason::ProviderDisabled),
                    recommended_retry_after_ms: None,
                    alternative_providers: vec![],
                };
            }
        };

        let eff = registry.effective_limits(provider_id);

        if !eff.enabled {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::ProviderDisabled),
                recommended_retry_after_ms: None,
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // Cooldown check
        if let Some(cooldown) = eff.cooldown_until
            && cooldown > Utc::now()
        {
            let wait_ms = (cooldown - Utc::now()).num_milliseconds().max(0) as u64;
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::Cooldown),
                recommended_retry_after_ms: Some(wait_ms),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // Auth check
        if let Some(key_var) = &provider.api_key_env
            && std::env::var(key_var).is_err()
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::AuthMissing),
                recommended_retry_after_ms: None,
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // Check active reservations count vs max_parallel
        let active_reservations = self.active_reservation_count_for_provider(provider_id);
        let max_parallel = eff.max_parallel.map(|v| v as u64).unwrap_or(u64::MAX);
        if active_reservations >= max_parallel {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::MaxParallelExhausted),
                recommended_retry_after_ms: Some(5_000),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // Check max_output_tokens
        if let Some(max_out) = eff.max_output_tokens
            && estimated_output_tokens > max_out
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::MaxOutputExceeded),
                recommended_retry_after_ms: None,
                alternative_providers: vec![],
            };
        }

        // Context window check
        if let Some(ctx_window) = eff.context_window
            && estimated_input_tokens + estimated_output_tokens > ctx_window
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::ContextTooSmall),
                recommended_retry_after_ms: None,
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| {
                        p.provider_id != *provider_id
                            && registry
                                .effective_limits(&p.provider_id)
                                .context_window
                                .map(|cw| estimated_input_tokens + estimated_output_tokens <= cw)
                                .unwrap_or(false)
                    })
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        let rt = registry.get_runtime(provider_id);
        let rpm_usage = rt.map(|r| r.observed.rpm_usage).unwrap_or(0);
        let rpd_usage = rt.map(|r| r.observed.rpd_usage).unwrap_or(0);
        let tpm_usage = rt.map(|r| r.observed.tpm_usage).unwrap_or(0);
        let tpd_usage = rt.map(|r| r.observed.tpd_usage).unwrap_or(0);

        // RPM check
        if let Some(rpm) = eff.requests_per_minute
            && rpm_usage >= rpm
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::RpmExhausted),
                recommended_retry_after_ms: Some(60_000),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // RPD check
        if let Some(rpd) = eff.requests_per_day
            && rpd_usage >= rpd
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::RpdExhausted),
                recommended_retry_after_ms: Some(60_000 * 60 * 24),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // TPM check
        if let Some(tpm) = eff.tokens_per_minute
            && tpm_usage + estimated_input_tokens + estimated_output_tokens > tpm
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::TpmExhausted),
                recommended_retry_after_ms: Some(60_000),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        // TPD check
        if let Some(tpd) = eff.tokens_per_day
            && tpd_usage + estimated_input_tokens + estimated_output_tokens > tpd
        {
            return DispatchDecision {
                allowed: false,
                deny_reason: Some(DenyReason::TpdExhausted),
                recommended_retry_after_ms: Some(60_000 * 60 * 24),
                alternative_providers: registry
                    .enabled_providers()
                    .iter()
                    .filter(|p| p.provider_id != *provider_id)
                    .map(|p| p.provider_id.clone())
                    .collect(),
            };
        }

        DispatchDecision {
            allowed: true,
            deny_reason: None,
            recommended_retry_after_ms: None,
            alternative_providers: vec![],
        }
    }

    pub fn reserve_capacity(
        &mut self,
        job_id: JobId,
        provider_id: ProviderId,
        estimated_input_tokens: u64,
        estimated_output_tokens: u64,
    ) -> Reservation {
        let res = Reservation {
            reservation_id: uuid::Uuid::new_v4(),
            job_id,
            provider_id,
            estimated_input_tokens,
            estimated_output_tokens,
            reserved_at: Utc::now(),
        };
        self.reservations.push(res.clone());
        res
    }

    pub fn release_reservation(&mut self, reservation_id: uuid::Uuid) {
        self.reservations
            .retain(|r| r.reservation_id != reservation_id);
    }

    pub fn active_reservation_count_for_provider(&self, provider_id: &ProviderId) -> u64 {
        self.reservations
            .iter()
            .filter(|r| r.provider_id == *provider_id)
            .count() as u64
    }

    pub fn mark_cooldown(
        &mut self,
        registry: &mut ProviderRegistry,
        provider_id: &ProviderId,
        until: chrono::DateTime<Utc>,
    ) {
        let rt = registry.get_runtime_entry_or_default(provider_id);
        rt.observed.cooldown_until = Some(until);
    }

    pub fn observe_rate_limit(
        &mut self,
        registry: &mut ProviderRegistry,
        provider_id: &ProviderId,
        retry_after_secs: Option<u64>,
    ) {
        let rt = registry.get_runtime_entry_or_default(provider_id);
        rt.observed.last_429_at = Some(Utc::now());
        rt.observed.consecutive_failures += 1;
        if let Some(secs) = retry_after_secs {
            rt.observed.cooldown_until = Some(Utc::now() + chrono::Duration::seconds(secs as i64));
        }
    }

    pub fn observe_success(
        &mut self,
        registry: &mut ProviderRegistry,
        provider_id: &ProviderId,
        input_tokens: u64,
        output_tokens: u64,
    ) {
        let rt = registry.get_runtime_entry_or_default(provider_id);
        rt.observed.rpm_usage += 1;
        rt.observed.rpd_usage += 1;
        rt.observed.tpm_usage += input_tokens + output_tokens;
        rt.observed.tpd_usage += input_tokens + output_tokens;
        rt.observed.consecutive_failures = 0;
        rt.observed.last_reset = Some(Utc::now());
    }

    pub fn clear_stale_minute(
        &mut self,
        registry: &mut ProviderRegistry,
        provider_id: &ProviderId,
    ) {
        let rt = registry.get_runtime_entry_or_default(provider_id);
        if let Some(last_reset) = rt.observed.last_reset {
            let elapsed = Utc::now() - last_reset;
            if elapsed.num_seconds() > 60 {
                rt.observed.rpm_usage = 0;
                rt.observed.tpm_usage = 0;
                rt.observed.last_reset = Some(Utc::now());
            }
        }
    }

    pub fn active_reservations(&self) -> &[Reservation] {
        &self.reservations
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;
    use crate::registry::ProviderRegistry;

    fn setup_registry() -> ProviderRegistry {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![
            ProviderConfig {
                provider_id: ProviderId::new("test-prov"),
                kind: ProviderKind::OpenAiCompatible,
                class: ProviderClass::FreeCloud,
                display_name: "Test Provider".into(),
                base_url: Some("http://localhost".into()),
                api_key_env: None,
                models: vec![],
                limits: LimitConfig {
                    requests_per_minute: Some(2),
                    requests_per_day: Some(3),
                    tokens_per_minute: Some(100),
                    tokens_per_day: Some(500),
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
                metadata: Default::default(),
            },
            ProviderConfig {
                provider_id: ProviderId::new("fallback-prov"),
                kind: ProviderKind::LocalOllama,
                class: ProviderClass::Local,
                display_name: "Local Fallback".into(),
                base_url: Some("http://127.0.0.1:11434".into()),
                api_key_env: None,
                models: vec![],
                limits: LimitConfig {
                    context_window: Some(32000),
                    max_parallel: Some(2),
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
    fn test_can_dispatch_allowed() {
        let reg = setup_registry();
        let oracle = LimitOracle::new();
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 10, 20);
        assert!(dec.allowed);
    }

    #[test]
    fn test_denies_disabled_provider() {
        let mut reg = setup_registry();
        reg.disable_provider(&ProviderId::new("test-prov"));
        let oracle = LimitOracle::new();
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 10, 20);
        assert!(!dec.allowed);
    }

    #[test]
    fn test_denies_cooldown() {
        let mut reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let future = Utc::now() + Duration::hours(1);
        oracle.mark_cooldown(&mut reg, &ProviderId::new("test-prov"), future);
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 10, 20);
        assert!(!dec.allowed);
    }

    #[test]
    fn test_denies_context_too_small() {
        let reg = setup_registry();
        let oracle = LimitOracle::new();
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 20000, 2000);
        assert!(!dec.allowed);
    }

    #[test]
    fn test_denies_max_output_exceeded() {
        let reg = setup_registry();
        let oracle = LimitOracle::new();
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 10, 5000);
        assert!(!dec.allowed);
        assert!(matches!(
            dec.deny_reason,
            Some(DenyReason::MaxOutputExceeded)
        ));
    }

    #[test]
    fn test_denies_max_parallel() {
        let reg = setup_registry();
        let mut oracle = LimitOracle::new();
        // Reserve one to use up max_parallel=1
        oracle.reserve_capacity(JobId::new(), ProviderId::new("test-prov"), 10, 20);
        let dec = oracle.can_dispatch(&reg, &ProviderId::new("test-prov"), 10, 20);
        assert!(!dec.allowed);
        assert!(matches!(
            dec.deny_reason,
            Some(DenyReason::MaxParallelExhausted)
        ));
    }

    #[test]
    fn test_denies_rpd_exhausted() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![ProviderConfig {
            provider_id: ProviderId::new("rpd-prov"),
            kind: ProviderKind::OpenAiCompatible,
            class: ProviderClass::FreeCloud,
            display_name: "RPD Test".into(),
            base_url: Some("http://localhost".into()),
            api_key_env: None,
            models: vec![],
            limits: LimitConfig {
                requests_per_minute: Some(100),
                requests_per_day: Some(3),
                tokens_per_minute: Some(100_000),
                tokens_per_day: Some(1_000_000),
                context_window: Some(16000),
                max_output_tokens: Some(2048),
                max_parallel: Some(10),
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
        }]);
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("rpd-prov");
        // RPD limit = 3
        oracle.observe_success(&mut reg, &pid, 1, 1);
        oracle.observe_success(&mut reg, &pid, 1, 1);
        oracle.observe_success(&mut reg, &pid, 1, 1);
        let dec = oracle.can_dispatch(&reg, &pid, 1, 1);
        assert!(!dec.allowed);
        assert!(matches!(dec.deny_reason, Some(DenyReason::RpdExhausted)));
    }

    #[test]
    fn test_denies_tpm_exhausted() {
        let mut reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("test-prov");
        // TPM limit = 100
        oracle.observe_success(&mut reg, &pid, 50, 50); // 100 tokens used
        let dec = oracle.can_dispatch(&reg, &pid, 1, 1); // would be 102 > 100
        assert!(!dec.allowed);
        assert!(matches!(dec.deny_reason, Some(DenyReason::TpmExhausted)));
    }

    #[test]
    fn test_denies_tpd_exhausted() {
        let mut reg = ProviderRegistry::new();
        reg.load_configs(vec![ProviderConfig {
            provider_id: ProviderId::new("tpd-prov"),
            kind: ProviderKind::OpenAiCompatible,
            class: ProviderClass::FreeCloud,
            display_name: "TPD Test".into(),
            base_url: Some("http://localhost".into()),
            api_key_env: None,
            models: vec![],
            limits: LimitConfig {
                requests_per_minute: Some(100),
                requests_per_day: Some(100),
                tokens_per_minute: Some(100_000),
                tokens_per_day: Some(500),
                context_window: Some(16000),
                max_output_tokens: Some(2048),
                max_parallel: Some(10),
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
        }]);
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("tpd-prov");
        // TPD limit = 500
        oracle.observe_success(&mut reg, &pid, 300, 200); // 500 tokens used
        let dec = oracle.can_dispatch(&reg, &pid, 1, 1);
        assert!(!dec.allowed);
        assert!(matches!(dec.deny_reason, Some(DenyReason::TpdExhausted)));
    }

    #[test]
    fn test_reserve_and_release() {
        let _reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let job_id = JobId::new();
        let res = oracle.reserve_capacity(job_id.clone(), ProviderId::new("test-prov"), 10, 20);
        assert_eq!(oracle.active_reservations().len(), 1);
        oracle.release_reservation(res.reservation_id);
        assert_eq!(oracle.active_reservations().len(), 0);
    }

    #[test]
    fn test_clear_stale_minute() {
        let mut reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("test-prov");
        oracle.observe_success(&mut reg, &pid, 10, 20);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.rpm_usage, 1);

        // Set last_reset to 61 seconds ago
        let rt = reg.get_runtime_entry_or_default(&pid);
        rt.observed.last_reset = Some(Utc::now() - Duration::seconds(61));

        oracle.clear_stale_minute(&mut reg, &pid);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.rpm_usage, 0);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.tpm_usage, 0);
    }

    #[test]
    fn test_observe_success_increments_usage() {
        let mut reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("test-prov");

        let dec = oracle.can_dispatch(&reg, &pid, 10, 20);
        assert!(dec.allowed);

        oracle.observe_success(&mut reg, &pid, 10, 20);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.rpm_usage, 1);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.rpd_usage, 1);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.tpm_usage, 30);
        assert_eq!(reg.get_runtime(&pid).unwrap().observed.tpd_usage, 30);
    }

    #[test]
    fn test_observe_rate_limit_sets_cooldown() {
        let mut reg = setup_registry();
        let mut oracle = LimitOracle::new();
        let pid = ProviderId::new("test-prov");

        oracle.observe_rate_limit(&mut reg, &pid, Some(30));
        let rt = reg.get_runtime(&pid).unwrap();
        assert!(rt.observed.last_429_at.is_some());
        assert!(rt.observed.cooldown_until.is_some());
        assert_eq!(rt.observed.consecutive_failures, 1);
    }

    #[test]
    fn test_active_reservation_count() {
        let mut oracle = LimitOracle::new();
        let pid_a = ProviderId::new("a");
        let pid_b = ProviderId::new("b");
        oracle.reserve_capacity(JobId::new(), pid_a.clone(), 10, 10);
        oracle.reserve_capacity(JobId::new(), pid_a.clone(), 10, 10);
        oracle.reserve_capacity(JobId::new(), pid_b.clone(), 10, 10);
        assert_eq!(oracle.active_reservation_count_for_provider(&pid_a), 2);
        assert_eq!(oracle.active_reservation_count_for_provider(&pid_b), 1);
    }
}
