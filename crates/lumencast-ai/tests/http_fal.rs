//! fal queue adapter against a local wiremock server (no network).

use base64::Engine as _;
use lumencast_ai::jobs::{run_job, Fal, RunOptions};
use lumencast_ai::{AdapterConfig, AiError, ApiKey, JobProvider, JobRequest, JobStatus};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fal(base: String, key: Option<&str>) -> Fal {
    Fal::new(AdapterConfig {
        id: "fal".into(),
        display_name: "fal".into(),
        base_url: base,
        chat_model: None,
        image_model: Some("fal-ai/flux/dev".into()),
        key: key.and_then(ApiKey::new),
        client: reqwest::Client::new(),
    })
}

fn png_bytes() -> Vec<u8> {
    b"\x89PNG\r\n\x1a\nfake".to_vec()
}

async fn mount_happy_path(server: &MockServer, status_url: String, response_url: String) {
    let base = server.uri();
    Mock::given(method("POST"))
        .and(path("/fal-ai/flux/dev"))
        .and(header("authorization", "Key fal-secret"))
        .and(body_json(json!({
            "prompt": "a red cube",
            "image_size": { "width": 1024, "height": 768 },
            "num_images": 2,
            "seed": 7
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "request_id": "req-123",
            "status_url": status_url,
            "response_url": response_url,
            "queue_position": 0
        })))
        .expect(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fal-ai/flux/requests/req-123/status"))
        .and(header("authorization", "Key fal-secret"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({
            "status": "IN_QUEUE", "queue_position": 3
        })))
        .up_to_n_times(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fal-ai/flux/requests/req-123/status"))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({ "status": "IN_PROGRESS" })))
        .up_to_n_times(1)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fal-ai/flux/requests/req-123/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })))
        .mount(server)
        .await;
    let data_uri = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_bytes()));
    Mock::given(method("GET"))
        .and(path("/fal-ai/flux/requests/req-123"))
        .and(header("authorization", "Key fal-secret"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "images": [
                { "url": format!("{base}/media/one.png"), "width": 1024, "height": 768, "content_type": "image/png" },
                { "url": data_uri, "content_type": "image/png" }
            ],
            "seed": 7
        })))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/media/one.png"))
        .respond_with(ResponseTemplate::new(200).insert_header("content-type", "image/png").set_body_bytes(png_bytes()))
        .mount(server)
        .await;
}

fn job() -> JobRequest {
    let mut req = JobRequest::image("a red cube", 1024, 768);
    req.extra = json!({ "num_images": 2, "seed": 7 });
    req
}

#[tokio::test]
async fn submit_poll_fetch_downloads_every_image() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_happy_path(
        &server,
        format!("{base}/fal-ai/flux/requests/req-123/status"),
        format!("{base}/fal-ai/flux/requests/req-123"),
    )
    .await;
    let p = fal(base.clone(), Some("fal-secret"));
    let dir = tempfile::tempdir().unwrap();

    let opts = RunOptions { poll_interval: std::time::Duration::from_millis(5), ..RunOptions::default() };
    let mut seen = Vec::new();
    let files = run_job(&p, job(), dir.path(), &opts, &mut |s| seen.push(s.clone())).await.unwrap();
    assert_eq!(seen, [JobStatus::Queued { position: Some(3) }, JobStatus::Running { progress: None }, JobStatus::Done]);
    assert_eq!(files.len(), 2);
    for f in &files {
        assert_eq!(f.extension().unwrap(), "png");
        assert_eq!(std::fs::read(f).unwrap(), png_bytes());
    }
    assert!(files[0].file_name().unwrap().to_str().unwrap().starts_with("req-123_0"));

    // The CDN download must not carry the fal key.
    let received = server.received_requests().await.unwrap();
    let media = received.iter().find(|r| r.url.path() == "/media/one.png").unwrap();
    assert!(media.headers.get("authorization").is_none());
}

#[tokio::test]
async fn foreign_status_urls_are_ignored() {
    let server = MockServer::start().await;
    mount_happy_path(&server, "https://evil.example/steal/status".into(), "https://evil.example/steal".into()).await;
    let p = fal(server.uri(), Some("fal-secret"));
    let handle = p.submit(job()).await.unwrap();
    assert_eq!(handle.request_id, "req-123");
    assert_eq!(handle.model, "fal-ai/flux/dev");
    assert_eq!(handle.status_url, format!("{}/fal-ai/flux/requests/req-123/status", server.uri()));
    assert_eq!(handle.response_url, format!("{}/fal-ai/flux/requests/req-123", server.uri()));
    assert_eq!(p.poll(&handle).await.unwrap(), JobStatus::Queued { position: Some(3) });

    let mut tampered = handle.clone();
    tampered.status_url = "https://evil.example/x".into();
    assert!(matches!(p.poll(&tampered).await, Err(AiError::Config(_))));
}

#[tokio::test]
async fn failures_and_status_codes() {
    let server = MockServer::start().await;
    let p = fal(server.uri(), Some("fal-secret"));
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "detail": "Invalid key" })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let err = p.submit(job()).await.unwrap_err();
    assert!(matches!(&err, AiError::Auth(m) if m.contains("Invalid key")), "{err:?}");

    Mock::given(method("POST")).respond_with(ResponseTemplate::new(429)).up_to_n_times(1).mount(&server).await;
    assert!(matches!(p.submit(job()).await, Err(AiError::RateLimited { .. })));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "detail": "User is locked. Reason: Exhausted balance."
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert!(matches!(p.submit(job()).await, Err(AiError::InsufficientCredits(_))));

    Mock::given(method("GET"))
        .and(path("/fal-ai/flux/requests/r9/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": "COMPLETED", "error": "NSFW content detected"
        })))
        .mount(&server)
        .await;
    let handle = lumencast_ai::JobHandle {
        provider_id: "fal".into(),
        model: "fal-ai/flux/dev".into(),
        request_id: "r9".into(),
        status_url: format!("{}/fal-ai/flux/requests/r9/status", server.uri()),
        response_url: format!("{}/fal-ai/flux/requests/r9", server.uri()),
    };
    assert_eq!(p.poll(&handle).await.unwrap(), JobStatus::Failed("NSFW content detected".into()));

    let keyless = fal(server.uri(), None);
    assert!(matches!(keyless.submit(job()).await, Err(AiError::Auth(_))));
}

#[tokio::test]
async fn cost_estimate_is_rough_and_optional() {
    let p = fal("https://queue.fal.run".into(), Some("k"));
    let est = p.estimate_cost(&job()).unwrap();
    // 1024*768 = 0.786 MP * $0.025 * 2 images
    assert!((est.usd - 0.786432 * 0.025 * 2.0).abs() < 1e-9, "{est:?}");
    let mut unknown = job();
    unknown.model = "someone/new-model".into();
    assert!(p.estimate_cost(&unknown).is_none());
}

#[tokio::test]
async fn cancellation_stops_polling() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_happy_path(
        &server,
        format!("{base}/fal-ai/flux/requests/req-123/status"),
        format!("{base}/fal-ai/flux/requests/req-123"),
    )
    .await;
    let p = fal(base, Some("fal-secret"));
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let opts = RunOptions { cancel: Some(cancel), ..RunOptions::default() };
    let dir = tempfile::tempdir().unwrap();
    let err = run_job(&p, job(), dir.path(), &opts, &mut |_| {}).await.unwrap_err();
    assert!(matches!(err, AiError::Cancelled));
}
