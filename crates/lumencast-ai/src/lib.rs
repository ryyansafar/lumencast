//! # lumencast-ai
//!
//! The "bring your own AI provider" layer of lumencast. Users paste a key for
//! any provider (or point at a local server) and the app generates content:
//! in v0.1, generative shaders (via chat models) and images (via queue
//! APIs such as fal).
//!
//! * [`config`]: `providers.toml` (never contains keys).
//! * [`keys`]: key lookup: `<ID>_API_KEY` env var, then the OS keychain.
//! * [`registry::Registry`]: builds [`ChatProvider`]s / [`JobProvider`]s.
//! * [`chat`]: OpenAI-compatible, Anthropic and Gemini adapters.
//! * [`jobs`]: fal queue adapter and [`jobs::run_job`].
//! * [`shader`]: GLSL `mainImage` -> WGSL with an LLM repair loop. Read its
//!   module docs for the exact host-app pipeline contract.
//!
//! ```no_run
//! use lumencast_ai::{config, shader, KeyringStore, Registry};
//!
//! # async fn demo() -> Result<(), Box<dyn std::error::Error>> {
//! let path = config::default_path().expect("platform config dir");
//! let cfg = config::load_or_default(&path)?;
//! let registry = Registry::build(&cfg, &KeyringStore)?;
//! for skipped in registry.skipped() {
//!     eprintln!("{} unavailable: {}", skipped.id, skipped.reason);
//! }
//! let chat = registry.chat("openai").expect("provider configured with a key");
//! // Empty model = the provider's `models.chat` from providers.toml.
//! let generated = shader::generate_shader(chat.as_ref(), "", "slow neon rings", 3).await?;
//! // Fragment entry point "main"; bind a 32-byte uniform buffer at group 0 binding 0.
//! println!("{} (took {} attempts)", generated.wgsl, generated.attempts);
//! # Ok(())
//! # }
//! ```

pub mod capability;
pub mod chat;
pub mod config;
pub mod error;
pub mod http;
pub mod jobs;
pub mod keys;
pub mod provider;
pub mod registry;
pub mod shader;

pub use capability::Capabilities;
pub use config::{Config, Models, ProviderEntry, ProviderKind};
pub use error::AiError;
pub use http::AdapterConfig;
pub use keys::{ApiKey, KeyStore, KeyringStore, MemoryKeyStore};
pub use provider::{
    ChatMessage, ChatProvider, ChatRequest, ChatResponse, CostEstimate, JobHandle, JobKind, JobProvider, JobRequest,
    JobStatus, Provider, Role, Usage,
};
pub use registry::Registry;
pub use shader::{generate_shader, GeneratedShader, ShaderError, ShaderUniforms};
