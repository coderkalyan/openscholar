#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("openrouter api key missing (set OPENROUTER_API_KEY)")]
    MissingApiKey,

    #[error("http: {0}")]
    Http(#[from] reqwest::Error),

    #[error("openrouter returned {status}: {body}")]
    Api { status: u16, body: String },

    #[error("openrouter returned no choices")]
    NoChoices,

    #[error("could not decode response: {0}")]
    Decode(#[from] serde_json::Error),
}

impl Error {
    /// Whether retrying the same request could plausibly succeed.
    pub fn is_retryable(&self) -> bool {
        match self {
            Error::Http(e) => e.is_timeout() || e.is_connect(),
            // 429 is rate limiting; 5xx is upstream trouble. Both pass.
            Error::Api { status, .. } => *status == 429 || *status >= 500,
            _ => false,
        }
    }
}
