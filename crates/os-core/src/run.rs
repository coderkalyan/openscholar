use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub Uuid);

impl RunId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for RunId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for RunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Which dispatch mode the Explore composer fired. Mirrors `COMPOSER.graph.acts`
/// in the frontend; each maps to a different system prompt over the same loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    /// Find papers on a topic, author, or DOI.
    Find,
    /// Find evidence *against* a stated claim.
    Counter,
    /// Follow citations forward or back from a given paper.
    Outward,
}

impl Act {
    pub fn as_str(self) -> &'static str {
        match self {
            Act::Find => "find",
            Act::Counter => "counter",
            Act::Outward => "outward",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRun {
    /// What the user typed into the composer.
    pub goal: String,
    pub act: Act,
    /// Hard ceiling on model turns. `None` takes the runtime default.
    pub max_steps: Option<u32>,
}

impl StartRun {
    pub fn find(goal: impl Into<String>) -> Self {
        Self {
            goal: goal.into(),
            act: Act::Find,
            max_steps: None,
        }
    }
}
