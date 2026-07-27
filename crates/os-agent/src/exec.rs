//! The loop itself: model turn, tool turn, repeat.

use os_core::{Act, DoneReason, RunEvent};
use os_llm::{Client, Message, ToolChoice, ToolDef};
use os_tools::{RunCtx, ToolError, ToolRegistry};
use tokio_util::sync::CancellationToken;

use crate::prompt::system_prompt;

/// Steps left when a run that has delivered nothing gets told so.
///
/// One message, once. Forcing the issue with `tool_choice` was tried and
/// removed: it papers over a model that cannot hold a plan across a dozen turns,
/// and a model compelled to propose when it has nothing good proposes something
/// bad. If a run still ends empty, that is a real signal about the model or the
/// prompt, and it should be visible rather than absorbed.
const PROPOSE_RESERVE: u32 = 4;

/// Sent once, when a run is nearly out of budget with nothing delivered.
///
/// Phrased around the consequence rather than the rule: "the list is empty" is a
/// fact the model can check for itself, where "you must call propose" is one
/// more instruction competing with a system prompt it has already read.
const NUDGE: &str = "\
You have not proposed anything, so the reading list is still empty and none of \
this search has reached the user. Propose the papers worth reading now. If none \
of what you found is worth proposing, say so and name what you looked for and \
what was missing.";

pub(crate) struct Loop<'a> {
    pub llm: &'a Client,
    pub registry: &'a ToolRegistry,
    pub ctx: &'a RunCtx,
    pub cancel: CancellationToken,
    pub max_steps: u32,
}

impl Loop<'_> {
    pub(crate) async fn drive(&self, goal: &str, act: Act) -> (DoneReason, u32) {
        let tools: Vec<ToolDef> = self
            .registry
            .iter()
            .map(|t| ToolDef::new(t.name(), t.description(), t.schema()))
            .collect();

        let mut messages = vec![
            Message::system(system_prompt(act, self.max_steps)),
            Message::user(goal),
        ];
        let mut nudged = false;

        for step in 0..self.max_steps {
            if self.cancel.is_cancelled() {
                return (DoneReason::Cancelled, step);
            }

            // One reminder, late, for a run that is about to end empty-handed.
            if !nudged
                && self.ctx.proposed() == 0
                && step + PROPOSE_RESERVE >= self.max_steps
            {
                nudged = true;
                messages.push(Message::user(NUDGE));
            }

            let response = tokio::select! {
                biased;
                _ = self.cancel.cancelled() => return (DoneReason::Cancelled, step),
                r = self.llm.chat(messages.clone(), tools.clone(), ToolChoice::Auto) => r,
            };

            let message = match response {
                Ok(response) => response.choices.into_iter().next().map(|c| c.message),
                Err(e) => {
                    // Retries are already exhausted inside the client, so this
                    // is terminal for the run.
                    self.ctx
                        .emit(RunEvent::Failed {
                            message: e.to_string(),
                        })
                        .await;
                    return (DoneReason::Finished, step);
                }
            };

            let Some(message) = message else {
                self.ctx
                    .emit(RunEvent::Failed {
                        message: "model returned an empty choice".to_string(),
                    })
                    .await;
                return (DoneReason::Finished, step);
            };

            if let Some(text) = message.content.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                self.ctx
                    .emit(RunEvent::Thought {
                        text: text.to_string(),
                    })
                    .await;
            }

            // No tool calls means the model considers itself finished. Its final
            // prose has already gone out as a Thought.
            if message.tool_calls.is_empty() {
                // Smaller models routinely treat searching as the whole task and
                // answer in prose — a tidy summary of papers the user never
                // receives, because nothing was proposed. Give it exactly one
                // chance to convert that into tool calls.
                if !nudged && self.ctx.proposed() == 0 {
                    nudged = true;
                    messages.push(Message::assistant_calls(message.content, Vec::new()));
                    messages.push(Message::user(NUDGE));
                    continue;
                }
                return (DoneReason::Finished, step + 1);
            }

            let calls = message.tool_calls.clone();
            messages.push(Message::assistant_calls(message.content, calls.clone()));

            // Run this turn's calls concurrently — the model routinely fires
            // three searches at once and they are all network-bound.
            let results = futures::future::join_all(
                calls.iter().map(|call| self.invoke(call)),
            )
            .await;

            for (call, payload) in calls.iter().zip(results) {
                messages.push(Message::tool_result(&call.id, payload));
            }
        }

        (DoneReason::StepLimit, self.max_steps)
    }

    /// Execute one tool call and return the string that goes back to the model.
    ///
    /// Failures are reported to the model rather than raised: a bad argument or
    /// a flaky upstream should cost one turn, not the run.
    async fn invoke(&self, call: &os_llm::ToolCall) -> String {
        let name = call.function.name.clone();

        let args = match call.function.parse_args() {
            Ok(args) => args,
            Err(e) => {
                let message = format!("could not parse arguments as JSON: {e}");
                self.report(&call.id, &name, false, &message).await;
                return error_payload(&message);
            }
        };

        self.ctx
            .emit(RunEvent::ToolCall {
                id: call.id.clone(),
                name: name.clone(),
                args: args.clone(),
            })
            .await;

        let Some(tool) = self.registry.get(&name) else {
            let message = format!("no such tool: {name}");
            self.report(&call.id, &name, false, &message).await;
            return error_payload(&message);
        };

        // `propose` is exempt: re-proposing is already handled inside the tool,
        // which answers "duplicate" without emitting a second card.
        if name != "propose" && !self.ctx.first_time_calling(&name, &args).await {
            let message = "you already made this exact call; its result is earlier \
                           in this conversation. Use it, or do something different."
                .to_string();
            self.report(&call.id, &name, false, "repeat call, skipped").await;
            return error_payload(&message);
        }

        match tool.call(args, self.ctx).await {
            Ok(result) => {
                self.report(&call.id, &name, true, &result.summary).await;
                result.payload.to_string()
            }
            Err(e) => {
                let message = match e {
                    // Phrase argument errors as instructions — the model is the
                    // one that has to fix them.
                    ToolError::BadArgs(detail) => format!("invalid arguments: {detail}"),
                    other => other.to_string(),
                };
                tracing::warn!(tool = %name, error = %message, "tool call failed");
                self.report(&call.id, &name, false, &message).await;
                error_payload(&message)
            }
        }
    }

    async fn report(&self, id: &str, name: &str, ok: bool, summary: &str) {
        self.ctx
            .emit(RunEvent::ToolResult {
                id: id.to_string(),
                name: name.to_string(),
                ok,
                summary: summary.to_string(),
            })
            .await;
    }
}

fn error_payload(message: &str) -> String {
    serde_json::json!({ "error": message }).to_string()
}
