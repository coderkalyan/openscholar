//! The research agent: a runtime that owns runs, and the loop that drives one.
//!
//! Nothing in this crate or below it depends on a transport. `Runtime` is the
//! only surface a client needs.

mod exec;
mod prompt;
mod runtime;
mod trace;

use std::sync::Arc;

use os_llm::{Client, Config};
use os_tools::{
    FollowCitationsTool, PaperDetailsTool, PaperSource, ProposeTool, SearchPapersTool, ToolRegistry,
};

pub use prompt::system_prompt;
pub use runtime::{Runtime, RuntimeConfig, ToolFactory};
pub use trace::FileRecorder;

/// The tool set for the Explore tab.
///
/// Returned as a factory rather than a registry because tools hold run-scoped
/// state; see [`ToolFactory`].
pub fn explore_tools(source: Arc<dyn PaperSource>) -> ToolFactory {
    Arc::new(move || {
        ToolRegistry::new()
            .with(SearchPapersTool::new(source.clone()))
            .with(PaperDetailsTool::new(source.clone()))
            .with(FollowCitationsTool::new(source.clone()))
            .with(ProposeTool::new(source.clone()))
    })
}

/// The usual wiring: OpenRouter, the default retrieval chain, the Explore tools.
pub fn build(config: Config, runtime_config: RuntimeConfig) -> anyhow::Result<Arc<Runtime>> {
    let llm = Client::new(config)?;
    let source = os_tools::default_source()?;
    Ok(Runtime::new(llm, explore_tools(source), runtime_config))
}
