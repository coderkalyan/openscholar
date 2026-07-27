use std::sync::Arc;
use std::time::Duration;

use crate::types::{ChatRequest, ChatResponse, Message, ToolChoice, ToolDef};
use crate::{Error, Result};

const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";

/// Generous for a turn that is usually one tool call, but leaves headroom for a
/// reasoning model's hidden tokens and for the closing summary paragraph.
const DEFAULT_MAX_TOKENS: u32 = 8192;

#[derive(Debug, Clone)]
pub struct Config {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    /// Sent as `HTTP-Referer` / `X-Title`; OpenRouter uses these for attribution
    /// on its public leaderboards.
    pub app_url: String,
    pub app_title: String,
    pub request_timeout: Duration,
    pub max_retries: u32,
    /// Ceiling on completion tokens per turn.
    ///
    /// Must be set. Left unset, the serving provider substitutes its own maximum
    /// — 64k or more — and OpenRouter pre-authorizes the whole amount against
    /// your balance before the request runs, so a turn that would have emitted
    /// three hundred tokens gets refused with a 402. An agent turn is a tool
    /// call and a sentence of reasoning; it does not need the ceiling.
    pub max_tokens: u32,
}

impl Config {
    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            model: model.into(),
            base_url: DEFAULT_BASE_URL.to_string(),
            app_url: "https://github.com/openscholar".to_string(),
            app_title: "OpenScholar".to_string(),
            request_timeout: Duration::from_secs(180),
            max_retries: 3,
            max_tokens: DEFAULT_MAX_TOKENS,
        }
    }

    /// Reads `OPENROUTER_API_KEY`, plus `OPENSCHOLAR_MODEL` and
    /// `OPENSCHOLAR_MAX_TOKENS` if set.
    pub fn from_env() -> Result<Self> {
        let key = std::env::var("OPENROUTER_API_KEY")
            .ok()
            .filter(|k| !k.trim().is_empty())
            .ok_or(Error::MissingApiKey)?;
        let model = std::env::var("OPENSCHOLAR_MODEL")
            .unwrap_or_else(|_| crate::MODEL_DEFAULT.to_string());

        let mut config = Self::new(key, model);
        if let Some(max_tokens) = std::env::var("OPENSCHOLAR_MAX_TOKENS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
        {
            config.max_tokens = max_tokens;
        }
        Ok(config)
    }
}

/// Observes each model turn. Implemented by `os-agent` to write transcripts.
///
/// Hooked here rather than in the loop so what gets recorded is the request that
/// was actually sent — a transcript reassembled from the prompt sources is a
/// guess about what the model saw, which is exactly the thing you cannot afford
/// to guess at while tuning prompts.
pub trait Recorder: Send + Sync {
    /// `detail` is the raw response body on success, the error otherwise.
    fn turn(&self, request: &ChatRequest, response: Option<&ChatResponse>, detail: &str);
}

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    config: Config,
    recorder: Option<Arc<dyn Recorder>>,
}

impl Client {
    pub fn new(config: Config) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(config.request_timeout)
            .build()?;
        Ok(Self {
            http,
            config,
            recorder: None,
        })
    }

    pub fn model(&self) -> &str {
        &self.config.model
    }

    /// A clone of this client that reports every turn to `recorder`.
    ///
    /// Per-run rather than per-client: one `Client` serves every run, and a
    /// transcript belongs to one of them.
    pub fn with_recorder(&self, recorder: Arc<dyn Recorder>) -> Self {
        Self {
            http: self.http.clone(),
            config: self.config.clone(),
            recorder: Some(recorder),
        }
    }

    /// One chat completion, retrying transient failures with exponential backoff.
    pub async fn chat(
        &self,
        messages: Vec<Message>,
        tools: Vec<ToolDef>,
        choice: ToolChoice,
    ) -> Result<ChatResponse> {
        let mut request = ChatRequest {
            model: self.config.model.clone(),
            messages,
            tools,
            // Neither gpt-5.6-terra nor nemotron-3-super lists
            // `parallel_tool_calls` in its supported parameters, and OpenRouter
            // silently drops what a provider does not take. Both emit multiple
            // `tool_calls` in one turn regardless, which is all the loop needs.
            parallel_tool_calls: None,
            temperature: None,
            max_tokens: Some(self.config.max_tokens),
            tool_choice: None,
        };
        request.set_tool_choice(&choice);

        let mut attempt = 0;
        loop {
            match self.send(&request).await {
                Ok((response, raw)) => {
                    if let Some(recorder) = &self.recorder {
                        recorder.turn(&request, Some(&response), &raw);
                    }
                    return Ok(response);
                }
                Err(e) if e.is_retryable() && attempt < self.config.max_retries => {
                    // 1s, 2s, 4s. Plain exponential — OpenRouter's 429s clear
                    // fast enough that jitter has not been worth the complexity.
                    let backoff = Duration::from_secs(1 << attempt);
                    tracing::warn!(attempt, ?backoff, error = %e, "retrying openrouter request");
                    tokio::time::sleep(backoff).await;
                    attempt += 1;
                }
                Err(e) => {
                    // Recorded too: a turn that failed is often the one you
                    // most want to read back.
                    if let Some(recorder) = &self.recorder {
                        recorder.turn(&request, None, &e.to_string());
                    }
                    return Err(e);
                }
            }
        }
    }

    /// Returns the parsed response alongside the raw body, so a recorder can
    /// keep what the provider actually sent rather than our reading of it.
    async fn send(&self, request: &ChatRequest) -> Result<(ChatResponse, String)> {
        let response = self
            .http
            .post(format!("{}/chat/completions", self.config.base_url))
            .bearer_auth(&self.config.api_key)
            .header("HTTP-Referer", &self.config.app_url)
            .header("X-Title", &self.config.app_title)
            .json(request)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            // 402 is charged against `max_tokens`, not against what the turn
            // would actually have used, so it is as often a configuration
            // problem as an empty wallet.
            if status == reqwest::StatusCode::PAYMENT_REQUIRED {
                tracing::error!(
                    max_tokens = request.max_tokens,
                    "openrouter refused on credits; it reserves max_tokens up front — \
                     lower OPENSCHOLAR_MAX_TOKENS or use a :free model"
                );
            }
            return Err(Error::Api {
                status: status.as_u16(),
                body: truncate(&body, 2000),
            });
        }

        // OpenRouter can return 200 with an error object when an upstream
        // provider fails mid-stream, so a successful status is not enough.
        let parsed: ChatResponse = serde_json::from_str(&body).map_err(|e| {
            tracing::error!(body = %truncate(&body, 2000), "unparseable openrouter response");
            Error::Decode(e)
        })?;

        if parsed.choices.is_empty() {
            return Err(Error::NoChoices);
        }
        Ok((parsed, body))
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    // Do not split a multi-byte character.
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}… ({} bytes total)", &s[..end], s.len())
}
