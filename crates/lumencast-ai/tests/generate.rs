use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use lumencast_ai::shader::{compile_main_image, generate_shader, ShaderError, SYSTEM_PROMPT};
use lumencast_ai::{AiError, Capabilities, ChatProvider, ChatRequest, ChatResponse, Provider, Role};

const BROKEN: &str = include_str!("shaders/broken.glsl");
const RINGS: &str = include_str!("shaders/rings.glsl");

/// Returns scripted replies in order and records every request.
struct MockChatProvider {
    replies: Mutex<VecDeque<Result<String, AiError>>>,
    requests: Mutex<Vec<ChatRequest>>,
}

impl MockChatProvider {
    fn new(replies: Vec<Result<String, AiError>>) -> Self {
        Self { replies: Mutex::new(replies.into()), requests: Mutex::new(Vec::new()) }
    }

    fn requests(&self) -> Vec<ChatRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl Provider for MockChatProvider {
    fn id(&self) -> &str {
        "mock"
    }
    fn display_name(&self) -> &str {
        "Mock"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TEXT
    }
}

#[async_trait]
impl ChatProvider for MockChatProvider {
    async fn chat(&self, req: ChatRequest) -> Result<ChatResponse, AiError> {
        self.requests.lock().unwrap().push(req);
        let next = self.replies.lock().unwrap().pop_front().expect("mock ran out of replies");
        next.map(|text| ChatResponse { text, ..ChatResponse::default() })
    }
}

fn fenced(code: &str) -> String {
    format!("Here is your shader:\n```glsl\n{code}```\n")
}

#[tokio::test]
async fn repairs_broken_shader_on_second_attempt() {
    let mock = MockChatProvider::new(vec![Ok(fenced(BROKEN)), Ok(fenced(RINGS))]);
    let out = generate_shader(&mock, "test-model", "neon rings", 3).await.expect("second attempt compiles");
    assert_eq!(out.attempts, 2);
    assert_eq!(out.entry_point, "main");
    assert!(out.wgsl.contains("fn main("));
    assert!(out.glsl_full.contains("void mainImage"));
    assert_eq!(out.glsl_user.trim(), RINGS.trim());

    let reqs = mock.requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].model, "test-model");
    assert_eq!(reqs[0].system.as_deref(), Some(SYSTEM_PROMPT));
    assert!(reqs[0].messages[0].text.contains("neon rings"));

    // Second request = original prompt + broken reply + compiler error.
    let second = &reqs[1].messages;
    assert_eq!(second.len(), 3);
    assert_eq!(second[1].role, Role::Assistant);
    assert!(second[1].text.contains("radius"));
    assert_eq!(second[2].role, Role::User);
    let compiler_error = compile_main_image(BROKEN).unwrap_err().to_string();
    assert!(second[2].text.contains(&compiler_error), "{}", second[2].text);
    assert!(second[2].text.contains("Unknown variable: radius"));
    assert!(second[2].text.contains("mainImage.glsl:4:"));
}

#[tokio::test]
async fn gives_up_after_max_attempts() {
    let mock = MockChatProvider::new(vec![Ok(fenced(BROKEN)), Ok("no code here".into())]);
    match generate_shader(&mock, "", "x", 2).await {
        Err(ShaderError::Exhausted { attempts, last_error, .. }) => {
            assert_eq!(attempts, 2);
            assert!(last_error.contains("mainImage"), "{last_error}");
        }
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn provider_errors_abort_immediately() {
    let mock = MockChatProvider::new(vec![Err(AiError::Auth("bad key".into()))]);
    let err = generate_shader(&mock, "", "x", 3).await.unwrap_err();
    assert!(matches!(err, ShaderError::Ai(AiError::Auth(_))), "{err:?}");
    assert_eq!(mock.requests().len(), 1);
}

#[tokio::test]
async fn zero_attempts_means_default() {
    let replies = (0..3).map(|_| Ok(fenced(BROKEN))).collect();
    let mock = MockChatProvider::new(replies);
    let err = generate_shader(&mock, "", "x", 0).await.unwrap_err();
    assert!(matches!(err, ShaderError::Exhausted { attempts: 3, .. }));
}
