use std::{
    fs,
    path::{Path, PathBuf},
};

use aes_gcm_siv::{
    Aes256GcmSiv, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use cortex_core::types::ProviderConfig;
use rand::RngCore;

use crate::db::Database;

pub const MASTER_KEY_FILE: &str = "desktop-secrets-master.key";

pub fn browser_setting(db: &Database, key: &str, value: Option<&str>) -> Result<(), String> {
    if let Some(v) = value {
        db.conn()
            .execute(
                "INSERT OR REPLACE INTO browser_settings(key,value,updated_at) VALUES(?,?,?)",
                [key, v, chrono::Utc::now().to_rfc3339().as_str()],
            )
            .map_err(|error| error.to_string())?;
    } else {
        db.conn()
            .execute("DELETE FROM browser_settings WHERE key=?", [key])
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn browser_setting_value(db: &Database, key: &str) -> Result<Option<String>, String> {
    let mut stmt = db
        .conn()
        .prepare("SELECT value FROM browser_settings WHERE key=?")
        .map_err(|error| error.to_string())?;
    let mut rows = stmt.query([key]).map_err(|error| error.to_string())?;
    match rows.next().map_err(|error| error.to_string())? {
        Some(row) => row
            .get::<_, String>(0)
            .map(Some)
            .map_err(|error| error.to_string()),
        None => Ok(None),
    }
}

pub fn bool_browser_setting_value(
    db: &Database,
    key: &str,
    default_value: bool,
) -> Result<bool, String> {
    match browser_setting_value(db, key)? {
        Some(value) => Ok(value.parse::<bool>().unwrap_or(default_value)),
        None => Ok(default_value),
    }
}

pub fn provider_secret_setting_key(provider_id: &str) -> String {
    format!("secret.provider.{provider_id}.api_key")
}

pub fn provider_enabled_setting_key(provider_id: &str) -> String {
    format!("provider.{provider_id}.enabled")
}

pub fn cli_engine_enabled_setting_key(engine_id: &str) -> String {
    format!("cli_engine.{engine_id}.enabled")
}

pub fn dynamic_tool_enabled_setting_key(tool_id: &str) -> String {
    format!("dynamic_tool.{tool_id}.enabled")
}

pub fn mcp_resource_setting_key(resource_uri: &str) -> String {
    let normalized = resource_uri
        .chars()
        .map(|char| {
            if char.is_ascii_alphanumeric() {
                char
            } else {
                '_'
            }
        })
        .collect::<String>();
    format!("mcp.resource.{normalized}.enabled")
}

fn source_marker_key(provider_id: &str) -> String {
    let suffix = provider_id
        .chars()
        .map(|char| {
            if char.is_ascii_alphanumeric() {
                char.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    format!("CORTEX_PROVIDER_SECRET_SOURCE_{suffix}")
}

fn env_value_present(env_name: &str) -> bool {
    std::env::var(env_name)
        .ok()
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

fn master_key_path(data_dir: &Path) -> PathBuf {
    data_dir.join(MASTER_KEY_FILE)
}

fn master_key_bytes(data_dir: &Path) -> Result<[u8; 32], String> {
    fs::create_dir_all(data_dir).map_err(|error| error.to_string())?;

    let path = master_key_path(data_dir);
    if path.exists() {
        let encoded = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let decoded = BASE64
            .decode(encoded.trim())
            .map_err(|error| error.to_string())?;
        if decoded.len() != 32 {
            return Err("invalid master key length".to_string());
        }
        let mut key = [0_u8; 32];
        key.copy_from_slice(&decoded);
        return Ok(key);
    }

    let mut key = [0_u8; 32];
    rand::thread_rng().fill_bytes(&mut key);
    let encoded = BASE64.encode(key);
    fs::write(&path, encoded).map_err(|error| error.to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| error.to_string())?;
    }

    Ok(key)
}

pub fn encrypt_secret_value(data_dir: &Path, plaintext: &str) -> Result<String, String> {
    let key = master_key_bytes(data_dir)?;
    let cipher = Aes256GcmSiv::new((&key).into());
    let mut nonce_bytes = [0_u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|_| "failed to encrypt secret".to_string())?;

    let mut payload = nonce_bytes.to_vec();
    payload.extend_from_slice(&ciphertext);
    Ok(BASE64.encode(payload))
}

pub fn decrypt_secret_value(data_dir: &Path, payload: &str) -> Result<String, String> {
    let raw = BASE64.decode(payload).map_err(|error| error.to_string())?;
    if raw.len() <= 12 {
        return Err("invalid encrypted payload".to_string());
    }

    let key = master_key_bytes(data_dir)?;
    let cipher = Aes256GcmSiv::new((&key).into());
    let (nonce_bytes, ciphertext) = raw.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "failed to decrypt secret".to_string())?;
    String::from_utf8(plaintext).map_err(|error| error.to_string())
}

pub fn provider_secret_present(
    db: &Database,
    data_dir: &Path,
    provider_id: &str,
) -> Result<bool, String> {
    let key = provider_secret_setting_key(provider_id);
    let value = browser_setting_value(db, &key)?;
    Ok(value
        .as_deref()
        .and_then(|encrypted| decrypt_secret_value(data_dir, encrypted).ok())
        .map(|plaintext| !plaintext.trim().is_empty())
        .unwrap_or(false))
}

pub fn provider_secret_value(
    db: &Database,
    data_dir: &Path,
    provider_id: &str,
) -> Result<Option<String>, String> {
    let key = provider_secret_setting_key(provider_id);
    match browser_setting_value(db, &key)? {
        Some(encrypted) => decrypt_secret_value(data_dir, &encrypted).map(Some),
        None => Ok(None),
    }
}

pub fn provider_api_key_state(
    provider: &ProviderConfig,
    db: Option<&Database>,
    data_dir: &Path,
) -> Result<(bool, String), String> {
    let Some(env_name) = provider.api_key_env.as_deref() else {
        return Ok((false, "not_required".to_string()));
    };

    if env_value_present(env_name) {
        let source = if std::env::var(source_marker_key(&provider.provider_id.to_string()))
            .ok()
            .as_deref()
            == Some("vault")
        {
            "vault"
        } else {
            "env"
        };
        return Ok((true, source.to_string()));
    }

    if let Some(database) = db
        && provider_secret_present(database, data_dir, &provider.provider_id.to_string())?
    {
        return Ok((true, "vault".to_string()));
    }

    Ok((false, "missing".to_string()))
}

pub fn hydrate_provider_env_from_vault(
    data_dir: &Path,
    provider: &ProviderConfig,
    db: &Database,
) -> Result<(), String> {
    let Some(env_name) = provider.api_key_env.as_deref() else {
        return Ok(());
    };

    if env_value_present(env_name) {
        return Ok(());
    }

    if let Some(secret) = provider_secret_value(db, data_dir, &provider.provider_id.to_string())?
        && !secret.trim().is_empty()
    {
        unsafe {
            std::env::set_var(env_name, &secret);
            std::env::set_var(
                source_marker_key(&provider.provider_id.to_string()),
                "vault",
            );
        }
    }

    Ok(())
}

pub fn clear_hydrated_provider_env(provider: &ProviderConfig) {
    let Some(env_name) = provider.api_key_env.as_deref() else {
        return;
    };

    let marker = source_marker_key(&provider.provider_id.to_string());
    if std::env::var(&marker).ok().as_deref() == Some("vault") {
        unsafe {
            std::env::remove_var(env_name);
            std::env::remove_var(marker);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_core::types::{
        LimitConfig, ModelConfig, ModelId, ProviderClass, ProviderConfig, ProviderId, ProviderKind,
    };

    fn make_provider() -> ProviderConfig {
        ProviderConfig {
            provider_id: ProviderId::new("openrouter"),
            kind: ProviderKind::OpenAiCompatible,
            class: ProviderClass::Premium,
            display_name: "OpenRouter".to_string(),
            base_url: Some("https://openrouter.ai/api/v1".to_string()),
            api_key_env: Some("OPENROUTER_API_KEY".to_string()),
            models: vec![ModelConfig {
                model_id: ModelId::new("openrouter/auto"),
                kind: ProviderKind::OpenAiCompatible,
                class: ProviderClass::Premium,
                limits: LimitConfig::default(),
                supports_tools: true,
                tags: vec![],
                metadata: std::collections::HashMap::new(),
            }],
            limits: LimitConfig::default(),
            privacy_tags: vec![],
            enabled: true,
            user_configurable: true,
            free_first: false,
            requires_api_key: true,
            safe_for_alpha_probe: false,
            probe_model: None,
            metadata: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn test_browser_setting_round_trip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        browser_setting(&db, "provider.openrouter.enabled", Some("false")).unwrap();
        assert_eq!(
            browser_setting_value(&db, "provider.openrouter.enabled").unwrap(),
            Some("false".to_string())
        );

        browser_setting(&db, "provider.openrouter.enabled", None).unwrap();
        assert_eq!(
            browser_setting_value(&db, "provider.openrouter.enabled").unwrap(),
            None
        );
    }

    #[test]
    fn test_encrypt_decrypt_round_trip() {
        let temp = tempfile::tempdir().unwrap();
        let encrypted = encrypt_secret_value(temp.path(), "sk-test-123").unwrap();
        assert_ne!(encrypted, "sk-test-123");
        assert_eq!(
            decrypt_secret_value(temp.path(), &encrypted).unwrap(),
            "sk-test-123"
        );
    }

    #[test]
    fn test_provider_api_key_state_tracks_vault_source() {
        let temp = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();
        let provider = make_provider();

        unsafe {
            std::env::remove_var("OPENROUTER_API_KEY");
            std::env::remove_var("CORTEX_PROVIDER_SECRET_SOURCE_OPENROUTER");
        }

        let encrypted = encrypt_secret_value(temp.path(), "vault-secret").unwrap();
        browser_setting(
            &db,
            &provider_secret_setting_key("openrouter"),
            Some(&encrypted),
        )
        .unwrap();

        assert_eq!(
            provider_api_key_state(&provider, Some(&db), temp.path()).unwrap(),
            (true, "vault".to_string())
        );

        hydrate_provider_env_from_vault(temp.path(), &provider, &db).unwrap();
        assert_eq!(std::env::var("OPENROUTER_API_KEY").unwrap(), "vault-secret");
        assert_eq!(
            provider_api_key_state(&provider, Some(&db), temp.path()).unwrap(),
            (true, "vault".to_string())
        );

        clear_hydrated_provider_env(&provider);
        assert!(std::env::var("OPENROUTER_API_KEY").is_err());
    }
}
