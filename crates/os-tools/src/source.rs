//! The retrieval abstraction.
//!
//! Tools talk to a `PaperSource`, never to a specific API. This exists because
//! the anonymous Semantic Scholar pool is shared across every unauthenticated
//! caller on the internet and returns 429 for most requests; OpenAlex answers
//! reliably without a key. Neither is complete on its own — OpenAlex is missing
//! abstracts for publishers that forbid redistribution, S2 usually has them — so
//! the useful configuration is a chain rather than a choice.

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use os_core::PaperRef;
use std::sync::Arc;

#[async_trait]
pub trait PaperSource: Send + Sync {
    fn name(&self) -> &str;

    /// Relevance search. `year` is `"2018"`, `"2015-2020"`, or open-ended
    /// `"2020-"` / `"-2010"`.
    async fn search(&self, query: &str, limit: u32, year: Option<&str>) -> Result<Vec<PaperRef>>;

    /// One paper by DOI, arXiv id, or a source-native id.
    async fn paper(&self, id: &str) -> Result<PaperRef>;

    /// Papers citing this one — forward in time.
    async fn citations(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>>;

    /// Papers this one cites — backward in time.
    async fn references(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>>;
}

/// Tries each source in order, falling through on failure.
///
/// Only failures fall through, not empty results: a source that answers "no
/// matches" has answered, and asking the next one would just paper over a
/// genuine gap with a different corpus's idea of relevance.
pub struct Chain {
    sources: Vec<Arc<dyn PaperSource>>,
}

impl Chain {
    pub fn new(sources: Vec<Arc<dyn PaperSource>>) -> Self {
        Self { sources }
    }

    async fn try_each<'a, T, F, Fut>(&'a self, what: &str, mut op: F) -> Result<T>
    where
        F: FnMut(&'a Arc<dyn PaperSource>) -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let mut last: Option<anyhow::Error> = None;

        for source in &self.sources {
            match op(source).await {
                Ok(value) => return Ok(value),
                Err(e) => {
                    tracing::warn!(source = source.name(), %what, error = %e, "source failed, trying next");
                    last = Some(e);
                }
            }
        }

        Err(last.unwrap_or_else(|| anyhow!("no paper sources configured")))
    }
}

#[async_trait]
impl PaperSource for Chain {
    fn name(&self) -> &str {
        "chain"
    }

    async fn search(&self, query: &str, limit: u32, year: Option<&str>) -> Result<Vec<PaperRef>> {
        self.try_each("search", |s| s.search(query, limit, year)).await
    }

    async fn paper(&self, id: &str) -> Result<PaperRef> {
        self.try_each("paper", |s| s.paper(id)).await
    }

    async fn citations(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        self.try_each("citations", |s| s.citations(id, limit)).await
    }

    async fn references(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        self.try_each("references", |s| s.references(id, limit)).await
    }
}

/// The default retrieval stack.
///
/// OpenAlex leads because it answers without a key. Semantic Scholar is added in
/// front of it only when `SEMANTIC_SCHOLAR_API_KEY` is set — anonymous S2 fails
/// roughly nine requests in ten, so including it unauthenticated would spend a
/// retry budget to usually learn nothing.
pub fn default_source() -> Result<Arc<dyn PaperSource>> {
    let openalex: Arc<dyn PaperSource> = Arc::new(crate::openalex::OpenAlexClient::new()?);

    match crate::s2::S2Client::with_api_key_from_env()? {
        Some(s2) => Ok(Arc::new(Chain::new(vec![Arc::new(s2), openalex]))),
        None => Ok(openalex),
    }
}
