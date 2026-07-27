//! OpenAlex client — the default retrieval source.
//!
//! Free, keyless, and generous, provided you identify yourself: putting a
//! contact address in `mailto` moves you onto OpenAlex's polite pool, which is
//! the one with the good latency. Set `OPENSCHOLAR_CONTACT_EMAIL` to yours.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use os_core::{Author, ExternalIds, PaperRef};
use serde::Deserialize;

use crate::source::PaperSource;

const BASE_URL: &str = "https://api.openalex.org";

/// Only the fields we map. OpenAlex works are enormous otherwise — a full record
/// runs to tens of kilobytes, most of it topic taxonomies we do not use.
const SELECT: &str = "id,doi,ids,display_name,publication_year,authorships,primary_location,best_oa_location,cited_by_count,referenced_works,abstract_inverted_index";

/// OpenAlex allows 200 per page; we never want that many in a model's context.
const MAX_PER_PAGE: u32 = 50;

#[derive(Clone)]
pub struct OpenAlexClient {
    http: reqwest::Client,
    mailto: Option<String>,
}

impl OpenAlexClient {
    pub fn new() -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .user_agent(concat!("OpenScholar/", env!("CARGO_PKG_VERSION")))
                .build()?,
            mailto: std::env::var("OPENSCHOLAR_CONTACT_EMAIL")
                .ok()
                .filter(|e| !e.trim().is_empty()),
        })
    }

    async fn get<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T> {
        let mut req = self.http.get(format!("{BASE_URL}{path}")).query(params);
        if let Some(mailto) = &self.mailto {
            req = req.query(&[("mailto", mailto)]);
        }

        let response = req.send().await.context("openalex request failed")?;
        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(anyhow!(
                "openalex returned {status}: {}",
                body.chars().take(300).collect::<String>()
            ));
        }

        serde_json::from_str(&body)
            .with_context(|| format!("decoding {path}: {}", body.chars().take(300).collect::<String>()))
    }

    /// Resolve any id we were handed to a bare OpenAlex work id, fetching if
    /// necessary. Citation queries are keyed on `W…` and nothing else.
    async fn work_id(&self, id: &str) -> Result<String> {
        if let Some(w) = bare_work_id(id) {
            return Ok(w);
        }
        let paper = self.paper(id).await?;
        paper
            .ids
            .openalex
            .ok_or_else(|| anyhow!("no OpenAlex record for '{id}'"))
    }

    /// Fetch a batch of works by OpenAlex id in one request.
    async fn by_ids(&self, ids: &[String], limit: u32) -> Result<Vec<PaperRef>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let filter = format!("openalex_id:{}", ids.join("|"));
        let per_page = limit.clamp(1, MAX_PER_PAGE).to_string();
        let page: Page = self
            .get(
                "/works",
                &[
                    ("filter", filter.as_str()),
                    ("per-page", per_page.as_str()),
                    ("select", SELECT),
                ],
            )
            .await?;
        Ok(page.results.into_iter().map(Into::into).collect())
    }
}

#[async_trait]
impl PaperSource for OpenAlexClient {
    fn name(&self) -> &str {
        "openalex"
    }

    async fn search(&self, query: &str, limit: u32, year: Option<&str>) -> Result<Vec<PaperRef>> {
        let per_page = limit.clamp(1, MAX_PER_PAGE).to_string();
        let mut params = vec![
            ("search", query),
            ("per-page", per_page.as_str()),
            ("select", SELECT),
        ];

        let filter = year.and_then(year_filter);
        if let Some(filter) = &filter {
            params.push(("filter", filter.as_str()));
        }

        let page: Page = self.get("/works", &params).await?;
        Ok(page.results.into_iter().map(Into::into).collect())
    }

    async fn paper(&self, id: &str) -> Result<PaperRef> {
        let work: Work = self
            .get(&format!("/works/{}", entity_path(id)), &[("select", SELECT)])
            .await?;
        Ok(work.into())
    }

    async fn citations(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        let work_id = self.work_id(id).await?;
        let filter = format!("cites:{work_id}");
        let per_page = limit.clamp(1, MAX_PER_PAGE).to_string();

        let page: Page = self
            .get(
                "/works",
                &[
                    ("filter", filter.as_str()),
                    ("per-page", per_page.as_str()),
                    ("select", SELECT),
                    // Most-cited first: with a thousand citing papers, the ones
                    // worth a researcher's attention are not a random sample.
                    ("sort", "cited_by_count:desc"),
                ],
            )
            .await?;
        Ok(page.results.into_iter().map(Into::into).collect())
    }

    async fn references(&self, id: &str, limit: u32) -> Result<Vec<PaperRef>> {
        // References come back as a list of ids on the work itself, so this is
        // two round trips: fetch the work, then resolve its outbound edges.
        let work: Work = self
            .get(
                &format!("/works/{}", entity_path(id)),
                &[("select", "id,referenced_works")],
            )
            .await?;

        let ids: Vec<String> = work
            .referenced_works
            .iter()
            .filter_map(|url| bare_work_id(url))
            .take(limit.clamp(1, MAX_PER_PAGE) as usize)
            .collect();

        self.by_ids(&ids, limit).await
    }
}

/// Turn whatever the model quoted into something the `/works/{id}` path accepts.
fn entity_path(id: &str) -> String {
    let id = id.trim();
    if let Some(w) = bare_work_id(id) {
        return w;
    }
    if let Some(doi) = id.strip_prefix("https://doi.org/") {
        return format!("doi:{doi}");
    }
    if id.starts_with("10.") {
        return format!("doi:{id}");
    }
    if let Some(arxiv) = id
        .strip_prefix("arXiv:")
        .or_else(|| id.strip_prefix("arxiv:"))
    {
        // arXiv registers a DOI for every preprint, which OpenAlex indexes even
        // though it will not take a bare arXiv id.
        return format!("doi:10.48550/arXiv.{arxiv}");
    }
    id.to_string()
}

/// `https://openalex.org/W123` and `W123` both reduce to `W123`; anything else
/// is not an OpenAlex id.
fn bare_work_id(id: &str) -> Option<String> {
    let tail = id.trim().rsplit('/').next().unwrap_or_default();
    let is_work = tail.starts_with('W')
        && tail.len() > 1
        && tail[1..].chars().all(|c| c.is_ascii_digit());
    is_work.then(|| tail.to_string())
}

/// Translate the S2-style year syntax the tools expose into an OpenAlex filter.
fn year_filter(year: &str) -> Option<String> {
    let year = year.trim();
    if year.is_empty() {
        return None;
    }
    // OpenAlex has no open-ended range syntax, but it does have > and <, which
    // are exclusive — hence the ±1.
    if let Some(from) = year.strip_suffix('-') {
        let from: i32 = from.trim().parse().ok()?;
        return Some(format!("publication_year:>{}", from - 1));
    }
    if let Some(to) = year.strip_prefix('-') {
        let to: i32 = to.trim().parse().ok()?;
        return Some(format!("publication_year:<{}", to + 1));
    }
    Some(format!("publication_year:{year}"))
}

/// OpenAlex ships abstracts as a word→positions map, to sidestep publishers'
/// prohibitions on redistributing the running text. Invert it back.
fn reconstruct_abstract(index: &BTreeMap<String, Vec<u32>>) -> Option<String> {
    if index.is_empty() {
        return None;
    }
    let mut words: Vec<(u32, &str)> = index
        .iter()
        .flat_map(|(word, positions)| positions.iter().map(move |p| (*p, word.as_str())))
        .collect();
    words.sort_unstable_by_key(|(position, _)| *position);

    let text = words
        .into_iter()
        .map(|(_, word)| word)
        .collect::<Vec<_>>()
        .join(" ");
    (!text.trim().is_empty()).then_some(text)
}

/// Titles arrive with the publisher's inline markup intact (`<i>`, `<sub>`).
fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    results: Vec<Work>,
}

#[derive(Deserialize)]
struct Work {
    id: Option<String>,
    doi: Option<String>,
    ids: Option<WorkIds>,
    display_name: Option<String>,
    publication_year: Option<i32>,
    #[serde(default)]
    authorships: Vec<Authorship>,
    primary_location: Option<Location>,
    best_oa_location: Option<Location>,
    cited_by_count: Option<i64>,
    #[serde(default)]
    referenced_works: Vec<String>,
    abstract_inverted_index: Option<BTreeMap<String, Vec<u32>>>,
}

#[derive(Deserialize)]
struct WorkIds {
    doi: Option<String>,
}

#[derive(Deserialize)]
struct Authorship {
    author: Option<AuthorRef>,
}

#[derive(Deserialize)]
struct AuthorRef {
    id: Option<String>,
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct Location {
    source: Option<Source>,
    pdf_url: Option<String>,
    landing_page_url: Option<String>,
}

#[derive(Deserialize)]
struct Source {
    display_name: Option<String>,
}

impl From<Work> for PaperRef {
    fn from(work: Work) -> Self {
        let doi = work
            .doi
            .or_else(|| work.ids.and_then(|i| i.doi))
            // Stored bare so it matches what S2 returns and what a user types.
            .map(|d| d.trim_start_matches("https://doi.org/").to_string());

        // arXiv preprints carry a 10.48550/arXiv.NNNN.NNNNN DOI; recovering the
        // bare id from it means the reading list can show an arXiv link.
        let arxiv = doi.as_ref().and_then(|d| {
            d.strip_prefix("10.48550/arxiv.")
                .or_else(|| d.strip_prefix("10.48550/arXiv."))
                .map(str::to_string)
        });

        let reference_count = work.referenced_works.len() as i64;

        PaperRef {
            ids: ExternalIds {
                doi,
                arxiv,
                s2: None,
                openalex: work.id.as_deref().and_then(bare_work_id),
                corpus_id: None,
            },
            title: work.display_name.as_deref().map(strip_markup).unwrap_or_default(),
            authors: work
                .authorships
                .into_iter()
                .filter_map(|a| a.author)
                .filter_map(|a| {
                    a.display_name.map(|name| Author {
                        name,
                        s2_id: a.id,
                    })
                })
                .collect(),
            venue: work
                .primary_location
                .as_ref()
                .and_then(|l| l.source.as_ref())
                .and_then(|s| s.display_name.clone()),
            year: work.publication_year,
            abstract_text: work
                .abstract_inverted_index
                .as_ref()
                .and_then(reconstruct_abstract),
            // OpenAlex has no equivalent of S2's tldr.
            tldr: None,
            citation_count: work.cited_by_count,
            reference_count: (reference_count > 0).then_some(reference_count),
            open_access_pdf: work.best_oa_location.as_ref().and_then(|l| l.pdf_url.clone()),
            url: work
                .primary_location
                .and_then(|l| l.landing_page_url),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_work_id_accepts_both_forms() {
        assert_eq!(bare_work_id("W2951066214").as_deref(), Some("W2951066214"));
        assert_eq!(
            bare_work_id("https://openalex.org/W2951066214").as_deref(),
            Some("W2951066214")
        );
        assert_eq!(bare_work_id("10.1038/nn.4650"), None);
        assert_eq!(bare_work_id("Windows"), None);
    }

    #[test]
    fn entity_path_routes_each_id_flavour() {
        assert_eq!(entity_path("10.1038/nn.4650"), "doi:10.1038/nn.4650");
        assert_eq!(
            entity_path("https://doi.org/10.1038/nn.4650"),
            "doi:10.1038/nn.4650"
        );
        assert_eq!(entity_path("arXiv:1701.03448"), "doi:10.48550/arXiv.1701.03448");
        assert_eq!(entity_path("W2951066214"), "W2951066214");
    }

    #[test]
    fn year_filter_handles_open_ended_ranges() {
        assert_eq!(year_filter("2018").as_deref(), Some("publication_year:2018"));
        assert_eq!(
            year_filter("2015-2020").as_deref(),
            Some("publication_year:2015-2020")
        );
        // Exclusive comparison, so "from 2020" is "> 2019".
        assert_eq!(year_filter("2020-").as_deref(), Some("publication_year:>2019"));
        assert_eq!(year_filter("-2010").as_deref(), Some("publication_year:<2011"));
        assert_eq!(year_filter(""), None);
    }

    #[test]
    fn abstract_reconstruction_restores_word_order() {
        let index = BTreeMap::from([
            ("replay".to_string(), vec![1, 4]),
            ("Hippocampal".to_string(), vec![0]),
            ("is".to_string(), vec![2]),
            ("not".to_string(), vec![3]),
        ]);
        assert_eq!(
            reconstruct_abstract(&index).as_deref(),
            Some("Hippocampal replay is not replay")
        );
        assert_eq!(reconstruct_abstract(&BTreeMap::new()), None);
    }

    #[test]
    fn strip_markup_removes_publisher_tags() {
        assert_eq!(
            strip_markup("The grand challenges of <i>Science Robotics</i>"),
            "The grand challenges of Science Robotics"
        );
        assert_eq!(strip_markup("CO<sub>2</sub> uptake"), "CO2 uptake");
    }
}
