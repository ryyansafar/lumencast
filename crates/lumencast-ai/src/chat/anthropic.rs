//! Anthropic native Messages API: `POST {base}/v1/messages` with
//! `x-api-key` and `anthropic-version: 2023-06-01`.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::http::{secret_header, send_json, AdapterConfig};
use crate::provider::{ChatProvider, ChatRequest, ChatResponse, Provider, Role, Usage};
use crate::{AiError, Capabilities};

pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// `max_tokens` is mandatory for this API; used when the request has none.
pub const DEFAULT_MAX_TOKENS: u32 = 4096;

#[derive(Debug, Clone)]
pub struct Anthropic {
    cfg: AdapterConfig,
}

impl Anthropic {
    pub fn new(cfg: AdapterConfig) -> Self {
        Self { cfg }
    }

    /// Accepts a base URL with or without the trailing `/v1`.
    pub fn endpoint(&self) -> String {
        let base = self.cfg.base_url.trim_end_matches("/v1");
        format!("{base}/v1/messages")
    }

    pub fn build_body(&self, req: &ChatRequest) -> Result<Value, AiError> {
        let model = self.cfg.pick_model(&req.model, self.cfg.chat_model.as_ref(), "chat")?;
        let messages: Vec<Value> = req
            .messages
            .iter()
            .map(|m| {
                let role = match m.role {
                    Role::User => "user",
                    Role::Assistant => "assistant",
                };
                json!({ "role": role, "content": m.text })
            })
            .collect();
        let mut body = json!({
            "model": model,
            "max_tokens": req.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS),
            "messages": messages,
        });
        if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
            body["system"] = json!(system);
        }
        if let Some(t) = req.temperature {
            body["temperature"] = json!(t.clamp(0.0, 1.0));
        }
        Ok(body)
    }
}

impl Provider for Anthropic {
    fn id(&self) -> &str {
        &self.cfg.id
    }
    fn display_name(&self) -> &str {
        &self.cfg.display_name
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TEXT
    }
}

#[derive(Deserialize)]
struct MessagesResponse {
    #[serde(default)]
    content: Vec<Block>,
    model: Option<String>,
    stop_reason: Option<String>,
    usage: Option<WireUsage>,
}

#[derive(Deserialize)]
struct Block {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct WireUsage {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    output_tokens: u32,
}

#[async_trait]
impl ChatProvider for Anthropic {
    async fn chat(&self, req: ChatRequest) -> Result<ChatResponse, AiError> {
        let key = self.cfg.require_key()?;
        let body = self.build_body(&req)?;
        let rb = self
            .cfg
            .client
            .post(self.endpoint())
            .header("x-api-key", secret_header(key.expose())?)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .json(&body);
        tracing::debug!(provider = %self.cfg.id, url = %self.endpoint(), "chat request");
        let resp: MessagesResponse = send_json(rb, Some(key)).await?;
        let text = resp
            .content
            .iter()
            .filter(|b| b.kind == "text")
            .filter_map(|b| b.text.as_deref())
            .collect::<Vec<_>>()
            .join("");
        Ok(ChatResponse {
            text,
            model: resp.model,
            usage: resp.usage.map(|u| Usage { input_tokens: u.input_tokens, output_tokens: u.output_tokens }),
            finish_reason: resp.stop_reason,
        })
    }
}
