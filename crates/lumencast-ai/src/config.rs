//! `providers.toml`: which providers exist, where they live and which
//! models to use. API keys are never stored here (see [`crate::keys`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::AiError;

/// File name inside `<config_dir>/lumencast/`.
pub const CONFIG_FILE: &str = "providers.toml";

/// Field names that look like secrets. Loading a file containing any of
/// them in a provider table fails, so a pasted key never sits in plain text.
const SECRET_FIELDS: [&str; 6] = ["key", "api_key", "apikey", "token", "secret", "password"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// Any OpenAI-style `/chat/completions` server.
    OpenaiCompatible,
    Anthropic,
    Gemini,
    /// Ollama via its OpenAI-compatible `/v1` endpoint (no key).
    Ollama,
    /// fal.ai queue API (image jobs).
    Fal,
    /// Local ComfyUI server (not implemented yet).
    Comfyui,
}

impl ProviderKind {
    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::OpenaiCompatible => "https://api.openai.com/v1",
            ProviderKind::Anthropic => "https://api.anthropic.com",
            ProviderKind::Gemini => "https://generativelanguage.googleapis.com",
            ProviderKind::Ollama => "http://localhost:11434/v1",
            ProviderKind::Fal => "https://queue.fal.run",
            ProviderKind::Comfyui => "http://127.0.0.1:8188",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Models {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderEntry {
    /// Unique id: lowercase letters, digits, `-` and `_`.
    pub id: String,
    pub kind: ProviderKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Overrides [`ProviderKind::default_base_url`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default)]
    pub models: Models,
}

impl ProviderEntry {
    pub fn new(id: impl Into<String>, kind: ProviderKind) -> Self {
        Self { id: id.into(), kind, display_name: None, base_url: None, models: Models::default() }
    }

    /// Effective base URL without a trailing slash.
    pub fn base_url(&self) -> String {
        self.base_url.as_deref().unwrap_or(self.kind.default_base_url()).trim_end_matches('/').to_string()
    }

    pub fn display_name(&self) -> String {
        self.display_name.clone().unwrap_or_else(|| self.id.clone())
    }

    /// Whether a request without an API key is pointless. Local servers
    /// (Ollama, ComfyUI, anything on localhost) work without one.
    pub fn requires_key(&self) -> bool {
        match self.kind {
            ProviderKind::Ollama | ProviderKind::Comfyui => false,
            _ => !is_local_url(&self.base_url()),
        }
    }
}

/// True for `localhost`, `127.x`, `::1` and `0.0.0.0` hosts.
pub fn is_local_url(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split('/').next().unwrap_or("");
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost") || host.starts_with("127.") || host == "::1" || host == "0.0.0.0"
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(rename = "provider", default)]
    pub providers: Vec<ProviderEntry>,
}

impl Config {
    pub fn get(&self, id: &str) -> Option<&ProviderEntry> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// Insert or replace the entry with the same id.
    pub fn upsert(&mut self, entry: ProviderEntry) {
        match self.providers.iter_mut().find(|p| p.id == entry.id) {
            Some(slot) => *slot = entry,
            None => self.providers.push(entry),
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<ProviderEntry> {
        let idx = self.providers.iter().position(|p| p.id == id)?;
        Some(self.providers.remove(idx))
    }

    /// Check ids are valid and unique.
    pub fn validate(&self) -> Result<(), AiError> {
        let mut seen = std::collections::HashSet::new();
        for p in &self.providers {
            validate_id(&p.id)?;
            if !seen.insert(p.id.as_str()) {
                return Err(AiError::Config(format!("duplicate provider id '{}'", p.id)));
            }
        }
        Ok(())
    }

    /// Parse TOML text, refusing anything that looks like a stored secret.
    pub fn from_toml(text: &str) -> Result<Self, AiError> {
        let raw: toml::Value = toml::from_str(text).map_err(|e| AiError::Config(e.to_string()))?;
        reject_secret_fields(&raw)?;
        let cfg: Config = raw.try_into().map_err(|e: toml::de::Error| AiError::Config(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_toml(&self) -> Result<String, AiError> {
        toml::to_string_pretty(self).map_err(|e| AiError::Config(e.to_string()))
    }
}

fn validate_id(id: &str) -> Result<(), AiError> {
    let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(AiError::Config(format!("invalid provider id '{id}': use lowercase letters, digits, '-' or '_'")))
    }
}

fn reject_secret_fields(raw: &toml::Value) -> Result<(), AiError> {
    let Some(list) = raw.get("provider").and_then(|v| v.as_array()) else {
        return Ok(());
    };
    for entry in list.iter().filter_map(|v| v.as_table()) {
        if let Some(field) = entry.keys().find(|k| SECRET_FIELDS.contains(&k.to_ascii_lowercase().as_str())) {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            return Err(AiError::Config(format!(
                "provider '{id}' has a '{field}' field: API keys must not be stored in {CONFIG_FILE}. \
                 Remove it and store the key in the OS keychain or the {} environment variable.",
                crate::keys::env_var_name(id)
            )));
        }
    }
    Ok(())
}

/// `<config_dir>/lumencast/providers.toml`, if the platform has a config dir.
pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("lumencast").join(CONFIG_FILE))
}

/// Load a config file.
pub fn load(path: &Path) -> Result<Config, AiError> {
    let text =
        std::fs::read_to_string(path).map_err(|e| AiError::Config(format!("cannot read {}: {e}", path.display())))?;
    Config::from_toml(&text).map_err(|e| match e {
        AiError::Config(m) => AiError::Config(format!("{}: {m}", path.display())),
        other => other,
    })
}

/// Load `path`, or return [`default_config`] if it does not exist yet.
pub fn load_or_default(path: &Path) -> Result<Config, AiError> {
    if path.exists() {
        load(path)
    } else {
        Ok(default_config())
    }
}

const SAVE_HEADER: &str = "# lumencast AI providers. API keys are NOT stored in this file:\n\
# they live in the OS keychain (service \"lumencast\") or in <ID>_API_KEY env vars.\n\n";

/// Write the config atomically (temp file + rename), creating parent dirs.
pub fn save(path: &Path, config: &Config) -> Result<(), AiError> {
    config.validate()?;
    let body = config.to_toml()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, format!("{SAVE_HEADER}{body}"))?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Commented starter file. Write it with `std::fs::write` on first run so
/// users get the examples; [`save`] rewrites without comments.
pub fn default_config_toml() -> &'static str {
    include_str!("default_providers.toml")
}

/// The parsed starter config.
pub fn default_config() -> Config {
    Config::from_toml(default_config_toml()).expect("built-in default config is valid")
}
