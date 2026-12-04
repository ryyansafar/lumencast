//! Turn a [`Config`] plus a [`KeyStore`] into live provider instances.

use std::sync::Arc;

use crate::chat::{Anthropic, Gemini, OpenAiCompatible};
use crate::config::{Config, ProviderEntry, ProviderKind};
use crate::http::{default_client, AdapterConfig};
use crate::jobs::Fal;
use crate::keys::{env_var_name, resolve_key_with_env, KeyStore};
use crate::provider::{ChatProvider, JobProvider};
use crate::AiError;

/// Why a configured provider was not instantiated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedProvider {
    pub id: String,
    pub reason: String,
}

/// All usable providers. Cheap to clone (everything is behind `Arc`).
#[derive(Clone, Default)]
pub struct Registry {
    chat: Vec<Arc<dyn ChatProvider>>,
    jobs: Vec<Arc<dyn JobProvider>>,
    skipped: Vec<SkippedProvider>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("chat", &self.chat.iter().map(|p| p.id()).collect::<Vec<_>>())
            .field("jobs", &self.jobs.iter().map(|p| p.id()).collect::<Vec<_>>())
            .field("skipped", &self.skipped)
            .finish()
    }
}

impl Registry {
    /// Build using the process environment and `store` for keys.
    pub fn build(config: &Config, store: &dyn KeyStore) -> Result<Self, AiError> {
        let env = |name: &str| std::env::var(name).ok();
        Self::build_with(config, store, &env, default_client()?)
    }

    /// Fully injectable variant (tests, custom HTTP clients).
    ///
    /// Providers that need a key but have none, or whose kind is not
    /// implemented yet, are listed in [`Registry::skipped`] instead of
    /// failing the whole build. Keychain errors are also reported per
    /// provider.
    pub fn build_with(
        config: &Config,
        store: &dyn KeyStore,
        env: &dyn Fn(&str) -> Option<String>,
        client: reqwest::Client,
    ) -> Result<Self, AiError> {
        config.validate()?;
        let mut reg = Registry::default();
        for entry in &config.providers {
            if let Err(reason) = reg.add(entry, store, env, &client) {
                tracing::info!(provider = %entry.id, %reason, "provider skipped");
                reg.skipped.push(SkippedProvider { id: entry.id.clone(), reason });
            }
        }
        Ok(reg)
    }

    fn add(
        &mut self,
        entry: &ProviderEntry,
        store: &dyn KeyStore,
        env: &dyn Fn(&str) -> Option<String>,
        client: &reqwest::Client,
    ) -> Result<(), String> {
        let key = resolve_key_with_env(&entry.id, store, env).map_err(|e| e.to_string())?.map(|(k, _)| k);
        if key.is_none() && entry.requires_key() {
            return Err(format!("no API key (add one in the app or set {})", env_var_name(&entry.id)));
        }
        let cfg = AdapterConfig::from_entry(entry, key, client.clone());
        match entry.kind {
            ProviderKind::OpenaiCompatible | ProviderKind::Ollama => {
                self.chat.push(Arc::new(OpenAiCompatible::new(cfg)))
            }
            ProviderKind::Anthropic => self.chat.push(Arc::new(Anthropic::new(cfg))),
            ProviderKind::Gemini => self.chat.push(Arc::new(Gemini::new(cfg))),
            ProviderKind::Fal => self.jobs.push(Arc::new(Fal::new(cfg))),
            ProviderKind::Comfyui => return Err("ComfyUI support is not implemented yet".into()),
        }
        Ok(())
    }

    pub fn chat_providers(&self) -> &[Arc<dyn ChatProvider>] {
        &self.chat
    }

    pub fn job_providers(&self) -> &[Arc<dyn JobProvider>] {
        &self.jobs
    }

    pub fn chat(&self, id: &str) -> Option<Arc<dyn ChatProvider>> {
        self.chat.iter().find(|p| p.id() == id).cloned()
    }

    pub fn job(&self, id: &str) -> Option<Arc<dyn JobProvider>> {
        self.jobs.iter().find(|p| p.id() == id).cloned()
    }

    /// Configured providers that could not be used, with a reason for the UI.
    pub fn skipped(&self) -> &[SkippedProvider] {
        &self.skipped
    }
}
