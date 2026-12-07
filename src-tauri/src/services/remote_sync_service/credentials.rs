//! Provider credentials are never serialized directly to sync_state. All records
//! are read/migrated in one transaction before any plaintext is returned.
use super::{
    get_sync_state_value, set_sync_state_value, validate_provider_config, CliplyError, Connection,
    SyncProviderConfig, CONFIG_KEY, FTP_CONFIG_KEY, LOCAL_FOLDER_CONFIG_KEY, WEBDAV_CONFIG_KEY,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};

const KEYS: [&str; 4] = [
    CONFIG_KEY,
    LOCAL_FOLDER_CONFIG_KEY,
    WEBDAV_CONFIG_KEY,
    FTP_CONFIG_KEY,
];
const STORAGE_VERSION: u32 = 1;

// Separate wire format: no ambiguous password prefix and no plaintext fallback
// when a protected record is corrupt or belongs to a different Windows user.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProtectedConfig {
    credential_version: u32,
    config: SyncProviderConfig,
    protected_password: String,
}

trait Protector {
    fn protect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError>;
    fn unprotect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError>;
}

struct Dpapi;
impl Protector for Dpapi {
    fn protect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError> {
        #[cfg(target_os = "windows")]
        {
            crate::platform::secure_storage::protect_bytes(value)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = value;
            Err(storage_error())
        }
    }

    fn unprotect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError> {
        #[cfg(target_os = "windows")]
        {
            crate::platform::secure_storage::unprotect_bytes(value)
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = value;
            Err(storage_error())
        }
    }
}

fn storage_error() -> CliplyError {
    // Do not include serde/DPAPI/SQL error details: malformed values and injected
    // storage errors can contain credentials. Preserve the original record.
    CliplyError::Sync("同步登录凭据无法安全读取或保存，原有配置已保留。".into())
}

pub(super) fn load(
    connection: &Connection,
    key: &str,
) -> Result<Option<SyncProviderConfig>, CliplyError> {
    let configs = load_all(connection, &Dpapi)?;
    Ok(configs
        .into_iter()
        .find_map(|(stored_key, config)| (stored_key == key).then_some(config)))
}

pub(super) fn save(
    connection: &Connection,
    config: SyncProviderConfig,
) -> Result<SyncProviderConfig, CliplyError> {
    save_with(connection, config, &Dpapi)
}

fn cache_key(config: &SyncProviderConfig) -> Option<&'static str> {
    match config {
        SyncProviderConfig::LocalFolder { .. } => Some(LOCAL_FOLDER_CONFIG_KEY),
        SyncProviderConfig::Webdav { .. } => Some(WEBDAV_CONFIG_KEY),
        SyncProviderConfig::Ftp { .. } => Some(FTP_CONFIG_KEY),
        _ => None,
    }
}

fn password_mut(config: &mut SyncProviderConfig) -> Option<&mut String> {
    match config {
        SyncProviderConfig::Webdav { password, .. } | SyncProviderConfig::Ftp { password, .. } => {
            Some(password)
        }
        _ => None,
    }
}

fn password(config: &SyncProviderConfig) -> Option<&str> {
    match config {
        SyncProviderConfig::Webdav { password, .. } | SyncProviderConfig::Ftp { password, .. } => {
            Some(password)
        }
        _ => None,
    }
}

fn encode(config: &SyncProviderConfig, protector: &impl Protector) -> Result<String, CliplyError> {
    let mut redacted = config.clone();
    let Some(secret) = password_mut(&mut redacted) else {
        return serde_json::to_string(config).map_err(|_| storage_error());
    };
    let encrypted = protector
        .protect(secret.as_bytes())
        .map_err(|_| storage_error())?;
    if encrypted.is_empty() {
        return Err(storage_error());
    }
    secret.clear();
    serde_json::to_string(&ProtectedConfig {
        credential_version: STORAGE_VERSION,
        config: redacted,
        protected_password: STANDARD.encode(encrypted),
    })
    .map_err(|_| storage_error())
}

fn decode(
    raw: &str,
    protector: &impl Protector,
) -> Result<(SyncProviderConfig, bool), CliplyError> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|_| storage_error())?;
    if value.get("credentialVersion").is_some()
        || value.get("protectedPassword").is_some()
        || value.get("config").is_some()
    {
        let mut stored: ProtectedConfig =
            serde_json::from_value(value).map_err(|_| storage_error())?;
        if stored.credential_version != STORAGE_VERSION {
            return Err(storage_error());
        }
        let secret = password_mut(&mut stored.config).ok_or_else(storage_error)?;
        if !secret.is_empty() {
            return Err(storage_error());
        }
        let encrypted = STANDARD
            .decode(stored.protected_password)
            .map_err(|_| storage_error())?;
        let plaintext = protector
            .unprotect(&encrypted)
            .map_err(|_| storage_error())?;
        *secret = String::from_utf8(plaintext).map_err(|_| storage_error())?;
        Ok((stored.config, false))
    } else {
        let config: SyncProviderConfig =
            serde_json::from_value(value).map_err(|_| storage_error())?;
        let legacy = password(&config).is_some();
        Ok((config, legacy))
    }
}

fn read_and_migrate(
    connection: &Connection,
    protector: &impl Protector,
) -> Result<Vec<(&'static str, SyncProviderConfig)>, CliplyError> {
    let mut configs = Vec::new();
    let mut migrations = Vec::new();
    for key in KEYS {
        if let Some(raw) = get_sync_state_value(connection, key).map_err(|_| storage_error())? {
            let (config, legacy) = decode(&raw, protector)?;
            if legacy {
                migrations.push((key, encode(&config, protector)?));
            }
            configs.push((key, config));
        }
    }
    // Encrypt/decrypt every record successfully before replacing any legacy row.
    for (key, protected) in migrations {
        set_sync_state_value(connection, key, &protected).map_err(|_| storage_error())?;
    }
    Ok(configs)
}

fn load_all(
    connection: &Connection,
    protector: &impl Protector,
) -> Result<Vec<(&'static str, SyncProviderConfig)>, CliplyError> {
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| storage_error())?;
    let configs = read_and_migrate(&transaction, protector)?;
    transaction.commit().map_err(|_| storage_error())?;
    Ok(configs)
}

fn save_with(
    connection: &Connection,
    mut config: SyncProviderConfig,
    protector: &impl Protector,
) -> Result<SyncProviderConfig, CliplyError> {
    // Validate the identity even when an explicit new password was supplied.
    let requested_identity = connection_identity(&config)?;
    let transaction = connection
        .unchecked_transaction()
        .map_err(|_| storage_error())?;
    let saved = read_and_migrate(&transaction, protector)?;
    if password(&config) == Some("") {
        let secret = saved.iter().find_map(|(key, candidate)| {
            if *key != CONFIG_KEY && Some(*key) != cache_key(&config) {
                return None;
            }
            if requested_identity.is_some()
                && connection_identity(candidate).ok().flatten() == requested_identity
            {
                password(candidate).filter(|value| !value.is_empty())
            } else {
                None
            }
        });
        let secret = secret.ok_or_else(|| {
            CliplyError::Sync("连接身份已变更或没有已保存的凭据，请输入登录密码。".into())
        })?;
        *password_mut(&mut config).ok_or_else(storage_error)? = secret.to_string();
    }
    validate_provider_config(&config)?;
    let protected = encode(&config, protector)?;
    set_sync_state_value(&transaction, CONFIG_KEY, &protected).map_err(|_| storage_error())?;
    if let Some(key) = cache_key(&config) {
        set_sync_state_value(&transaction, key, &protected).map_err(|_| storage_error())?;
    }
    transaction.commit().map_err(|_| storage_error())?;
    Ok(config)
}

#[derive(PartialEq, Eq)]
struct ConnectionIdentity {
    protocol: String,
    host: String,
    port: u16,
    username: String,
    secure: bool,
}

fn connection_identity(
    config: &SyncProviderConfig,
) -> Result<Option<ConnectionIdentity>, CliplyError> {
    let invalid = || CliplyError::Sync("同步服务器地址无效（地址中不能包含登录凭据）。".into());
    match config {
        SyncProviderConfig::Webdav { url, username, .. } => {
            let parsed = url::Url::parse(url.trim()).map_err(|_| invalid())?;
            if !matches!(parsed.scheme(), "http" | "https")
                || !parsed.username().is_empty()
                || parsed.password().is_some()
            {
                return Err(invalid());
            }
            Ok(Some(ConnectionIdentity {
                protocol: parsed.scheme().into(),
                host: parsed.host_str().ok_or_else(invalid)?.to_ascii_lowercase(),
                port: parsed.port_or_known_default().ok_or_else(invalid)?,
                // Providers send usernames verbatim; do not fold case/whitespace.
                username: username.clone(),
                secure: parsed.scheme() == "https",
            }))
        }
        SyncProviderConfig::Ftp {
            host,
            port,
            username,
            secure,
            ..
        } => {
            let host = host.trim();
            let normalized = if let Ok(ip) = host.parse::<std::net::IpAddr>() {
                ip.to_string()
            } else {
                if host.is_empty()
                    || host.chars().any(|c| {
                        c.is_whitespace()
                            || matches!(c, '/' | '\\' | '@' | ':' | '?' | '#' | '[' | ']')
                    })
                {
                    return Err(invalid());
                }
                host.to_ascii_lowercase()
            };
            Ok(Some(ConnectionIdentity {
                protocol: "ftp".into(),
                host: normalized,
                port: *port,
                username: username.clone(),
                secure: *secure,
            }))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests;
