//! OpenAI-style `POST {base}/chat/completions`.
//!
//! Works with OpenAI, OpenRouter, Groq, Together, Mistral, DeepSeek, xAI,
//! LM Studio, llama.cpp server, vLLM and Ollama's `/v1` endpoint. The
//! `Authorization: Bearer` header is only sent when a key is configured,
//! so keyless local servers work.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::http::{secret_header, send_json, AdapterConfig};
use crate::provider::{ChatProvider, ChatRequest, ChatResponse, Provider, Role, Usage};
use crate::{AiError, Capabilities};

#[derive(Debug, Clone)]
pub struct OpenAiCompatible {
    cfg: AdapterConfig,
}

impl OpenAiCompatible {
    pub fn new(cfg: AdapterConfig) -> Self {
        Self { cfg }
    }

    pub fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.cfg.base_url)
    }

    /// JSON body for a request (public for tests and debugging).
    pub fn build_body(&self, req: &ChatRequest) -> Result<Value, AiError> {
        let model = self.cfg.pick_model(&req.model, self.cfg.chat_model.as_ref(), "chat")?;
        let mut messages = Vec::with_capacity(req.messages.len() + 1);
        if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
            messages.push(json!({ "role": "system", "content": system }));
        }
        for m in &req.messages {
            let role = match m.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            messages.push(json!({ "role": role, "content": m.text }));
        }
        let mut body = json!({ "model": model, "messages": messages, "stream": false });
        if let Some(t) = req.temperature {
            body["temperature"] = json!(t);
        }
        if let Some(n) = req.max_tokens {
            body["max_tokens"] = json!(n);
        }
        Ok(body)
    }
}

impl Provider for OpenAiCompatible {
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
struct Completion {
    #[serde(default)]
    choices: Vec<Choice>,
    model: Option<String>,
    usage: Option<WireUsage>,
}

#[derive(Deserialize)]
struct Choice {
    message: Option<WireMessage>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct WireMessage {
    content: Option<Value>,
}

#[derive(Deserialize)]
struct WireUsage {
    #[serde(default)]
    prompt_tokens: u32,
    #[serde(default)]
    completion_tokens: u32,
}

/// `content` is usually a string but may be an array of `{type, text}` parts.
fn content_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(parts) => {
            parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("")
        }
        _ => String::new(),
    }
}

#[async_trait]
impl ChatProvider for OpenAiCompatible {
    async fn chat(&self, req: ChatRequest) -> Result<ChatResponse, AiError> {
        let body = self.build_body(&req)?;
        let mut rb = self.cfg.client.post(self.endpoint()).json(&body);
        if let Some(key) = &self.cfg.key {
            rb = rb.header(reqwest::header::AUTHORIZATION, secret_header(&format!("Bearer {}", key.expose()))?);
        }
        tracing::debug!(provider = %self.cfg.id, url = %self.endpoint(), "chat request");
        let resp: Completion = send_json(rb, self.cfg.key.as_ref()).await?;
        let choice =
            resp.choices.into_iter().next().ok_or_else(|| AiError::Provider("response contained no choices".into()))?;
        let text = choice.message.and_then(|m| m.content).map(|c| content_text(&c)).unwrap_or_default();
        Ok(ChatResponse {
            text,
            model: resp.model,
            usage: resp.usage.map(|u| Usage { input_tokens: u.prompt_tokens, output_tokens: u.completion_tokens }),
            finish_reason: choice.finish_reason,
        })
    }
}
