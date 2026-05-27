use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use aes_gcm_siv::{
    Aes256GcmSiv, Nonce,
    aead::{Aead, KeyInit},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use cortex_core::types::{
    LimitConfig, ModelConfig, ModelId, ProviderClass, ProviderConfig, ProviderId, ProviderKind,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::Database;

pub const MASTER_KEY_FILE: &str = "desktop-secrets-master.key";
pub const CUSTOM_PROVIDER_DEFINITIONS_KEY: &str = "providers.custom.v1";
pub const CUSTOM_DYNAMIC_TOOL_DEFINITIONS_KEY: &str = "dynamic_tools.custom.v1";
pub const CUSTOM_PROVIDER_ORIGIN: &str = "custom_db";
pub const BUILTIN_PROVIDER_ORIGIN: &str = "builtin";

const MANAGEMENT_ORIGIN_METADATA_KEY: &str = "management_origin";
const CUSTOM_PROVIDER_SOURCE: &str = "control_room";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManagedProviderDefinition {
    pub provider_id: String,
    pub display_name: String,
    pub base_url: String,
    pub api_key_env: String,
    pub model_ids: Vec<String>,
    pub class: ProviderClass,
    #[serde(default)]
    pub supports_tools: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManagedDynamicToolDefinition {
    pub tool_id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub delegate_tool_id: String,
    #[serde(default)]
    pub enabled_by_default: bool,
}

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

pub fn load_provider_configs_from_path(path: &Path) -> Result<Vec<ProviderConfig>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str::<Vec<ProviderConfig>>(&content).map_err(|error| error.to_string())
}

pub fn provider_management_origin(provider: &ProviderConfig) -> String {
    provider
        .metadata
        .get(MANAGEMENT_ORIGIN_METADATA_KEY)
        .and_then(Value::as_str)
        .unwrap_or(BUILTIN_PROVIDER_ORIGIN)
        .to_string()
}

pub fn provider_is_custom(provider: &ProviderConfig) -> bool {
    provider_management_origin(provider) == CUSTOM_PROVIDER_ORIGIN
}

pub fn load_custom_provider_definitions(
    db: &Database,
) -> Result<Vec<ManagedProviderDefinition>, String> {
    match browser_setting_value(db, CUSTOM_PROVIDER_DEFINITIONS_KEY)? {
        Some(raw) => serde_json::from_str::<Vec<ManagedProviderDefinition>>(&raw)
            .map_err(|error| error.to_string()),
        None => Ok(Vec::new()),
    }
}

pub fn load_managed_provider_configs(
    default_config_path: &Path,
    db: Option<&Database>,
) -> Result<Vec<ProviderConfig>, String> {
    let mut configs = load_provider_configs_from_path(default_config_path)?;
    if let Some(database) = db {
        configs.extend(
            load_custom_provider_definitions(database)?
                .into_iter()
                .map(|definition| managed_provider_definition_to_config(&definition)),
        );
    }
    Ok(configs)
}

pub fn upsert_custom_provider_definition(
    db: &Database,
    default_config_path: &Path,
    definition: ManagedProviderDefinition,
) -> Result<ProviderConfig, String> {
    let normalized = normalize_managed_provider_definition(definition)?;
    let builtin_configs = load_provider_configs_from_path(default_config_path)?;
    if builtin_configs
        .iter()
        .any(|provider| provider.provider_id.to_string() == normalized.provider_id)
    {
        return Err(format!(
            "provider_id '{}' conflicts with a built-in provider",
            normalized.provider_id
        ));
    }

    let mut definitions = load_custom_provider_definitions(db)?;
    if let Some(existing) = definitions
        .iter_mut()
        .find(|provider| provider.provider_id == normalized.provider_id)
    {
        *existing = normalized.clone();
    } else {
        definitions.push(normalized.clone());
        definitions.sort_by(|left, right| left.provider_id.cmp(&right.provider_id));
    }

    store_custom_provider_definitions(db, &definitions)?;
    Ok(managed_provider_definition_to_config(&normalized))
}

pub fn delete_custom_provider_definition(
    db: &Database,
    provider_id: &str,
) -> Result<Option<ProviderConfig>, String> {
    let mut definitions = load_custom_provider_definitions(db)?;
    let Some(index) = definitions
        .iter()
        .position(|provider| provider.provider_id == provider_id)
    else {
        return Ok(None);
    };

    let removed = definitions.remove(index);
    store_custom_provider_definitions(db, &definitions)?;
    clear_provider_management_settings(db, provider_id)?;
    Ok(Some(managed_provider_definition_to_config(&removed)))
}

pub fn clear_provider_management_settings(db: &Database, provider_id: &str) -> Result<(), String> {
    browser_setting(db, &provider_secret_setting_key(provider_id), None)?;
    browser_setting(db, &provider_enabled_setting_key(provider_id), None)?;
    browser_setting(db, &format!("model.{provider_id}.selected"), None)?;
    browser_setting(db, &format!("model.{provider_id}.auto"), None)?;
    Ok(())
}

pub fn load_custom_dynamic_tool_definitions(
    db: &Database,
) -> Result<Vec<ManagedDynamicToolDefinition>, String> {
    match browser_setting_value(db, CUSTOM_DYNAMIC_TOOL_DEFINITIONS_KEY)? {
        Some(raw) => serde_json::from_str::<Vec<ManagedDynamicToolDefinition>>(&raw)
            .map_err(|error| error.to_string()),
        None => Ok(Vec::new()),
    }
}

pub fn upsert_custom_dynamic_tool_definition(
    db: &Database,
    definition: ManagedDynamicToolDefinition,
) -> Result<ManagedDynamicToolDefinition, String> {
    let normalized = normalize_managed_dynamic_tool_definition(definition)?;

    let mut definitions = load_custom_dynamic_tool_definitions(db)?;
    if let Some(existing) = definitions
        .iter_mut()
        .find(|tool| tool.tool_id == normalized.tool_id)
    {
        *existing = normalized.clone();
    } else {
        definitions.push(normalized.clone());
        definitions.sort_by(|left, right| left.tool_id.cmp(&right.tool_id));
    }

    store_custom_dynamic_tool_definitions(db, &definitions)?;
    Ok(normalized)
}

pub fn delete_custom_dynamic_tool_definition(
    db: &Database,
    tool_id: &str,
) -> Result<Option<ManagedDynamicToolDefinition>, String> {
    let mut definitions = load_custom_dynamic_tool_definitions(db)?;
    let Some(index) = definitions.iter().position(|tool| tool.tool_id == tool_id) else {
        return Ok(None);
    };

    let removed = definitions.remove(index);
    store_custom_dynamic_tool_definitions(db, &definitions)?;
    clear_dynamic_tool_management_settings(db, tool_id)?;
    Ok(Some(removed))
}

pub fn clear_dynamic_tool_management_settings(db: &Database, tool_id: &str) -> Result<(), String> {
    browser_setting(db, &dynamic_tool_enabled_setting_key(tool_id), None)?;
    Ok(())
}

fn store_custom_provider_definitions(
    db: &Database,
    definitions: &[ManagedProviderDefinition],
) -> Result<(), String> {
    if definitions.is_empty() {
        return browser_setting(db, CUSTOM_PROVIDER_DEFINITIONS_KEY, None);
    }

    let payload = serde_json::to_string(definitions).map_err(|error| error.to_string())?;
    browser_setting(db, CUSTOM_PROVIDER_DEFINITIONS_KEY, Some(&payload))
}

fn store_custom_dynamic_tool_definitions(
    db: &Database,
    definitions: &[ManagedDynamicToolDefinition],
) -> Result<(), String> {
    if definitions.is_empty() {
        return browser_setting(db, CUSTOM_DYNAMIC_TOOL_DEFINITIONS_KEY, None);
    }

    let payload = serde_json::to_string(definitions).map_err(|error| error.to_string())?;
    browser_setting(db, CUSTOM_DYNAMIC_TOOL_DEFINITIONS_KEY, Some(&payload))
}

fn normalize_managed_provider_definition(
    definition: ManagedProviderDefinition,
) -> Result<ManagedProviderDefinition, String> {
    let provider_id = definition.provider_id.trim().to_ascii_lowercase();
    if provider_id.is_empty() {
        return Err("provider_id cannot be empty".to_string());
    }
    if !provider_id.chars().all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '-' | '_')
    }) {
        return Err("provider_id must use lowercase letters, numbers, '-' or '_'".to_string());
    }

    let display_name = definition.display_name.trim().to_string();
    if display_name.is_empty() {
        return Err("display_name cannot be empty".to_string());
    }

    let base_url = definition.base_url.trim().trim_end_matches('/').to_string();
    if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
        return Err("base_url must start with http:// or https://".to_string());
    }

    let api_key_env = definition.api_key_env.trim().to_string();
    if api_key_env.is_empty() {
        return Err("api_key_env cannot be empty".to_string());
    }

    let mut model_ids = definition
        .model_ids
        .into_iter()
        .map(|model_id| model_id.trim().to_string())
        .filter(|model_id| !model_id.is_empty())
        .collect::<Vec<_>>();
    model_ids.sort();
    model_ids.dedup();
    if model_ids.is_empty() {
        return Err("at least one model_id is required".to_string());
    }

    Ok(ManagedProviderDefinition {
        provider_id,
        display_name,
        base_url,
        api_key_env,
        model_ids,
        class: definition.class,
        supports_tools: definition.supports_tools,
    })
}

fn normalize_managed_dynamic_tool_definition(
    definition: ManagedDynamicToolDefinition,
) -> Result<ManagedDynamicToolDefinition, String> {
    let tool_id = normalize_managed_tool_id(&definition.tool_id, "tool_id")?;
    let delegate_tool_id =
        normalize_managed_tool_id(&definition.delegate_tool_id, "delegate_tool_id")?;

    let display_name = definition.display_name.trim().to_string();
    if display_name.is_empty() {
        return Err("display_name cannot be empty".to_string());
    }

    let description = definition.description.trim().to_string();
    if description.is_empty() {
        return Err("description cannot be empty".to_string());
    }

    let category = definition.category.trim().to_string();
    if category.is_empty() {
        return Err("category cannot be empty".to_string());
    }

    Ok(ManagedDynamicToolDefinition {
        tool_id,
        display_name,
        description,
        category,
        delegate_tool_id,
        enabled_by_default: definition.enabled_by_default,
    })
}

fn normalize_managed_tool_id(raw: &str, field_name: &str) -> Result<String, String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(format!("{field_name} cannot be empty"));
    }
    if !normalized.chars().all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '.' | '-' | '_')
    }) {
        return Err(format!(
            "{field_name} must use lowercase letters, numbers, '.', '-' or '_'"
        ));
    }
    Ok(normalized)
}

fn managed_provider_definition_to_config(definition: &ManagedProviderDefinition) -> ProviderConfig {
    let mut metadata = HashMap::new();
    metadata.insert(
        "source".to_string(),
        Value::String(CUSTOM_PROVIDER_SOURCE.to_string()),
    );
    metadata.insert(
        MANAGEMENT_ORIGIN_METADATA_KEY.to_string(),
        Value::String(CUSTOM_PROVIDER_ORIGIN.to_string()),
    );

    ProviderConfig {
        provider_id: ProviderId::new(&definition.provider_id),
        kind: ProviderKind::OpenAiCompatible,
        class: definition.class,
        display_name: definition.display_name.clone(),
        base_url: Some(definition.base_url.clone()),
        api_key_env: Some(definition.api_key_env.clone()),
        models: definition
            .model_ids
            .iter()
            .map(|model_id| ModelConfig {
                model_id: ModelId::new(model_id),
                kind: ProviderKind::OpenAiCompatible,
                class: definition.class,
                limits: LimitConfig::default(),
                supports_tools: definition.supports_tools,
                tags: vec!["custom".to_string()],
                metadata: HashMap::new(),
            })
            .collect(),
        limits: LimitConfig::default(),
        privacy_tags: vec![],
        enabled: true,
        user_configurable: true,
        free_first: definition.class == ProviderClass::FreeCloud,
        requires_api_key: true,
        safe_for_alpha_probe: false,
        probe_model: definition.model_ids.first().cloned(),
        metadata,
    }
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
    use cortex_core::types::{ProviderClass, ProviderKind};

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

    #[test]
    fn test_custom_provider_definitions_round_trip_and_merge() {
        let temp = tempfile::tempdir().unwrap();
        let config_path = temp.path().join("providers.json");
        fs::write(
            &config_path,
            serde_json::json!([
                {
                    "provider_id": "builtin_provider",
                    "kind": "open_ai_compatible",
                    "class": "free_cloud",
                    "display_name": "Builtin Provider",
                    "base_url": "https://builtin.invalid/v1",
                    "api_key_env": "BUILTIN_API_KEY",
                    "models": [
                        {
                            "model_id": "builtin-model",
                            "kind": "open_ai_compatible",
                            "class": "free_cloud",
                            "supports_tools": true,
                            "tags": [],
                            "limits": {},
                            "metadata": {}
                        }
                    ],
                    "limits": {},
                    "privacy_tags": [],
                    "enabled": true,
                    "user_configurable": true,
                    "free_first": true,
                    "requires_api_key": true,
                    "safe_for_alpha_probe": true,
                    "probe_model": "builtin-model",
                    "metadata": {}
                }
            ])
            .to_string(),
        )
        .unwrap();

        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let saved = upsert_custom_provider_definition(
            &db,
            &config_path,
            ManagedProviderDefinition {
                provider_id: "custom_provider".to_string(),
                display_name: "Custom Provider".to_string(),
                base_url: "https://custom.invalid/v1".to_string(),
                api_key_env: "CUSTOM_PROVIDER_KEY".to_string(),
                model_ids: vec!["custom-model".to_string()],
                class: ProviderClass::Premium,
                supports_tools: true,
            },
        )
        .unwrap();

        assert!(provider_is_custom(&saved));
        assert_eq!(provider_management_origin(&saved), CUSTOM_PROVIDER_ORIGIN);

        let merged = load_managed_provider_configs(&config_path, Some(&db)).unwrap();
        assert_eq!(merged.len(), 2);
        assert!(
            merged
                .iter()
                .any(|provider| provider.provider_id.to_string() == "builtin_provider")
        );
        assert!(
            merged
                .iter()
                .any(|provider| provider.provider_id.to_string() == "custom_provider")
        );
    }

    #[test]
    fn test_delete_custom_provider_definition_clears_provider_state() {
        let temp = tempfile::tempdir().unwrap();
        let config_path = temp.path().join("providers.json");
        fs::write(&config_path, "[]").unwrap();

        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        upsert_custom_provider_definition(
            &db,
            &config_path,
            ManagedProviderDefinition {
                provider_id: "custom_provider".to_string(),
                display_name: "Custom Provider".to_string(),
                base_url: "https://custom.invalid/v1".to_string(),
                api_key_env: "CUSTOM_PROVIDER_KEY".to_string(),
                model_ids: vec!["custom-model".to_string()],
                class: ProviderClass::Premium,
                supports_tools: true,
            },
        )
        .unwrap();
        browser_setting(
            &db,
            &provider_secret_setting_key("custom_provider"),
            Some("secret"),
        )
        .unwrap();
        browser_setting(
            &db,
            &provider_enabled_setting_key("custom_provider"),
            Some("false"),
        )
        .unwrap();

        let removed = delete_custom_provider_definition(&db, "custom_provider")
            .unwrap()
            .expect("removed provider");
        assert_eq!(removed.provider_id.to_string(), "custom_provider");
        assert!(
            browser_setting_value(&db, &provider_secret_setting_key("custom_provider"))
                .unwrap()
                .is_none()
        );
        assert!(
            browser_setting_value(&db, &provider_enabled_setting_key("custom_provider"))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn test_custom_dynamic_tool_definitions_round_trip() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        let saved = upsert_custom_dynamic_tool_definition(
            &db,
            ManagedDynamicToolDefinition {
                tool_id: "custom.read.alias".to_string(),
                display_name: "Custom Read Alias".to_string(),
                description: "Alias around the built-in read tool".to_string(),
                category: "custom_readonly".to_string(),
                delegate_tool_id: "project.files.read".to_string(),
                enabled_by_default: true,
            },
        )
        .unwrap();

        assert_eq!(saved.tool_id, "custom.read.alias");
        assert_eq!(saved.delegate_tool_id, "project.files.read");

        let loaded = load_custom_dynamic_tool_definitions(&db).unwrap();
        assert_eq!(loaded, vec![saved]);
    }

    #[test]
    fn test_delete_custom_dynamic_tool_definition_clears_tool_state() {
        let db = Database::open_in_memory().unwrap();
        db.migrate().unwrap();

        upsert_custom_dynamic_tool_definition(
            &db,
            ManagedDynamicToolDefinition {
                tool_id: "custom.read.alias".to_string(),
                display_name: "Custom Read Alias".to_string(),
                description: "Alias around the built-in read tool".to_string(),
                category: "custom_readonly".to_string(),
                delegate_tool_id: "project.files.read".to_string(),
                enabled_by_default: false,
            },
        )
        .unwrap();
        browser_setting(
            &db,
            &dynamic_tool_enabled_setting_key("custom.read.alias"),
            Some("true"),
        )
        .unwrap();

        let removed = delete_custom_dynamic_tool_definition(&db, "custom.read.alias")
            .unwrap()
            .expect("removed tool");
        assert_eq!(removed.tool_id, "custom.read.alias");
        assert!(
            browser_setting_value(&db, &dynamic_tool_enabled_setting_key("custom.read.alias"))
                .unwrap()
                .is_none()
        );
    }
}
