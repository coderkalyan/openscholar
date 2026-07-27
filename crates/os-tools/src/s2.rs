//! Semantic Scholar Graph API client.
//!
//! Unauthenticated use draws on a rate-limit pool shared with every other
//! anonymous caller on the internet; measured, it answers about one request in
//! ten and 429s the rest. That is why [`crate::source::default_source`] only
//! puts this source in the chain when `SEMANTIC_SCHOLAR_API_KEY` is set. With a
//! key it is the better source — it is the only one of the two that carries
//! `tldr` summaries and it has abstracts where OpenAlex is blocked from
//! redistributing them.

use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use os_core::{Author, ExternalIds, PaperRef};
use serde::Deserialize;

use crate::source::PaperSource;

const BASE_URL: &str = "https://api.semanticscholar.org/graph/v1";

/// Everything we want on a paper, in one round trip. S2 returns only the fields
/// you ask for.
const FIELDS: &str = "paperId,externalIds,title,authors,venue,year,abstract,tldr,citationCount,referenceCount,openAccessPdf,url";

#[derive(Clone)]
pub struct S2Client {
    http: reqwest::Client,
    api_key: Option<String>,
    max_retries: u32,
}

impl S2Client {
    /// An anonymous client. Useful for one-off checks; too unreliable to build
    /// the agent's retrieval on.
    pub fn new() -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .user_agent(concat!("OpenScholar/", env!("CARGO_PKG_VERSION")))
                .build()?,
            api_key: std::env::var("SEMANTIC_SCHOLAR_API_KEY")
                .ok()
                .filter(|k| !k.trim().is_empty()),
            max_retries: 4,
        })
    }

    /// `Some` only when a key is configured, so callers can decide whether S2 is
    /// worth including at all.
    pub fn with_api_key_from_env() -> Result<Option<Self>> {
        let client = Self::new()?;
        Ok(client.api_key.is_some().then_some(client))
    }
}

#[async_trait]
impl PaperSource for S2Client {
    fn name(&self) -> &str {
        "semantic-scholar"
    }

    async fn search(&self, query: &str, limit: u32, year: Option<&str>) -> Result<Vec<PaperRef>> {
        let limit = limit.clamp(1, 20).to_string();
        let mut params = vec![
            ("query", query),
            ("limit", limit.as_str()),
            ("fields", FIELDS),
        ];
        if let Some(year) = year {
            params.push(("year", year));
        }

        let body: SearchResponse = self.get("/paper/search", &params).await?;
        Ok(body.data.into_iter().map(Into::into).collect())
    }

    /// Full record for one paper. `id` may be an S2 id, `DOI:10.…`, or
    /// `arXiv:1234.5678` — S2 accepts all three.
    async fn paper(&self, id: &str) -> Result<PaperRef> {
        let path = format!("/paper/{}", qualify(id));
        let raw: RawPaper = self.get(&path, &[("fields", FIELDS)]).await?;
        Ok(raw.into())
    }

    /// Papers that cite this one — forward in time.
    async fn citations(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        let limit = limit.clamp(1, 50).to_string();
        let path = format!("/paper/{}/citations", qualify(id));
        let fields = format!("citingPaper.{}", FIELDS.replace(',', ",citingPaper."));
        let body: EdgeResponse = self.get(&path, &[("limit", &limit), ("fields", &fields)]).await?;
        Ok(body
            .data
            .into_iter()
            .filter_map(|e| e.citing_paper)
            .map(Into::into)
            .collect())
    }

    /// Papers this one cites — backward in time.
    async fn references(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        let limit = limit.clamp(1, 50).to_string();
        let path = format!("/paper/{}/references", qualify(id));
        let fields = format!("citedPaper.{}", FIELDS.replace(',', ",citedPaper."));
        let body: EdgeResponse = self.get(&path, &[("limit", &limit), ("fields", &fields)]).await?;
        Ok(body
            .data
            .into_iter()
            .filter_map(|e| e.cited_paper)
            .map(Into::into)
            .collect())
    }
}

impl S2Client {
    async fn get<T: for<'de> Deserialize<'de>>(&self, path: &str, params: &[(&str, &str)]) -> Result<T> {
        let url = format!("{BASE_URL}{path}");
        let mut attempt = 0;

        loop {
            let mut req = self.http.get(&url).query(params);
            if let Some(key) = &self.api_key {
                req = req.header("x-api-key", key);
            }

            let response = req.send().await.context("semantic scholar request failed")?;
            let status = response.status();

            // The shared anonymous pool means 429 is the common case, not an
            // error condition. Back off further than we would for a 5xx.
            if status == 429 || status.is_server_error() {
                if attempt >= self.max_retries {
                    return Err(anyhow!("semantic scholar returned {status} after {attempt} retries"));
                }
                let backoff = Duration::from_millis(500 * (1 << attempt));
                tracing::warn!(%status, attempt, ?backoff, "semantic scholar backoff");
                tokio::time::sleep(backoff).await;
                attempt += 1;
                continue;
            }

            let body = response.text().await?;
            if !status.is_success() {
                return Err(anyhow!("semantic scholar returned {status}: {body}"));
            }
            return serde_json::from_str(&body)
                .with_context(|| format!("decoding {path}: {}", first_chars(&body, 400)));
        }
    }
}

/// S2 takes a bare id, or one tagged with its namespace. Pass through anything
/// already tagged; otherwise decide from the shape.
fn qualify(id: &str) -> String {
    let id = id.trim();
    if id.contains(':') {
        return id.to_string();
    }
    if id.starts_with("10.") {
        return format!("DOI:{id}");
    }
    // arXiv ids look like 1706.03762 or 2301.00234v2.
    if id.split('.').count() == 2 && id.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return format!("arXiv:{id}");
    }
    id.to_string()
}

fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[derive(Deserialize)]
struct SearchResponse {
    #[serde(default)]
    data: Vec<RawPaper>,
}

#[derive(Deserialize)]
struct EdgeResponse {
    #[serde(default)]
    data: Vec<Edge>,
}

#[derive(Deserialize)]
struct Edge {
    #[serde(rename = "citingPaper")]
    citing_paper: Option<RawPaper>,
    #[serde(rename = "citedPaper")]
    cited_paper: Option<RawPaper>,
}

#[derive(Deserialize)]
struct RawPaper {
    #[serde(rename = "paperId")]
    paper_id: Option<String>,
    #[serde(rename = "externalIds")]
    external_ids: Option<RawExternalIds>,
    title: Option<String>,
    #[serde(default)]
    authors: Vec<RawAuthor>,
    venue: Option<String>,
    year: Option<i32>,
    #[serde(rename = "abstract")]
    abstract_text: Option<String>,
    tldr: Option<RawTldr>,
    #[serde(rename = "citationCount")]
    citation_count: Option<i64>,
    #[serde(rename = "referenceCount")]
    reference_count: Option<i64>,
    #[serde(rename = "openAccessPdf")]
    open_access_pdf: Option<RawPdf>,
    url: Option<String>,
}

#[derive(Deserialize)]
struct RawExternalIds {
    #[serde(rename = "DOI")]
    doi: Option<String>,
    #[serde(rename = "ArXiv")]
    arxiv: Option<String>,
    #[serde(rename = "CorpusId")]
    corpus_id: Option<i64>,
}

#[derive(Deserialize)]
struct RawAuthor {
    #[serde(rename = "authorId")]
    author_id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawTldr {
    text: Option<String>,
}

#[derive(Deserialize)]
struct RawPdf {
    url: Option<String>,
}

impl From<RawPaper> for PaperRef {
    fn from(raw: RawPaper) -> Self {
        let ext = raw.external_ids.unwrap_or(RawExternalIds {
            doi: None,
            arxiv: None,
            corpus_id: None,
        });
        PaperRef {
            ids: ExternalIds {
                doi: ext.doi,
                arxiv: ext.arxiv,
                s2: raw.paper_id,
                openalex: None,
                corpus_id: ext.corpus_id,
            },
            title: raw.title.unwrap_or_default(),
            authors: raw
                .authors
                .into_iter()
                .filter_map(|a| {
                    a.name.map(|name| Author {
                        name,
                        s2_id: a.author_id,
                    })
                })
                .collect(),
            venue: raw.venue.filter(|v| !v.is_empty()),
            year: raw.year,
            abstract_text: raw.abstract_text,
            tldr: raw.tldr.and_then(|t| t.text),
            citation_count: raw.citation_count,
            reference_count: raw.reference_count,
            open_access_pdf: raw.open_access_pdf.and_then(|p| p.url),
            url: raw.url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::qualify;

    #[test]
    fn qualify_tags_bare_ids_by_shape() {
        assert_eq!(qualify("10.1038/nn.4650"), "DOI:10.1038/nn.4650");
        assert_eq!(qualify("1706.03762"), "arXiv:1706.03762");
        assert_eq!(qualify("DOI:10.1/x"), "DOI:10.1/x");
        // A bare S2 hash has no dots and is passed through untouched.
        let s2 = "649def34f8be52c8b66281af98ae884c09aef38b";
        assert_eq!(qualify(s2), s2);
    }
}
