//! Chat adapters. Each implements [`crate::ChatProvider`] with plain
//! `reqwest` calls against the provider's REST API.

pub mod anthropic;
pub mod gemini;
pub mod openai_compatible;

pub use anthropic::Anthropic;
pub use gemini::Gemini;
pub use openai_compatible::OpenAiCompatible;
