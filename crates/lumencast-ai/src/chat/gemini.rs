//! Google Gemini `generateContent` REST API:
//! `POST {base}/v1beta/models/{model}:generateContent` with `x-goog-api-key`.

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::http::{secret_header, send_json, AdapterConfig};
use crate::provider::{ChatProvider, ChatRequest, ChatResponse, Provider, Role, Usage};
use crate::{AiError, Capabilities};

#[derive(Debug, Clone)]
pub struct Gemini {
    cfg: AdapterConfig,
}

impl Gemini {
    pub fn new(cfg: AdapterConfig) -> Self {
        Self { cfg }
    }

    /// Accepts model ids with or without the `models/` prefix, and a base
    /// URL with or without `/v1beta`.
    pub fn endpoint(&self, model: &str) -> String {
        let base = self.cfg.base_url.trim_end_matches("/v1beta");
        let model = model.trim_start_matches("models/");
        format!("{base}/v1beta/models/{model}:generateContent")
    }

    pub fn build_body(&self, req: &ChatRequest) -> Value {
        let contents: Vec<Value> = req
            .messages
            .iter()
            .map(|m| {
                let role = match m.role {
                    Role::User => "user",
                    Role::Assistant => "model",
                };
                json!({ "role": role, "parts": [{ "text": m.text }] })
            })
            .collect();
        let mut body = json!({ "contents": contents });
        if let Some(system) = req.system.as_deref().filter(|s| !s.is_empty()) {
            body["systemInstruction"] = json!({ "parts": [{ "text": system }] });
        }
        let mut gen = serde_json::Map::new();
        if let Some(t) = req.temperature {
            gen.insert("temperature".into(), json!(t));
        }
        if let Some(n) = req.max_tokens {
            gen.insert("maxOutputTokens".into(), json!(n));
        }
        if !gen.is_empty() {
            body["generationConfig"] = Value::Object(gen);
        }
        body
    }
}

impl Provider for Gemini {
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
#[serde(rename_all = "camelCase")]
struct GenerateResponse {
    #[serde(default)]
    candidates: Vec<Candidate>,
    prompt_feedback: Option<PromptFeedback>,
    usage_metadata: Option<UsageMetadata>,
    model_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    content: Option<Content>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    text: Option<String>,
    /// Gemini "thinking" models flag reasoning parts with `thought: true`.
    #[serde(default)]
    thought: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptFeedback {
    block_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageMetadata {
    #[serde(default)]
    prompt_token_count: u32,
    #[serde(default)]
    candidates_token_count: u32,
}

#[async_trait]
impl ChatProvider for Gemini {
    async fn chat(&self, req: ChatRequest) -> Result<ChatResponse, AiError> {
        let key = self.cfg.require_key()?;
        let model = self.cfg.pick_model(&req.model, self.cfg.chat_model.as_ref(), "chat")?;
        let url = self.endpoint(model);
        let rb = self
            .cfg
            .client
            .post(&url)
            .header("x-goog-api-key", secret_header(key.expose())?)
            .json(&self.build_body(&req));
        tracing::debug!(provider = %self.cfg.id, url = %url, "chat request");
        let resp: GenerateResponse = send_json(rb, Some(key)).await?;
        let Some(candidate) = resp.candidates.into_iter().next() else {
            let reason =
                resp.prompt_feedback.and_then(|f| f.block_reason).unwrap_or_else(|| "no candidates returned".into());
            return Err(AiError::Provider(format!("Gemini returned no answer: {reason}")));
        };
        let text = candidate
            .content
            .map(|c| c.parts.into_iter().filter(|p| !p.thought).filter_map(|p| p.text).collect::<Vec<_>>().join(""))
            .unwrap_or_default();
        Ok(ChatResponse {
            text,
            model: resp.model_version,
            usage: resp
                .usage_metadata
                .map(|u| Usage { input_tokens: u.prompt_token_count, output_tokens: u.candidates_token_count }),
            finish_reason: candidate.finish_reason,
        })
    }
}
