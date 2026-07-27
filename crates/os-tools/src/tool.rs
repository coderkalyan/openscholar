use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use os_core::{PaperRef, RunEvent, RunId};
use serde_json::Value;
use tokio::sync::Mutex;

/// Where a tool's side effects go. `os-agent` implements this over its event
/// bus; tests implement it over a `Vec`.
#[async_trait]
pub trait EventSink: Send + Sync {
    async fn emit(&self, event: RunEvent);
}

/// Per-run state shared across every tool invocation in that run.
///
/// The paper cache is the reason this exists: `search_papers` puts full records
/// in, `propose` pulls them back out by id. Without it the model would have to
/// echo an entire paper record back to us just to nominate it, which wastes
/// tokens and invites hallucinated metadata.
pub struct RunCtx {
    pub run_id: RunId,
    pub goal: String,
    sink: Arc<dyn EventSink>,
    papers: Mutex<HashMap<String, PaperRef>>,
    proposed: AtomicU32,
    calls: Mutex<HashSet<String>>,
}

impl RunCtx {
    pub fn new(run_id: RunId, goal: impl Into<String>, sink: Arc<dyn EventSink>) -> Self {
        Self {
            run_id,
            goal: goal.into(),
            sink,
            papers: Mutex::new(HashMap::new()),
            proposed: AtomicU32::new(0),
            calls: Mutex::new(HashSet::new()),
        }
    }

    pub async fn emit(&self, event: RunEvent) {
        if matches!(event, RunEvent::Candidate(_)) {
            self.proposed.fetch_add(1, Ordering::Relaxed);
        }
        self.sink.emit(event).await;
    }

    /// How many papers have reached the reading list so far. The loop uses this
    /// to notice a run that is about to end having produced nothing.
    pub fn proposed(&self) -> u32 {
        self.proposed.load(Ordering::Relaxed)
    }

    /// Record a tool call, returning false if this exact call already ran.
    ///
    /// Models re-issue identical calls when they lose the thread — a run has
    /// been observed spending two of fourteen steps re-fetching what was
    /// already in its context. Replaying the earlier answer costs nothing and
    /// buys back the step.
    pub async fn first_time_calling(&self, name: &str, args: &serde_json::Value) -> bool {
        self.calls.lock().await.insert(format!("{name}:{args}"))
    }

    /// Record a paper under every id it is known by, so `propose` resolves
    /// whichever one the model happens to quote back.
    pub async fn remember(&self, paper: &PaperRef) {
        let mut papers = self.papers.lock().await;
        for key in paper_keys(paper) {
            papers.insert(key, paper.clone());
        }
    }

    pub async fn lookup(&self, id: &str) -> Option<PaperRef> {
        self.papers.lock().await.get(&normalize(id)).cloned()
    }
}

/// Every id string that should resolve to this paper, normalized.
fn paper_keys(paper: &PaperRef) -> Vec<String> {
    let ids = &paper.ids;
    [
        ids.s2.clone(),
        ids.doi.clone(),
        ids.arxiv.clone(),
        // `brief` falls back to this id when a work has no DOI, so it has to
        // resolve or those papers cannot be proposed at all.
        ids.openalex.clone(),
        ids.corpus_id.map(|c| c.to_string()),
        Some(paper.title.clone()),
    ]
    .into_iter()
    .flatten()
    .map(|k| normalize(&k))
    .collect()
}

/// Strip the prefixes models like to add (`doi:10.1/x`, `arXiv:1234.5678`) and
/// case-fold, so lookups are not defeated by formatting.
fn normalize(id: &str) -> String {
    let id = id.trim();
    let stripped = id
        .strip_prefix("doi:")
        .or_else(|| id.strip_prefix("DOI:"))
        .or_else(|| id.strip_prefix("arXiv:"))
        .or_else(|| id.strip_prefix("arxiv:"))
        .or_else(|| id.strip_prefix("https://doi.org/"))
        .unwrap_or(id);
    stripped.to_ascii_lowercase()
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The model's arguments did not fit the schema. Reported back to the model
    /// so it can correct itself rather than aborting the run.
    #[error("invalid arguments: {0}")]
    BadArgs(String),

    #[error("no such tool: {0}")]
    NotFound(String),

    #[error("{0}")]
    Failed(#[from] anyhow::Error),
}

/// What a tool hands back: a payload for the model, and a one-line summary for
/// the client. The client never sees the payload — it is often a page of JSON.
pub struct ToolResult {
    pub payload: Value,
    pub summary: String,
}

impl ToolResult {
    pub fn new(payload: Value, summary: impl Into<String>) -> Self {
        Self {
            payload,
            summary: summary.into(),
        }
    }
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    /// JSON Schema for the arguments object, handed to the model verbatim.
    fn schema(&self) -> Value;
    async fn call(&self, args: Value, ctx: &RunCtx) -> Result<ToolResult, ToolError>;
}

#[derive(Default)]
pub struct ToolRegistry {
    tools: Vec<Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, tool: impl Tool + 'static) -> Self {
        self.tools.push(Arc::new(tool));
        self
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.name() == name).cloned()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn Tool>> {
        self.tools.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_the_prefixes_models_add() {
        assert_eq!(normalize("doi:10.1038/NN.4650"), "10.1038/nn.4650");
        assert_eq!(normalize("arXiv:1701.03448"), "1701.03448");
        assert_eq!(normalize("https://doi.org/10.1/X"), "10.1/x");
        assert_eq!(normalize("  649def34f8be52c8b66281af98ae884c09aef38b "), "649def34f8be52c8b66281af98ae884c09aef38b");
    }
}
