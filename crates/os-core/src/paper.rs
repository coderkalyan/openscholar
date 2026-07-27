use serde::{Deserialize, Serialize};

/// Stable identifiers for a paper across the sources we query.
///
/// Every field is optional because no single source populates all of them;
/// `doi` is the one we treat as canonical for deduplication when present.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalIds {
    pub doi: Option<String>,
    pub arxiv: Option<String>,
    /// Semantic Scholar's own paper id.
    pub s2: Option<String>,
    /// OpenAlex work id, bare (`W2951066214`).
    pub openalex: Option<String>,
    pub corpus_id: Option<i64>,
}

impl ExternalIds {
    /// The key used to decide whether two records are the same paper.
    ///
    /// DOI first since it is publisher-assigned and survives preprint-to-journal
    /// transitions; arXiv next; S2's id last because it is source-local.
    pub fn dedup_key(&self) -> Option<String> {
        if let Some(doi) = &self.doi {
            return Some(format!("doi:{}", doi.to_ascii_lowercase()));
        }
        if let Some(arxiv) = &self.arxiv {
            return Some(format!("arxiv:{}", arxiv.to_ascii_lowercase()));
        }
        if let Some(openalex) = &self.openalex {
            return Some(format!("openalex:{openalex}"));
        }
        self.s2.as_ref().map(|s| format!("s2:{s}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub name: String,
    pub s2_id: Option<String>,
}

/// A paper as the agent knows it. Sources fill what they can; the agent reasons
/// over whatever is present.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperRef {
    pub ids: ExternalIds,
    pub title: String,
    #[serde(default)]
    pub authors: Vec<Author>,
    pub venue: Option<String>,
    pub year: Option<i32>,
    pub abstract_text: Option<String>,
    /// Semantic Scholar's one-sentence summary, when it has one.
    pub tldr: Option<String>,
    pub citation_count: Option<i64>,
    pub reference_count: Option<i64>,
    pub open_access_pdf: Option<String>,
    pub url: Option<String>,
}

impl PaperRef {
    /// "Ólafsdóttir, Bush, Barry" — trimmed to three names plus et al., which is
    /// what the reading-list byline has room for.
    pub fn byline(&self) -> String {
        let names: Vec<&str> = self.authors.iter().map(|a| a.name.as_str()).collect();
        match names.len() {
            0 => String::new(),
            1..=3 => names.join(", "),
            _ => format!("{}, et al.", names[..3].join(", ")),
        }
    }
}

/// A paper the agent is putting in front of the user, with its reasoning
/// attached. This is what a reading-list card renders.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// Stable within a run, so a client can reconcile replays with live events.
    pub id: String,
    pub paper: PaperRef,
    /// Neutral one-line statement of what the paper found.
    pub why: String,
    /// The agent's take on why it matters for *this* goal.
    pub agent_note: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Agent's own 0–1 relevance estimate, used to order the list.
    pub relevance: f32,
}
