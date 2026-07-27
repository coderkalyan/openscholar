//! The tool layer: a trait, a registry, and the tools themselves.
//!
//! Tools are the agent's only way to touch the world *and* its only way to
//! produce output — `propose` is a tool, so a reading-list card appears the
//! moment the agent decides on it rather than when the run finishes.

pub mod openalex;
pub mod propose;
pub mod s2;
pub mod search;
pub mod source;
mod tool;

pub use openalex::OpenAlexClient;
pub use propose::ProposeTool;
pub use s2::S2Client;
pub use search::{FollowCitationsTool, PaperDetailsTool, SearchPapersTool};
pub use source::{default_source, Chain, PaperSource};
pub use tool::{EventSink, RunCtx, Tool, ToolError, ToolRegistry, ToolResult};
