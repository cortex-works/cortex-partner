use std::env;

use serde::{Deserialize, Serialize};

pub const PROVIDER_MODE_ENV: &str = "CORTEX_PROVIDER_MODE";
pub const ENABLE_REAL_PROVIDERS_ENV: &str = "CORTEX_ENABLE_REAL_PROVIDERS";
pub const ENABLE_OLLAMA_ENV: &str = "CORTEX_ENABLE_OLLAMA";
pub const ALLOW_MOCK_FALLBACK_ENV: &str = "CORTEX_ALLOW_MOCK_FALLBACK";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProviderExecutionMode {
    #[default]
    MockOnly,
    RealOnly,
    Auto,
}

impl ProviderExecutionMode {
    pub fn parse(value: &str) -> Result<Self, ProviderExecutionPolicyError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "mock" => Ok(Self::MockOnly),
            "real" => Ok(Self::RealOnly),
            "auto" => Ok(Self::Auto),
            other => Err(ProviderExecutionPolicyError::InvalidMode(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderExecutionPolicy {
    pub mode: ProviderExecutionMode,
    pub enable_real_cloud: bool,
    pub enable_local: bool,
    #[serde(default)]
    pub allow_mock_fallback: bool,
}

impl Default for ProviderExecutionPolicy {
    fn default() -> Self {
        Self {
            mode: ProviderExecutionMode::MockOnly,
            enable_real_cloud: false,
            enable_local: false,
            allow_mock_fallback: false,
        }
    }
}

impl ProviderExecutionPolicy {
    pub fn from_env() -> Result<Self, ProviderExecutionPolicyError> {
        Self::from_env_with_mode_var(PROVIDER_MODE_ENV)
    }

    pub fn from_env_with_mode_var(
        mode_env: &'static str,
    ) -> Result<Self, ProviderExecutionPolicyError> {
        let mode = match env::var(mode_env) {
            Ok(value) => ProviderExecutionMode::parse(&value)?,
            Err(env::VarError::NotPresent) => ProviderExecutionMode::MockOnly,
            Err(env::VarError::NotUnicode(_)) => {
                return Err(ProviderExecutionPolicyError::InvalidUnicode(mode_env));
            }
        };

        Ok(Self {
            mode,
            enable_real_cloud: parse_env_bool(ENABLE_REAL_PROVIDERS_ENV)?.unwrap_or(false),
            enable_local: parse_env_bool(ENABLE_OLLAMA_ENV)?.unwrap_or(false),
            allow_mock_fallback: parse_env_bool(ALLOW_MOCK_FALLBACK_ENV)?.unwrap_or(false),
        })
    }

    pub fn with_mode(self, mode: ProviderExecutionMode) -> Self {
        Self { mode, ..self }
    }

    pub fn with_mock_fallback(self, allow_mock_fallback: bool) -> Self {
        Self {
            allow_mock_fallback,
            ..self
        }
    }

    pub fn allows_mock(&self) -> bool {
        matches!(self.mode, ProviderExecutionMode::MockOnly)
            || matches!(self.mode, ProviderExecutionMode::Auto) && self.allow_mock_fallback
    }

    pub fn allows_real_cloud(&self) -> bool {
        matches!(
            self.mode,
            ProviderExecutionMode::Auto | ProviderExecutionMode::RealOnly
        ) && self.enable_real_cloud
    }

    pub fn allows_local(&self) -> bool {
        matches!(
            self.mode,
            ProviderExecutionMode::Auto | ProviderExecutionMode::RealOnly
        ) && self.enable_local
    }
}

fn parse_env_bool(name: &'static str) -> Result<Option<bool>, ProviderExecutionPolicyError> {
    match env::var(name) {
        Ok(value) => Ok(Some(parse_bool(name, &value)?)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => {
            Err(ProviderExecutionPolicyError::InvalidUnicode(name))
        }
    }
}

fn parse_bool(name: &'static str, value: &str) -> Result<bool, ProviderExecutionPolicyError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        other => Err(ProviderExecutionPolicyError::InvalidBoolean {
            name,
            value: other.to_string(),
        }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderExecutionPolicyError {
    #[error("invalid {PROVIDER_MODE_ENV}: {0} (expected mock, real, or auto)")]
    InvalidMode(String),
    #[error("invalid boolean for {name}: {value}")]
    InvalidBoolean { name: &'static str, value: String },
    #[error("invalid unicode value for {0}")]
    InvalidUnicode(&'static str),
}

#[cfg(test)]
mod tests {
    use std::sync::{LazyLock, Mutex};

    use super::*;

    static ENV_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    struct EnvGuard {
        saved: Vec<(&'static str, Option<String>)>,
    }

    impl EnvGuard {
        fn set(values: &[(&'static str, Option<&str>)]) -> Self {
            let saved = values
                .iter()
                .map(|(name, _)| (*name, env::var(name).ok()))
                .collect::<Vec<_>>();

            for (name, value) in values {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }

            Self { saved }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (name, value) in &self.saved {
                match value {
                    Some(value) => unsafe { env::set_var(name, value) },
                    None => unsafe { env::remove_var(name) },
                }
            }
        }
    }

    #[test]
    fn test_default_policy_is_mock_only() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, None),
            (ENABLE_REAL_PROVIDERS_ENV, None),
            (ENABLE_OLLAMA_ENV, None),
            (ALLOW_MOCK_FALLBACK_ENV, None),
        ]);

        let policy = ProviderExecutionPolicy::from_env().unwrap();

        assert_eq!(policy, ProviderExecutionPolicy::default());
        assert!(policy.allows_mock());
        assert!(!policy.allows_real_cloud());
        assert!(!policy.allows_local());
        assert!(!policy.allow_mock_fallback);
    }

    #[test]
    fn test_env_enables_real_cloud() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("auto")),
            (ENABLE_REAL_PROVIDERS_ENV, Some("true")),
            (ENABLE_OLLAMA_ENV, None),
            (ALLOW_MOCK_FALLBACK_ENV, None),
        ]);

        let policy = ProviderExecutionPolicy::from_env().unwrap();

        assert_eq!(policy.mode, ProviderExecutionMode::Auto);
        assert!(policy.enable_real_cloud);
        assert!(policy.allows_real_cloud());
        assert!(!policy.allows_mock());
        assert!(!policy.allows_local());
    }

    #[test]
    fn test_env_enables_local() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("real")),
            (ENABLE_REAL_PROVIDERS_ENV, None),
            (ENABLE_OLLAMA_ENV, Some("1")),
            (ALLOW_MOCK_FALLBACK_ENV, Some("true")),
        ]);

        let policy = ProviderExecutionPolicy::from_env().unwrap();

        assert_eq!(policy.mode, ProviderExecutionMode::RealOnly);
        assert!(policy.enable_local);
        assert!(policy.allows_local());
        assert!(!policy.allows_mock());
    }

    #[test]
    fn test_auto_mode_requires_explicit_mock_fallback_flag() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("auto")),
            (ENABLE_REAL_PROVIDERS_ENV, None),
            (ENABLE_OLLAMA_ENV, None),
            (ALLOW_MOCK_FALLBACK_ENV, Some("true")),
        ]);

        let policy = ProviderExecutionPolicy::from_env().unwrap();

        assert_eq!(policy.mode, ProviderExecutionMode::Auto);
        assert!(policy.allow_mock_fallback);
        assert!(policy.allows_mock());
        assert!(!policy.allows_real_cloud());
        assert!(!policy.allows_local());
    }

    #[test]
    fn test_invalid_env_returns_clean_error() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = EnvGuard::set(&[
            (PROVIDER_MODE_ENV, Some("surprise")),
            (ENABLE_REAL_PROVIDERS_ENV, None),
            (ENABLE_OLLAMA_ENV, None),
            (ALLOW_MOCK_FALLBACK_ENV, None),
        ]);

        let err = ProviderExecutionPolicy::from_env().unwrap_err();

        assert_eq!(
            err,
            ProviderExecutionPolicyError::InvalidMode("surprise".to_string())
        );
    }
}
