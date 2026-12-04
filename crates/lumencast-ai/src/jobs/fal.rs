//! fal.ai queue API, generic over model ids.
//!
//! * submit: `POST {base}/{model}` (`Authorization: Key <key>`)
//! * poll:   `GET {base}/{app}/requests/{id}/status`
//! * result: `GET {base}/{app}/requests/{id}`, then every image URL is
//!   downloaded immediately (fal media URLs expire).
//!
//! `{app}` is the first two path segments of the model id: `fal-ai/flux/dev`
//! is queued under `fal-ai/flux`. The `status_url`/`response_url` returned
//! by submit are preferred, but only if they point at the configured base
//! origin, so the key is never sent to another host.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::http::{secret_header, send_json, AdapterConfig};
use crate::jobs::download::download_all;
use crate::provider::{CostEstimate, JobHandle, JobKind, JobProvider, JobRequest, JobStatus, Provider};
use crate::{AiError, Capabilities};

#[derive(Debug, Clone)]
pub struct Fal {
    cfg: AdapterConfig,
}

impl Fal {
    pub fn new(cfg: AdapterConfig) -> Self {
        Self { cfg }
    }

    /// JSON input for a job: `prompt`, `image_size {width,height}`, then
    /// every field of `extra` (which wins on conflicts).
    pub fn build_input(req: &JobRequest) -> Value {
        let mut input = json!({
            "prompt": req.prompt,
            "image_size": { "width": req.width, "height": req.height },
        });
        if let (Some(dst), Some(src)) = (input.as_object_mut(), req.extra.as_object()) {
            for (k, v) in src {
                dst.insert(k.clone(), v.clone());
            }
        }
        input
    }

    fn request_base(&self, model: &str, request_id: &str) -> String {
        let app: Vec<&str> = model.split('/').filter(|s| !s.is_empty()).take(2).collect();
        format!("{}/{}/requests/{}", self.cfg.base_url, app.join("/"), request_id)
    }

    fn same_origin(&self, url: &str) -> bool {
        origin(url).is_some() && origin(url) == origin(&self.cfg.base_url)
    }

    fn auth(&self, rb: reqwest::RequestBuilder) -> Result<reqwest::RequestBuilder, AiError> {
        let key = self.cfg.require_key()?;
        Ok(rb.header(reqwest::header::AUTHORIZATION, secret_header(&format!("Key {}", key.expose()))?))
    }
}

/// `scheme://authority` of a URL.
fn origin(url: &str) -> Option<&str> {
    let (scheme, rest) = url.split_once("://")?;
    let end = rest.find('/').unwrap_or(rest.len());
    Some(&url[..scheme.len() + 3 + end])
}

impl Provider for Fal {
    fn id(&self) -> &str {
        &self.cfg.id
    }
    fn display_name(&self) -> &str {
        &self.cfg.display_name
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::IMAGE
    }
}

#[derive(Deserialize)]
struct SubmitResponse {
    request_id: String,
    status_url: Option<String>,
    response_url: Option<String>,
}

#[derive(Deserialize)]
struct StatusResponse {
    status: String,
    queue_position: Option<u32>,
    #[serde(default)]
    error: Option<Value>,
}

/// Approximate USD per megapixel for a few well-known models. Prices
/// change; this only powers a rough "about $x" hint in the UI.
const PRICE_PER_MP: [(&str, f64); 3] =
    [("fal-ai/flux/schnell", 0.003), ("fal-ai/flux/dev", 0.025), ("fal-ai/flux-pro/v1.1", 0.04)];

#[async_trait]
impl JobProvider for Fal {
    async fn submit(&self, req: JobRequest) -> Result<JobHandle, AiError> {
        if req.kind != JobKind::Image {
            return Err(AiError::Config("fal adapter only supports image jobs".into()));
        }
        let model =
            self.cfg.pick_model(&req.model, self.cfg.image_model.as_ref(), "image")?.trim_matches('/').to_string();
        let url = format!("{}/{model}", self.cfg.base_url);
        let rb = self.auth(self.cfg.client.post(&url).json(&Self::build_input(&req)))?;
        tracing::debug!(provider = %self.cfg.id, url = %url, "fal submit");
        let resp: SubmitResponse = send_json(rb, self.cfg.key.as_ref()).await?;
        let fallback = self.request_base(&model, &resp.request_id);
        let pick = |given: Option<String>, computed: String| given.filter(|u| self.same_origin(u)).unwrap_or(computed);
        Ok(JobHandle {
            provider_id: self.cfg.id.clone(),
            status_url: pick(resp.status_url, format!("{fallback}/status")),
            response_url: pick(resp.response_url, fallback),
            model,
            request_id: resp.request_id,
        })
    }

    async fn poll(&self, handle: &JobHandle) -> Result<JobStatus, AiError> {
        if !self.same_origin(&handle.status_url) {
            return Err(AiError::Config("job status URL does not match the provider base URL".into()));
        }
        let rb = self.auth(self.cfg.client.get(&handle.status_url))?;
        let resp: StatusResponse = send_json(rb, self.cfg.key.as_ref()).await?;
        Ok(match resp.status.as_str() {
            "IN_QUEUE" => JobStatus::Queued { position: resp.queue_position },
            "IN_PROGRESS" => JobStatus::Running { progress: None },
            "COMPLETED" => match resp.error.filter(|e| !e.is_null()) {
                Some(Value::String(e)) => JobStatus::Failed(e),
                Some(e) => JobStatus::Failed(e.to_string()),
                None => JobStatus::Done,
            },
            other => JobStatus::Failed(format!("unexpected job status '{other}'")),
        })
    }

    async fn fetch(&self, handle: &JobHandle, dest_dir: &Path) -> Result<Vec<PathBuf>, AiError> {
        if !self.same_origin(&handle.response_url) {
            return Err(AiError::Config("job result URL does not match the provider base URL".into()));
        }
        let rb = self.auth(self.cfg.client.get(&handle.response_url))?;
        let output: Value = send_json(rb, self.cfg.key.as_ref()).await?;
        let urls = media_urls(&output);
        if urls.is_empty() {
            return Err(AiError::Provider("the job finished but returned no images".into()));
        }
        download_all(&self.cfg.client, &urls, dest_dir, &handle.request_id).await
    }

    fn estimate_cost(&self, req: &JobRequest) -> Option<CostEstimate> {
        let model = self.cfg.pick_model(&req.model, self.cfg.image_model.as_ref(), "image").ok()?;
        let (_, per_mp) = PRICE_PER_MP.iter().find(|(m, _)| *m == model)?;
        let mp = (req.width as f64 * req.height as f64 / 1_000_000.0).max(0.01);
        let n = req.extra.get("num_images").and_then(Value::as_u64).unwrap_or(1) as f64;
        Some(CostEstimate {
            usd: mp * per_mp * n,
            basis: format!("{n} x {mp:.2} MP x ${per_mp}/MP (approximate, check fal.ai pricing)"),
        })
    }
}

/// Collect image/media URLs from a fal output payload: `images[].url`,
/// `image.url`, or any object with an `image/*` `content_type`.
pub fn media_urls(output: &Value) -> Vec<String> {
    fn walk(v: &Value, parent_key: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(map) => {
                if let Some(url) = map.get("url").and_then(Value::as_str) {
                    let typed =
                        map.get("content_type").and_then(Value::as_str).is_some_and(|c| c.starts_with("image/"));
                    if (typed || parent_key == "images" || parent_key == "image") && !out.iter().any(|u| u == url) {
                        out.push(url.to_string());
                    }
                }
                for (k, child) in map {
                    walk(child, k, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|i| walk(i, parent_key, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(output, "", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert_eq!(origin("https://queue.fal.run/fal-ai/x"), Some("https://queue.fal.run"));
        assert_eq!(origin("http://127.0.0.1:9/a"), Some("http://127.0.0.1:9"));
        assert_eq!(origin("nope"), None);
    }

    #[test]
    fn finds_media_urls() {
        let v = json!({
            "images": [{ "url": "https://a/1.png" }, { "url": "https://a/2.png" }],
            "nested": { "file": { "url": "https://a/3.jpg", "content_type": "image/jpeg" } },
            "other": { "url": "https://a/log.txt" }
        });
        assert_eq!(media_urls(&v), ["https://a/1.png", "https://a/2.png", "https://a/3.jpg"]);
    }
}
