//! Provider traits and the request/response types they exchange.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{AiError, Capabilities};

/// Common identity of every provider instance.
pub trait Provider: Send + Sync {
    /// Stable id from `providers.toml` (also the keychain account name).
    fn id(&self) -> &str;
    /// Human-readable name for the UI.
    fn display_name(&self) -> &str;
    fn capabilities(&self) -> Capabilities;
}

/// A text/chat model.
#[async_trait]
pub trait ChatProvider: Provider {
    /// Run one non-streaming completion.
    async fn chat(&self, req: ChatRequest) -> Result<ChatResponse, AiError>;
}

/// A queue-style generator (images now; video/3D later).
#[async_trait]
pub trait JobProvider: Provider {
    async fn submit(&self, req: JobRequest) -> Result<JobHandle, AiError>;
    async fn poll(&self, handle: &JobHandle) -> Result<JobStatus, AiError>;
    /// Download every output of a finished job into `dest_dir` and return
    /// the written paths. Call promptly: provider URLs usually expire.
    async fn fetch(&self, handle: &JobHandle, dest_dir: &Path) -> Result<Vec<PathBuf>, AiError>;
    /// Rough price of a request, if known. Never authoritative.
    fn estimate_cost(&self, req: &JobRequest) -> Option<CostEstimate>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub text: String,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: Role::User, text: text.into() }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self { role: Role::Assistant, text: text.into() }
    }
}

/// A chat completion request. An empty `model` means "the provider's
/// configured default chat model".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub system: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
}

impl ChatRequest {
    /// Convenience constructor for a single user turn.
    pub fn new(model: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self { model: model.into(), messages: vec![ChatMessage::user(prompt)], ..Self::default() }
    }

    pub fn with_system(mut self, system: impl Into<String>) -> Self {
        self.system = Some(system.into());
        self
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChatResponse {
    /// Concatenated text of the reply.
    pub text: String,
    /// Model that actually answered, if the provider reports it.
    pub model: Option<String>,
    pub usage: Option<Usage>,
    /// Provider-specific stop reason (`stop`, `end_turn`, `MAX_TOKENS`, ...).
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum JobKind {
    Image,
}

/// A generation job. `extra` is merged into the provider's JSON input, so
/// model-specific knobs (`seed`, `num_images`, ...) pass straight through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRequest {
    pub kind: JobKind,
    /// Empty means "the provider's configured default image model".
    pub model: String,
    pub prompt: String,
    pub width: u32,
    pub height: u32,
    pub extra: serde_json::Value,
}

impl JobRequest {
    pub fn image(prompt: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            kind: JobKind::Image,
            model: String::new(),
            prompt: prompt.into(),
            width,
            height,
            extra: serde_json::Value::Null,
        }
    }
}

/// Opaque-ish reference to a submitted job. Serializable so the app can
/// persist it and resume polling after a restart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobHandle {
    pub provider_id: String,
    pub model: String,
    pub request_id: String,
    pub status_url: String,
    pub response_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum JobStatus {
    Queued {
        position: Option<u32>,
    },
    /// `progress` in 0.0..=1.0 when the provider reports it.
    Running {
        progress: Option<f32>,
    },
    Done,
    Failed(String),
}

impl JobStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, JobStatus::Done | JobStatus::Failed(_))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostEstimate {
    pub usd: f64,
    /// How the number was derived, e.g. "1.05 MP x $0.025/MP (approximate)".
    pub basis: String,
}
