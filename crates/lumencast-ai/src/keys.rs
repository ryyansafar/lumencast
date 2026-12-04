//! API key storage and resolution.
//!
//! Resolution order for provider `id`:
//! 1. env var [`env_var_name(id)`](env_var_name), e.g. `OPENAI_API_KEY`;
//! 2. the [`KeyStore`] (OS keychain in the app: service `"lumencast"`,
//!    account = provider id).
//!
//! Keys are wrapped in [`ApiKey`], whose `Debug` output is redacted, and
//! are never logged.

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use crate::AiError;

/// Keychain service name used by [`KeyringStore`].
pub const KEYCHAIN_SERVICE: &str = "lumencast";

/// A secret API key. `Debug` prints `ApiKey(***)`; use [`ApiKey::expose`]
/// only where the key goes into a request header.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Trims whitespace (pasted keys often carry a newline). Returns `None`
    /// for an empty key.
    pub fn new(key: impl AsRef<str>) -> Option<Self> {
        let k = key.as_ref().trim();
        (!k.is_empty()).then(|| Self(k.to_string()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(***)")
    }
}

/// Where keys live. Implementations must never log key values.
pub trait KeyStore: Send + Sync {
    fn get(&self, provider_id: &str) -> Result<Option<ApiKey>, AiError>;
    fn set(&self, provider_id: &str, key: &ApiKey) -> Result<(), AiError>;
    /// Deleting a key that does not exist is not an error.
    fn delete(&self, provider_id: &str) -> Result<(), AiError>;
}

/// `open-router.eu` -> `OPEN_ROUTER_EU_API_KEY`.
pub fn env_var_name(provider_id: &str) -> String {
    let stem: String =
        provider_id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect();
    format!("{stem}_API_KEY")
}

/// Where a resolved key came from (for UI hints; never the key itself).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Env,
    Store,
}

/// Resolve a key with an injectable environment lookup (used by tests).
pub fn resolve_key_with_env(
    provider_id: &str,
    store: &dyn KeyStore,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<(ApiKey, KeySource)>, AiError> {
    let var = env_var_name(provider_id);
    if let Some(key) = env(&var).and_then(ApiKey::new) {
        tracing::debug!(provider = provider_id, source = "env", "resolved API key");
        return Ok(Some((key, KeySource::Env)));
    }
    let stored = store.get(provider_id)?;
    if stored.is_some() {
        tracing::debug!(provider = provider_id, source = "keystore", "resolved API key");
    }
    Ok(stored.map(|k| (k, KeySource::Store)))
}

/// Resolve a key using the process environment, then `store`.
pub fn resolve_key(provider_id: &str, store: &dyn KeyStore) -> Result<Option<ApiKey>, AiError> {
    let env = |name: &str| std::env::var(name).ok();
    Ok(resolve_key_with_env(provider_id, store, &env)?.map(|(k, _)| k))
}

/// Store a key (trimmed). An empty key deletes the entry instead.
pub fn set_key(store: &dyn KeyStore, provider_id: &str, key: &str) -> Result<(), AiError> {
    match ApiKey::new(key) {
        Some(k) => store.set(provider_id, &k),
        None => store.delete(provider_id),
    }
}

pub fn get_key(store: &dyn KeyStore, provider_id: &str) -> Result<Option<ApiKey>, AiError> {
    store.get(provider_id)
}

pub fn delete_key(store: &dyn KeyStore, provider_id: &str) -> Result<(), AiError> {
    store.delete(provider_id)
}

/// OS keychain via the `keyring` crate: macOS Keychain, Windows Credential
/// Manager, Secret Service on Linux/BSD.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringStore;

impl KeyringStore {
    fn entry(provider_id: &str) -> Result<keyring::Entry, AiError> {
        keyring::Entry::new(KEYCHAIN_SERVICE, provider_id).map_err(|e| key_err(provider_id, &e))
    }
}

impl KeyStore for KeyringStore {
    fn get(&self, provider_id: &str) -> Result<Option<ApiKey>, AiError> {
        match Self::entry(provider_id)?.get_password() {
            Ok(k) => Ok(ApiKey::new(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(key_err(provider_id, &e)),
        }
    }

    fn set(&self, provider_id: &str, key: &ApiKey) -> Result<(), AiError> {
        Self::entry(provider_id)?.set_password(key.expose()).map_err(|e| key_err(provider_id, &e))
    }

    fn delete(&self, provider_id: &str) -> Result<(), AiError> {
        match Self::entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(key_err(provider_id, &e)),
        }
    }
}

/// Some keyring errors carry the raw secret bytes; never format those.
fn key_err(provider_id: &str, e: &keyring::Error) -> AiError {
    let detail = match e {
        keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
            "the stored key is not valid text; delete and re-enter it".to_string()
        }
        keyring::Error::Ambiguous(_) => "several keychain items match; remove duplicates".into(),
        keyring::Error::NoDefaultStore => "no OS keychain is available on this system".into(),
        other => other.to_string(),
    };
    AiError::Key(format!("keychain entry '{provider_id}': {detail}"))
}

/// In-memory store for tests and headless use.
#[derive(Debug, Default)]
pub struct MemoryKeyStore {
    keys: Mutex<HashMap<String, ApiKey>>,
}

impl MemoryKeyStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builder-style helper: `MemoryKeyStore::new().with("openai", "sk-...")`.
    pub fn with(self, provider_id: &str, key: &str) -> Self {
        if let Some(k) = ApiKey::new(key) {
            self.lock().insert(provider_id.to_string(), k);
        }
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, ApiKey>> {
        self.keys.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl KeyStore for MemoryKeyStore {
    fn get(&self, provider_id: &str) -> Result<Option<ApiKey>, AiError> {
        Ok(self.lock().get(provider_id).cloned())
    }

    fn set(&self, provider_id: &str, key: &ApiKey) -> Result<(), AiError> {
        self.lock().insert(provider_id.to_string(), key.clone());
        Ok(())
    }

    fn delete(&self, provider_id: &str) -> Result<(), AiError> {
        self.lock().remove(provider_id);
        Ok(())
    }
}
