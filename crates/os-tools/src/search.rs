//! Retrieval tools over whatever [`PaperSource`] is configured.

use async_trait::async_trait;
use os_core::PaperRef;
use serde::Deserialize;
use serde_json::{json, Value};

use std::sync::Arc;

use crate::source::PaperSource;
use crate::tool::{RunCtx, Tool, ToolError, ToolResult};

/// How much abstract to show the model in a *list*. Enough to judge relevance,
/// not so much that twenty results blow the context. `paper_details` returns the
/// whole thing when the agent decides it cares.
const ABSTRACT_PREVIEW: usize = 400;

/// Compact form handed to the model. Full `PaperRef`s stay in `RunCtx` and are
/// recovered by id at propose time.
fn brief(paper: &PaperRef, abstract_limit: Option<usize>) -> Value {
    let abstract_text = paper.abstract_text.as_deref().map(|a| match abstract_limit {
        Some(limit) if a.chars().count() > limit => {
            let head: String = a.chars().take(limit).collect();
            format!("{head}…")
        }
        _ => a.to_string(),
    });

    json!({
        // The id the agent should quote back to `propose`.
        // DOI first: it is the only id every source resolves, so a proposal
        // still works if retrieval fell through to a different source than the
        // one that produced the result.
        "id": paper.ids.doi.clone()
            .or_else(|| paper.ids.openalex.clone())
            .or_else(|| paper.ids.s2.clone())
            .or_else(|| paper.ids.arxiv.clone())
            .unwrap_or_else(|| paper.title.clone()),
        "title": paper.title,
        "authors": paper.byline(),
        "venue": paper.venue,
        "year": paper.year,
        "citationCount": paper.citation_count,
        "doi": paper.ids.doi,
        "arxiv": paper.ids.arxiv,
        "tldr": paper.tldr,
        "abstract": abstract_text,
        "openAccessPdf": paper.open_access_pdf,
    })
}

async fn remember_all(ctx: &RunCtx, papers: &[PaperRef]) {
    for paper in papers {
        ctx.remember(paper).await;
    }
}

pub struct SearchPapersTool {
    source: Arc<dyn PaperSource>,
}

impl SearchPapersTool {
    pub fn new(source: Arc<dyn PaperSource>) -> Self {
        Self { source }
    }
}

#[derive(Deserialize)]
struct SearchArgs {
    query: String,
    #[serde(default)]
    limit: Option<u32>,
    #[serde(default)]
    year: Option<String>,
}

#[async_trait]
impl Tool for SearchPapersTool {
    fn name(&self) -> &str {
        "search_papers"
    }

    fn description(&self) -> &str {
        "Search the literature for papers by keyword, title, author, or topic. \
         Returns compact records with truncated abstracts. Use several targeted \
         searches with different phrasings rather than one broad one — the index \
         matches on wording, so a term the literature actually uses beats a \
         description of the idea."
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "description": "Keyword query. Short noun phrases work best; boolean operators do not."
                },
                "limit": {
                    "type": "integer",
                    "description": "Results to return, 1-10. Default 8. Prefer several \
                                    narrow searches over one wide one.",
                    "minimum": 1,
                    "maximum": 10
                },
                "year": {
                    "type": "string",
                    "description": "Optional year filter: '2018', a range '2015-2020', or open-ended '2020-'."
                }
            },
            "required": ["query"],
            "additionalProperties": false
        })
    }

    async fn call(&self, args: Value, ctx: &RunCtx) -> Result<ToolResult, ToolError> {
        let args: SearchArgs =
            serde_json::from_value(args).map_err(|e| ToolError::BadArgs(e.to_string()))?;

        let papers = self
            .source
            .search(&args.query, args.limit.unwrap_or(8).min(10), args.year.as_deref())
            .await?;
        remember_all(ctx, &papers).await;

        let summary = format!("{} results for \"{}\"", papers.len(), args.query);
        let payload = json!({
            "query": args.query,
            "results": papers.iter().map(|p| brief(p, Some(ABSTRACT_PREVIEW))).collect::<Vec<_>>(),
        });
        Ok(ToolResult::new(payload, summary))
    }
}

pub struct PaperDetailsTool {
    source: Arc<dyn PaperSource>,
}

impl PaperDetailsTool {
    pub fn new(source: Arc<dyn PaperSource>) -> Self {
        Self { source }
    }
}

#[derive(Deserialize)]
struct DetailsArgs {
    id: String,
}

#[async_trait]
impl Tool for PaperDetailsTool {
    fn name(&self) -> &str {
        "paper_details"
    }

    fn description(&self) -> &str {
        "Fetch the full record for one paper, including the complete abstract. \
         Use when a search result looks load-bearing and the truncated abstract \
         is not enough to judge it."
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "string",
                    "description": "A DOI, an arXiv id, or an id returned by an earlier tool call."
                }
            },
            "required": ["id"],
            "additionalProperties": false
        })
    }

    async fn call(&self, args: Value, ctx: &RunCtx) -> Result<ToolResult, ToolError> {
        let args: DetailsArgs =
            serde_json::from_value(args).map_err(|e| ToolError::BadArgs(e.to_string()))?;

        let paper = self.source.paper(&args.id).await?;
        ctx.remember(&paper).await;

        let summary = format!("details for \"{}\"", truncate_title(&paper.title));
        Ok(ToolResult::new(brief(&paper, None), summary))
    }
}

pub struct FollowCitationsTool {
    source: Arc<dyn PaperSource>,
}

impl FollowCitationsTool {
    pub fn new(source: Arc<dyn PaperSource>) -> Self {
        Self { source }
    }
}

#[derive(Deserialize)]
struct FollowArgs {
    id: String,
    direction: Direction,
    #[serde(default)]
    limit: Option<u32>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Citing,
    Cited,
}

#[async_trait]
impl Tool for FollowCitationsTool {
    fn name(&self) -> &str {
        "follow_citations"
    }

    fn description(&self) -> &str {
        "Walk the citation graph from one paper. 'citing' goes forward to work \
         that cites it (what came after, including rebuttals); 'cited' goes back \
         to its references (what it was built on). The fastest route to \
         counter-evidence is usually 'citing' on the paper making the claim."
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "string",
                    "description": "A DOI, an arXiv id, or an id returned by an earlier tool call."
                },
                "direction": {
                    "type": "string",
                    "enum": ["citing", "cited"],
                    "description": "'citing' for papers that cite it, 'cited' for its own references."
                },
                "limit": {
                    "type": "integer",
                    "description": "How many to return, 1-50. Default 15.",
                    "minimum": 1,
                    "maximum": 50
                }
            },
            "required": ["id", "direction"],
            "additionalProperties": false
        })
    }

    async fn call(&self, args: Value, ctx: &RunCtx) -> Result<ToolResult, ToolError> {
        let args: FollowArgs =
            serde_json::from_value(args).map_err(|e| ToolError::BadArgs(e.to_string()))?;
        let limit = args.limit.unwrap_or(15);

        let papers = match args.direction {
            Direction::Citing => self.source.citations(&args.id, limit).await?,
            Direction::Cited => self.source.references(&args.id, limit).await?,
        };
        remember_all(ctx, &papers).await;

        let label = match args.direction {
            Direction::Citing => "citing",
            Direction::Cited => "referenced by",
        };
        let summary = format!("{} papers {} {}", papers.len(), label, args.id);
        let payload = json!({
            "papers": papers.iter().map(|p| brief(p, Some(ABSTRACT_PREVIEW))).collect::<Vec<_>>(),
        });
        Ok(ToolResult::new(payload, summary))
    }
}

fn truncate_title(title: &str) -> String {
    let cut: String = title.chars().take(60).collect();
    if cut.chars().count() < title.chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}
