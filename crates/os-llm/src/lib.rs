//! A thin OpenRouter client: chat completions with tool calling.
//!
//! Deliberately not a framework. It speaks the OpenAI-compatible schema
//! OpenRouter exposes, hands back the model's tool calls verbatim, and leaves
//! every decision about what to do with them to the caller.

mod client;
mod error;
mod types;

pub use client::{Client, Config, Recorder};
pub use error::Error;
pub use types::{
    ChatRequest, ChatResponse, Choice, FinishReason, FunctionCall, Message, Role, ToolCall,
    ToolChoice, ToolDef, Usage,
};

pub type Result<T> = std::result::Result<T, Error>;

/// The model the agent runs on, in every build.
///
/// $0.09/$0.19 per MTok with a 1M context — the context matters, because this
/// loop accumulates search results across a dozen turns.
pub const MODEL_DEFAULT: &str = "deepseek/deepseek-v4-flash";

/// The frontier option, for comparison runs: eighty times the output cost.
/// Reach for it when a failure might be the model rather than the prompt.
pub const MODEL_FRONTIER: &str = "openai/gpt-5.6-terra";
