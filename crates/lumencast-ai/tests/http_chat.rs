//! Request building and response parsing for the chat adapters, against a
//! local wiremock server (no network).

use lumencast_ai::chat::{Anthropic, Gemini, OpenAiCompatible};
use lumencast_ai::{AdapterConfig, AiError, ApiKey, ChatMessage, ChatProvider, ChatRequest};
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn adapter(base: String, key: Option<&str>) -> AdapterConfig {
    AdapterConfig {
        id: "test".into(),
        display_name: "Test".into(),
        base_url: base,
        chat_model: Some("default-model".into()),
        image_model: None,
        key: key.and_then(ApiKey::new),
        client: reqwest::Client::new(),
    }
}

fn request() -> ChatRequest {
    ChatRequest {
        model: "m-1".into(),
        system: Some("be terse".into()),
        messages: vec![ChatMessage::user("hi"), ChatMessage::assistant("hello"), ChatMessage::user("shader please")],
        temperature: Some(0.5),
        max_tokens: Some(100),
    }
}

#[tokio::test]
async fn openai_compatible_request_and_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .and(header("authorization", "Bearer sk-test"))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({
            "model": "m-1",
            "stream": false,
            "temperature": 0.5,
            "max_tokens": 100,
            "messages": [
                { "role": "system", "content": "be terse" },
                { "role": "user", "content": "hi" },
                { "role": "assistant", "content": "hello" },
                { "role": "user", "content": "shader please" }
            ]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "x", "model": "m-1-2025",
            "choices": [{ "index": 0, "finish_reason": "stop",
                "message": { "role": "assistant", "content": "void mainImage(){}" } }],
            "usage": { "prompt_tokens": 12, "completion_tokens": 5, "total_tokens": 17 }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let p = OpenAiCompatible::new(adapter(format!("{}/v1", server.uri()), Some("sk-test")));
    let resp = p.chat(request()).await.unwrap();
    assert_eq!(resp.text, "void mainImage(){}");
    assert_eq!(resp.model.as_deref(), Some("m-1-2025"));
    assert_eq!(resp.finish_reason.as_deref(), Some("stop"));
    let usage = resp.usage.unwrap();
    assert_eq!((usage.input_tokens, usage.output_tokens), (12, 5));
}

#[tokio::test]
async fn openai_compatible_without_key_sends_no_auth_and_uses_default_model() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "choices": [{ "message": { "content": [{ "type": "text", "text": "a" }, { "type": "text", "text": "b" }] } }]
        })))
        .mount(&server)
        .await;
    let p = OpenAiCompatible::new(adapter(format!("{}/v1", server.uri()), None));
    let resp = p.chat(ChatRequest::new("", "hi")).await.unwrap();
    assert_eq!(resp.text, "ab");
    let received = server.received_requests().await.unwrap();
    assert!(received[0].headers.get("authorization").is_none());
    let body: serde_json::Value = received[0].body_json().unwrap();
    assert_eq!(body["model"], "default-model");
    assert!(body.get("temperature").is_none());
    assert!(body.get("max_tokens").is_none());
}

#[tokio::test]
async fn openai_compatible_maps_status_codes() {
    let server = MockServer::start().await;
    let base = format!("{}/v1", server.uri());
    let p = OpenAiCompatible::new(adapter(base, Some("sk-leaky")));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": { "message": "Incorrect API key provided: sk-leaky", "type": "invalid_request_error" }
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let err = p.chat(request()).await.unwrap_err();
    assert!(matches!(err, AiError::Auth(_)), "{err:?}");
    assert!(!err.to_string().contains("sk-leaky"), "key must be scrubbed: {err}");
    assert!(err.to_string().contains("Incorrect API key provided: ***"));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "12"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let err = p.chat(request()).await.unwrap_err();
    match err {
        AiError::RateLimited { retry_after } => {
            assert_eq!(retry_after, Some(std::time::Duration::from_secs(12)))
        }
        other => panic!("unexpected {other:?}"),
    }

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(402).set_body_string("pay up"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert!(matches!(p.chat(request()).await.unwrap_err(), AiError::InsufficientCredits(_)));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;
    assert!(matches!(p.chat(request()).await.unwrap_err(), AiError::Provider(_)));
}

#[tokio::test]
async fn connection_refused_is_friendly() {
    // Bind and drop a listener to get a port nothing listens on.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let p = OpenAiCompatible::new(adapter(format!("http://127.0.0.1:{port}/v1"), None));
    let err = p.chat(request()).await.unwrap_err();
    assert!(matches!(err, AiError::Http { status: None, .. }), "{err:?}");
    assert!(err.to_string().contains("could not connect"), "{err}");
}

#[tokio::test]
async fn anthropic_request_and_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", "ak-test"))
        .and(header("anthropic-version", "2023-06-01"))
        .and(body_json(json!({
            "model": "m-1",
            "max_tokens": 100,
            "temperature": 0.5,
            "system": "be terse",
            "messages": [
                { "role": "user", "content": "hi" },
                { "role": "assistant", "content": "hello" },
                { "role": "user", "content": "shader please" }
            ]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "m-1",
            "content": [{ "type": "thinking", "thinking": "hmm" }, { "type": "text", "text": "done" }],
            "stop_reason": "end_turn",
            "usage": { "input_tokens": 9, "output_tokens": 3 }
        })))
        .expect(1)
        .mount(&server)
        .await;
    let p = Anthropic::new(adapter(server.uri(), Some("ak-test")));
    let resp = p.chat(request()).await.unwrap();
    assert_eq!(resp.text, "done");
    assert_eq!(resp.finish_reason.as_deref(), Some("end_turn"));
    assert_eq!(resp.usage.unwrap().output_tokens, 3);
    let received = server.received_requests().await.unwrap();
    assert!(received[0].headers.get("authorization").is_none());
}

#[tokio::test]
async fn anthropic_defaults_max_tokens_and_needs_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "type": "error",
            "error": { "type": "invalid_request_error", "message": "Your credit balance is too low" }
        })))
        .mount(&server)
        .await;
    let p = Anthropic::new(adapter(format!("{}/v1", server.uri()), Some("k")));
    let body = p.build_body(&ChatRequest::new("", "hi")).unwrap();
    assert_eq!(body["max_tokens"], 4096);
    assert_eq!(body["model"], "default-model");
    assert!(p.endpoint().ends_with("/v1/messages") && !p.endpoint().contains("/v1/v1"));
    assert!(matches!(p.chat(ChatRequest::new("", "hi")).await.unwrap_err(), AiError::InsufficientCredits(_)));
    let keyless = Anthropic::new(adapter(server.uri(), None));
    assert!(matches!(keyless.chat(ChatRequest::new("", "hi")).await.unwrap_err(), AiError::Auth(_)));
}

#[tokio::test]
async fn gemini_request_and_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1beta/models/gemini-x:generateContent"))
        .and(header("x-goog-api-key", "g-test"))
        .and(body_json(json!({
            "systemInstruction": { "parts": [{ "text": "be terse" }] },
            "contents": [
                { "role": "user", "parts": [{ "text": "hi" }] },
                { "role": "model", "parts": [{ "text": "hello" }] },
                { "role": "user", "parts": [{ "text": "shader please" }] }
            ],
            "generationConfig": { "temperature": 0.5, "maxOutputTokens": 100 }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "candidates": [{
                "content": { "role": "model", "parts": [
                    { "text": "thinking...", "thought": true }, { "text": "foo" }, { "text": "bar" }
                ] },
                "finishReason": "STOP"
            }],
            "usageMetadata": { "promptTokenCount": 7, "candidatesTokenCount": 2 },
            "modelVersion": "gemini-x-001"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let p = Gemini::new(adapter(server.uri(), Some("g-test")));
    let mut req = request();
    req.model = "models/gemini-x".into();
    let resp = p.chat(req).await.unwrap();
    assert_eq!(resp.text, "foobar");
    assert_eq!(resp.finish_reason.as_deref(), Some("STOP"));
    assert_eq!(resp.model.as_deref(), Some("gemini-x-001"));
    assert_eq!(resp.usage.unwrap().input_tokens, 7);
    let received = server.received_requests().await.unwrap();
    assert!(received[0].url.query().is_none(), "key must not be in the URL");
}

#[tokio::test]
async fn gemini_blocked_prompt_and_errors() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "promptFeedback": { "blockReason": "SAFETY" }
        })))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let p = Gemini::new(adapter(server.uri(), Some("g")));
    let err = p.chat(ChatRequest::new("", "hi")).await.unwrap_err();
    assert!(err.to_string().contains("SAFETY"), "{err}");

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "error": { "code": 403, "message": "API key not valid", "status": "PERMISSION_DENIED" }
        })))
        .mount(&server)
        .await;
    assert!(matches!(p.chat(ChatRequest::new("", "hi")).await.unwrap_err(), AiError::Auth(_)));
}
