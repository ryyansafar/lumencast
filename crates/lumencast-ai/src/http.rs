//! Shared HTTP plumbing for the adapters: client construction, error
//! mapping and secret scrubbing.

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use serde::de::DeserializeOwned;

use crate::config::ProviderEntry;
use crate::error::truncate;
use crate::keys::ApiKey;
use crate::AiError;

/// Everything an adapter needs to talk to one configured provider.
#[derive(Clone)]
pub struct AdapterConfig {
    pub id: String,
    pub display_name: String,
    /// Base URL without trailing slash.
    pub base_url: String,
    pub chat_model: Option<String>,
    pub image_model: Option<String>,
    pub key: Option<ApiKey>,
    pub client: reqwest::Client,
}

impl std::fmt::Debug for AdapterConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdapterConfig")
            .field("id", &self.id)
            .field("base_url", &self.base_url)
            .field("chat_model", &self.chat_model)
            .field("image_model", &self.image_model)
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

impl AdapterConfig {
    pub fn from_entry(entry: &ProviderEntry, key: Option<ApiKey>, client: reqwest::Client) -> Self {
        Self {
            id: entry.id.clone(),
            display_name: entry.display_name(),
            base_url: entry.base_url(),
            chat_model: entry.models.chat.clone(),
            image_model: entry.models.image.clone(),
            key,
            client,
        }
    }

    /// `requested` if non-empty, else the configured default for `what`.
    pub(crate) fn pick_model<'a>(
        &'a self,
        requested: &'a str,
        default: Option<&'a String>,
        what: &str,
    ) -> Result<&'a str, AiError> {
        if !requested.trim().is_empty() {
            return Ok(requested.trim());
        }
        default.map(String::as_str).ok_or_else(|| {
            AiError::Config(format!("no {what} model given and provider '{}' has no default `models.{what}`", self.id))
        })
    }

    pub(crate) fn require_key(&self) -> Result<&ApiKey, AiError> {
        self.key.as_ref().ok_or_else(|| {
            AiError::Auth(format!(
                "no API key set for '{}'; add one in the app or set {}",
                self.id,
                crate::keys::env_var_name(&self.id)
            ))
        })
    }
}

/// HTTP client with sane timeouts for model calls (generation can be slow).
pub fn default_client() -> Result<reqwest::Client, AiError> {
    reqwest::Client::builder()
        .user_agent(concat!("lumencast-lumencast-ai/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| AiError::Config(format!("cannot initialise HTTP client: {e}")))
}

/// Header value for a secret, marked sensitive so it never shows in debug output.
pub(crate) fn secret_header(value: &str) -> Result<HeaderValue, AiError> {
    let mut v = HeaderValue::from_str(value)
        .map_err(|_| AiError::Key("the API key contains characters that are not allowed".into()))?;
    v.set_sensitive(true);
    Ok(v)
}

pub(crate) fn map_reqwest(e: reqwest::Error) -> AiError {
    if e.is_timeout() {
        return AiError::Timeout;
    }
    if e.is_connect() {
        let host = e
            .url()
            .and_then(|u| u.host_str().map(|h| format!("{h}:{}", u.port_or_known_default().unwrap_or(0))))
            .unwrap_or_else(|| "the server".into());
        return AiError::Http {
            status: None,
            message: format!("could not connect to {host}. Is the server running and the base URL correct?"),
        };
    }
    AiError::Http { status: None, message: e.without_url().to_string() }
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let v = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    v.parse::<f64>().ok().filter(|s| s.is_finite() && *s >= 0.0).map(Duration::from_secs_f64)
}

/// Remove the key from text that came back from a provider.
pub(crate) fn scrub(text: &str, key: Option<&ApiKey>) -> String {
    match key {
        Some(k) if text.contains(k.expose()) => text.replace(k.expose(), "***"),
        _ => text.to_string(),
    }
}

/// Send a request and decode a JSON body, mapping HTTP errors.
pub(crate) async fn send_json<T: DeserializeOwned>(
    rb: reqwest::RequestBuilder,
    key: Option<&ApiKey>,
) -> Result<T, AiError> {
    let resp = rb.send().await.map_err(map_reqwest)?;
    let status = resp.status();
    let wait = retry_after(resp.headers());
    let body = scrub(&resp.text().await.map_err(map_reqwest)?, key);
    if !status.is_success() {
        tracing::debug!(status = status.as_u16(), "provider returned an error status");
        return Err(AiError::from_status(status.as_u16(), &body, wait));
    }
    serde_json::from_str(&body)
        .map_err(|e| AiError::Provider(format!("unexpected response format ({e}): {}", truncate(&body, 300))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrub_removes_key() {
        let k = ApiKey::new("sk-secret").unwrap();
        assert_eq!(scrub("bad key sk-secret!", Some(&k)), "bad key ***!");
        assert_eq!(format!("{k:?}"), "ApiKey(***)");
    }

    #[test]
    fn retry_after_seconds() {
        let mut h = HeaderMap::new();
        h.insert(RETRY_AFTER, HeaderValue::from_static("7"));
        assert_eq!(retry_after(&h), Some(Duration::from_secs(7)));
        h.insert(RETRY_AFTER, HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT"));
        assert_eq!(retry_after(&h), None);
    }
}
