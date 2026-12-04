//! Error type shared by every provider adapter.
//!
//! Messages are written for end users (they end up in the app's UI) and
//! never contain API keys: adapters scrub the key from any provider text
//! before building an [`AiError`].

use std::time::Duration;

/// Longest provider-supplied message we keep, in characters.
const MAX_DETAIL: usize = 600;

/// Everything that can go wrong while talking to an AI provider.
#[derive(Debug, thiserror::Error)]
pub enum AiError {
    /// Network failure or an HTTP status without a more specific mapping.
    #[error("{}", http_message(*status, message))]
    Http { status: Option<u16>, message: String },
    /// HTTP 401/403: the key is missing, wrong or lacks permission.
    #[error("The provider rejected the API key ({0}). Check the key for this provider in the AI settings.")]
    Auth(String),
    /// HTTP 429.
    #[error("{}", rate_limited_message(*retry_after))]
    RateLimited { retry_after: Option<Duration> },
    /// HTTP 402, or a provider message saying the balance/quota is used up.
    #[error("Your account with this provider is out of credits or quota ({0}).")]
    InsufficientCredits(String),
    /// The provider answered, but with an error or an unexpected payload.
    #[error("The provider returned an error: {0}")]
    Provider(String),
    /// Bad or missing configuration (providers.toml, model names, ...).
    #[error("Configuration problem: {0}")]
    Config(String),
    /// Problem reading or writing the OS keychain.
    #[error("API key storage problem: {0}")]
    Key(String),
    /// Local file I/O failed (e.g. writing a downloaded image).
    #[error("File error: {0}")]
    Io(String),
    /// The request or job took too long.
    #[error("The provider took too long to respond.")]
    Timeout,
    /// The caller cancelled the operation.
    #[error("The operation was cancelled.")]
    Cancelled,
}

fn http_message(status: Option<u16>, message: &str) -> String {
    match status {
        Some(code) => format!("HTTP {code} from the provider: {message}"),
        None => format!("Network error: {message}"),
    }
}

fn rate_limited_message(retry_after: Option<Duration>) -> String {
    match retry_after {
        Some(d) => format!("The provider is rate limiting requests; try again in {} s.", d.as_secs().max(1)),
        None => "The provider is rate limiting requests; try again in a moment.".into(),
    }
}

impl From<std::io::Error> for AiError {
    fn from(e: std::io::Error) -> Self {
        AiError::Io(e.to_string())
    }
}

impl AiError {
    /// Map a non-success HTTP response to an error.
    ///
    /// `body` is the raw response body; a human-readable message is pulled
    /// out of the usual JSON error shapes (`error.message`, `error`,
    /// `detail`, `message`). The caller must already have scrubbed secrets.
    pub fn from_status(status: u16, body: &str, retry_after: Option<Duration>) -> Self {
        let detail = extract_message(body).unwrap_or_else(|| default_reason(status));
        let lower = body.to_ascii_lowercase();
        let out_of_credit = lower.contains("insufficient_quota")
            || lower.contains("credit balance")
            || lower.contains("exhausted balance")
            || lower.contains("insufficient credits")
            || lower.contains("insufficient balance");
        match status {
            402 => AiError::InsufficientCredits(detail),
            _ if out_of_credit && matches!(status, 400 | 403 | 429) => AiError::InsufficientCredits(detail),
            401 | 403 => AiError::Auth(detail),
            429 => AiError::RateLimited { retry_after },
            408 | 504 => AiError::Timeout,
            _ => AiError::Http { status: Some(status), message: detail },
        }
    }

    /// True for errors where retrying the same request later may succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(self, AiError::RateLimited { .. } | AiError::Timeout | AiError::Http { status: None, .. })
            || matches!(self, AiError::Http { status: Some(s), .. } if *s >= 500)
    }
}

fn default_reason(status: u16) -> String {
    match status {
        401 => "unauthorized".into(),
        403 => "forbidden".into(),
        402 => "payment required".into(),
        404 => "not found - check the base URL and model name".into(),
        _ => format!("status {status}"),
    }
}

/// Pull a readable message out of a provider error body.
pub(crate) fn extract_message(body: &str) -> Option<String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return None;
    }
    let msg = match serde_json::from_str::<serde_json::Value>(trimmed) {
        Ok(v) => json_message(&v).unwrap_or_else(|| trimmed.to_string()),
        Err(_) => trimmed.to_string(),
    };
    Some(truncate(&msg, MAX_DETAIL))
}

fn json_message(v: &serde_json::Value) -> Option<String> {
    let as_text = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Null => None,
        other => Some(other.to_string()),
    };
    if let Some(m) = v.pointer("/error/message").and_then(as_text) {
        return Some(m);
    }
    for key in ["error", "detail", "message"] {
        if let Some(m) = v.get(key).and_then(as_text) {
            return Some(m);
        }
    }
    None
}

pub(crate) fn truncate(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}...", &s[..idx]),
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_mapping() {
        assert!(matches!(AiError::from_status(401, "", None), AiError::Auth(_)));
        assert!(matches!(AiError::from_status(403, "", None), AiError::Auth(_)));
        assert!(matches!(AiError::from_status(402, "", None), AiError::InsufficientCredits(_)));
        assert!(matches!(
            AiError::from_status(429, "{}", Some(Duration::from_secs(3))),
            AiError::RateLimited { retry_after: Some(_) }
        ));
        let quota = r#"{"error":{"message":"You exceeded your current quota","code":"insufficient_quota"}}"#;
        assert!(matches!(AiError::from_status(429, quota, None), AiError::InsufficientCredits(_)));
        match AiError::from_status(500, r#"{"error":{"message":"boom"}}"#, None) {
            AiError::Http { status, message } => {
                assert_eq!(status, Some(500));
                assert_eq!(message, "boom");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn extracts_common_shapes() {
        assert_eq!(extract_message(r#"{"detail":"nope"}"#).unwrap(), "nope");
        assert_eq!(extract_message(r#"{"error":"bad"}"#).unwrap(), "bad");
        assert_eq!(extract_message("plain text").unwrap(), "plain text");
        assert!(extract_message("  ").is_none());
        assert_eq!(truncate("abcdef", 3), "abc...");
    }

    #[test]
    fn display_is_friendly() {
        let e = AiError::RateLimited { retry_after: Some(Duration::from_secs(20)) };
        assert!(e.to_string().contains("20 s"));
        let e = AiError::Http { status: None, message: "connection refused".into() };
        assert_eq!(e.to_string(), "Network error: connection refused");
    }
}
