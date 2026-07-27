//! The agent's output channel.
//!
//! Proposing is a tool call rather than a final structured answer so cards reach
//! the reading list the moment the agent commits to one. A run that dies at step
//! nine still leaves the eight papers it already vouched for.

use async_trait::async_trait;
use os_core::{Candidate, RunEvent};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::source::PaperSource;
use crate::tool::{RunCtx, Tool, ToolError, ToolResult};

pub struct ProposeTool {
    source: Arc<dyn PaperSource>,
    /// Dedup keys already proposed in this run. The model loses track across a
    /// dozen searches and will re-nominate the same paper otherwise.
    seen: Mutex<HashSet<String>>,
}

impl ProposeTool {
    pub fn new(source: Arc<dyn PaperSource>) -> Self {
        Self {
            source,
            seen: Mutex::new(HashSet::new()),
        }
    }
}

#[derive(Deserialize)]
struct ProposeArgs {
    id: String,
    why: String,
    agent_note: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    relevance: Option<f32>,
}

#[async_trait]
impl Tool for ProposeTool {
    fn name(&self) -> &str {
        "propose"
    }

    fn description(&self) -> &str {
        "Add a paper to the user's reading list — the one action that delivers a \
         result. Call it as soon as a paper has earned its place, not at the end \
         of the run. Only papers you have actually retrieved; never invent a \
         title or an id."
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "string",
                    "description": "Id of a paper returned by an earlier tool call."
                },
                "why": {
                    "type": "string",
                    "description": "One neutral sentence stating what the paper found. \
                                    The result itself, not its bearing on the request."
                },
                "agent_note": {
                    "type": "string",
                    "description": "Your judgment, for someone who already knows the field: \
                                    what it settles, what it undercuts, what it forces the \
                                    reader to deal with. Specific enough that it could not \
                                    be written about a different paper. Say so when a paper \
                                    is thin or peripheral."
                },
                "tags": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "A few short labels: subject area, method, or role in the argument."
                },
                "relevance": {
                    "type": "number",
                    "description": "0-1 relevance to the goal. Spread these out — if \
                                    everything scores 0.9 the number says nothing.",
                    "minimum": 0,
                    "maximum": 1
                }
            },
            "required": ["id", "why", "agent_note"],
            "additionalProperties": false
        })
    }

    async fn call(&self, args: Value, ctx: &RunCtx) -> Result<ToolResult, ToolError> {
        let args: ProposeArgs =
            serde_json::from_value(args).map_err(|e| ToolError::BadArgs(e.to_string()))?;

        // Cache first; fall back to a fetch in case the model quotes an id it
        // saw in an abstract rather than in a result list.
        let paper = match ctx.lookup(&args.id).await {
            Some(paper) => paper,
            None => self.source.paper(&args.id).await.map_err(|_| {
                ToolError::BadArgs(format!(
                    "no paper matching id '{}'. Propose only ids returned by search_papers, \
                     paper_details, or follow_citations.",
                    args.id
                ))
            })?,
        };

        let key = paper
            .ids
            .dedup_key()
            .unwrap_or_else(|| paper.title.to_ascii_lowercase());

        if !self.seen.lock().await.insert(key.clone()) {
            // Not an error: tell the model plainly so it moves on instead of
            // retrying, and do not emit a duplicate card.
            return Ok(ToolResult::new(
                json!({"status": "duplicate", "title": paper.title}),
                format!("already proposed \"{}\"", paper.title),
            ));
        }

        let candidate = Candidate {
            id: key,
            why: args.why,
            agent_note: args.agent_note,
            tags: args.tags,
            relevance: args.relevance.unwrap_or(0.5).clamp(0.0, 1.0),
            paper,
        };

        let summary = format!("proposed \"{}\"", candidate.paper.title);
        let accepted = json!({"status": "added", "title": candidate.paper.title});
        ctx.emit(RunEvent::Candidate(Box::new(candidate))).await;

        Ok(ToolResult::new(accepted, summary))
    }
}
