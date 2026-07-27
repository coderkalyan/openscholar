//! Run transcripts, for working on prompts.
//!
//! Writes two things per run: `turn-NN.json`, the exact request as sent, and
//! `transcript.md`, the same thing rendered to be read. The markdown is the
//! point — the JSON has every byte but nobody tunes a system prompt by reading
//! it through `\n` escapes.
//!
//! Off unless a trace directory is configured. Writes are synchronous and small;
//! this is a development tool and not on the path of a normal run.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use os_core::RunId;
use os_llm::{ChatRequest, ChatResponse, Message, Recorder, Role};

/// Tool payloads run to thousands of characters of JSON. Enough goes into the
/// markdown to see what came back; the untruncated version is in the turn file.
const PAYLOAD_PREVIEW: usize = 1200;

pub struct FileRecorder {
    dir: PathBuf,
    state: Mutex<State>,
}

struct State {
    turn: u32,
    /// Messages already rendered. Each turn resends the whole history, so the
    /// transcript shows only what is new — otherwise turn twelve reprints
    /// eleven turns of context and the file is unreadable.
    rendered: usize,
    tools_written: bool,
}

impl FileRecorder {
    /// Creates `<base>/<run id>/`. Fails only if the directory cannot be made,
    /// which the caller should treat as "run without tracing" rather than fatal.
    pub fn new(base: &Path, run_id: RunId, model: &str) -> std::io::Result<Self> {
        let dir = base.join(run_id.to_string());
        fs::create_dir_all(&dir)?;

        let recorder = Self {
            dir,
            state: Mutex::new(State {
                turn: 0,
                rendered: 0,
                tools_written: false,
            }),
        };
        recorder.append(&format!("# Run `{run_id}`\n\n`{model}`\n"));
        Ok(recorder)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn append(&self, text: &str) {
        let path = self.dir.join("transcript.md");
        // Errors here are not worth failing a run over, but silently producing
        // no transcript when one was asked for would be worse.
        let existing = fs::read_to_string(&path).unwrap_or_default();
        if let Err(e) = fs::write(&path, format!("{existing}{text}")) {
            tracing::warn!(path = %path.display(), error = %e, "could not write transcript");
        }
    }
}

impl Recorder for FileRecorder {
    fn turn(&self, request: &ChatRequest, response: Option<&ChatResponse>, detail: &str) {
        let mut state = match self.state.lock() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.turn += 1;
        let turn = state.turn;

        if let Ok(json) = serde_json::to_string_pretty(request) {
            let path = self.dir.join(format!("turn-{turn:02}.json"));
            let _ = fs::write(path, json);
        }

        let mut out = String::new();

        // The tool definitions are identical every turn; render them once, up
        // front, where they read as a reference section.
        if !state.tools_written {
            state.tools_written = true;
            out.push_str("\n## Tools\n");
            for tool in &request.tools {
                out.push_str(&format!(
                    "\n### `{}`\n\n{}\n\n```json\n{}\n```\n",
                    tool.function.name,
                    tool.function.description,
                    serde_json::to_string_pretty(&tool.function.parameters)
                        .unwrap_or_else(|_| "{}".into()),
                ));
            }
        }

        out.push_str(&format!("\n## Turn {turn}\n"));
        if let Some(choice) = &request.tool_choice {
            out.push_str(&format!("\n> tool_choice: `{choice}`\n"));
        }

        for message in request.messages.iter().skip(state.rendered) {
            out.push_str(&render_message(message));
        }
        state.rendered = request.messages.len();

        out.push_str("\n### → assistant\n");
        match response {
            Some(response) => {
                let usage = response
                    .usage
                    .map(|u| format!(" · {} in / {} out", u.prompt_tokens, u.completion_tokens))
                    .unwrap_or_default();
                out.push_str(&format!("\n_{}{}_\n", response.model, usage));

                if let Some(choice) = response.choices.first() {
                    out.push_str(&render_body(&choice.message));
                }
            }
            None => out.push_str(&format!("\n**failed:** {detail}\n")),
        }

        drop(state);
        self.append(&out);
    }
}

fn render_message(message: &Message) -> String {
    let label = match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    };
    format!("\n### {label}\n{}", render_body(message))
}

/// Content and tool calls, whichever are present. An assistant turn often has
/// only calls; a tool turn only content.
fn render_body(message: &Message) -> String {
    let mut out = String::new();

    if let Some(text) = message.content.as_deref().filter(|t| !t.trim().is_empty()) {
        let text = if message.role == Role::Tool {
            truncate(text, PAYLOAD_PREVIEW)
        } else {
            text.to_string()
        };
        out.push_str(&format!("\n{text}\n"));
    }

    for call in &message.tool_calls {
        out.push_str(&format!(
            "\n→ `{}({})`\n",
            call.function.name,
            truncate(&call.function.arguments, 400)
        ));
    }

    if out.is_empty() {
        out.push_str("\n_(empty)_\n");
    }
    out
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max).collect();
    format!("{head}\n… truncated, full payload in the turn file")
}

#[cfg(test)]
mod tests {
    use super::*;
    use os_llm::{Choice, ToolCall, ToolDef};

    fn scratch() -> PathBuf {
        std::env::temp_dir().join(format!("os-trace-test-{}", RunId::new()))
    }

    fn request(messages: Vec<Message>) -> ChatRequest {
        ChatRequest {
            model: "deepseek/deepseek-v4-flash".into(),
            messages,
            tools: vec![ToolDef::new(
                "propose",
                "Add a paper to the reading list.",
                serde_json::json!({"type": "object"}),
            )],
            temperature: None,
            max_tokens: Some(8192),
            parallel_tool_calls: None,
            tool_choice: None,
        }
    }

    fn replied(text: &str) -> ChatResponse {
        ChatResponse {
            id: "gen-1".into(),
            model: "deepseek/deepseek-v4-flash".into(),
            choices: vec![Choice {
                message: Message::assistant_calls(
                    Some(text.into()),
                    vec![ToolCall {
                        id: "call_1".into(),
                        kind: "function".into(),
                        function: os_llm::FunctionCall {
                            name: "search_papers".into(),
                            arguments: r#"{"query":"copy and patch"}"#.into(),
                        },
                    }],
                ),
                finish_reason: None,
            }],
            usage: None,
        }
    }

    #[test]
    fn transcript_renders_each_turn_without_repeating_history() {
        let base = scratch();
        let run_id = RunId::new();
        let recorder = FileRecorder::new(&base, run_id, "deepseek/deepseek-v4-flash").unwrap();

        let first = vec![Message::system("SYSTEM PROMPT"), Message::user("the goal")];
        recorder.turn(&request(first.clone()), Some(&replied("thinking")), "{}");

        // The second turn resends everything plus the new messages.
        let mut second = first.clone();
        second.push(Message::assistant_calls(Some("thinking".into()), Vec::new()));
        second.push(Message::tool_result("call_1", "RESULT PAYLOAD"));
        recorder.turn(&request(second), Some(&replied("more")), "{}");

        let transcript = fs::read_to_string(base.join(run_id.to_string()).join("transcript.md"))
            .expect("transcript written");

        // Tools once, up front.
        assert_eq!(transcript.matches("### `propose`").count(), 1);
        // The system prompt is rendered where it enters, and not again — the
        // whole point of tracking `rendered`.
        assert_eq!(transcript.matches("SYSTEM PROMPT").count(), 1);
        assert_eq!(transcript.matches("RESULT PAYLOAD").count(), 1);
        assert!(transcript.contains("## Turn 1"));
        assert!(transcript.contains("## Turn 2"));
        assert!(transcript.contains("→ `search_papers("));

        // The exact request is kept alongside, per turn.
        let raw = fs::read_to_string(base.join(run_id.to_string()).join("turn-02.json")).unwrap();
        assert!(raw.contains("SYSTEM PROMPT"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_failed_turn_is_recorded_rather_than_dropped() {
        let base = scratch();
        let run_id = RunId::new();
        let recorder = FileRecorder::new(&base, run_id, "m").unwrap();

        recorder.turn(&request(vec![Message::user("hi")]), None, "openrouter returned 402");

        let transcript = fs::read_to_string(base.join(run_id.to_string()).join("transcript.md"))
            .unwrap();
        assert!(transcript.contains("**failed:** openrouter returned 402"));

        let _ = fs::remove_dir_all(&base);
    }
}
