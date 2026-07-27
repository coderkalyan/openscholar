use serde::{Deserialize, Serialize};

use crate::paper::Candidate;
use crate::run::RunId;

/// A `RunEvent` addressed and sequenced for the wire.
///
/// `seq` is per-run and gap-free, starting at 0. A client that reconnects sends
/// the last seq it saw and gets exactly what it missed — the mechanism that lets
/// a second device join a run already in flight.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub run_id: RunId,
    pub seq: u64,
    pub event: RunEvent,
}

/// The model's id for a tool call, echoed back so a client can pair a
/// `ToolResult` with the `ToolCall` that produced it.
pub type ToolCallId = String;

/// Everything a client learns about a run.
///
/// Events are append-only and carry no back-references beyond `ToolCallId`, so a
/// client that joins late can replay history and arrive at the same state as one
/// that watched live. That property is what lets a phone attach to a run the
/// desktop started.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RunEvent {
    Started {
        goal: String,
        act: String,
        model: String,
    },
    /// Assistant prose emitted alongside or instead of tool calls.
    Thought {
        text: String,
    },
    ToolCall {
        id: ToolCallId,
        name: String,
        args: serde_json::Value,
    },
    ToolResult {
        id: ToolCallId,
        name: String,
        ok: bool,
        /// Human-readable one-liner. The full payload goes back to the model,
        /// not to the client — clients do not need it and it is often large.
        summary: String,
    },
    /// A paper the agent is proposing for the reading list.
    ///
    /// Boxed because a `Candidate` carries a full abstract and dwarfs every
    /// other variant; every event would otherwise pay for the largest one.
    /// `serde` sees through the box, so the wire format is unaffected.
    Candidate(Box<Candidate>),
    Done {
        reason: DoneReason,
        steps: u32,
        candidates: u32,
    },
    Failed {
        message: String,
    },
}

impl RunEvent {
    /// Whether this event ends the run. Clients use it to close subscriptions.
    pub fn is_terminal(&self) -> bool {
        matches!(self, RunEvent::Done { .. } | RunEvent::Failed { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DoneReason {
    /// The model stopped asking for tools.
    Finished,
    /// Hit the step ceiling with work still outstanding.
    StepLimit,
    Cancelled,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper::{Author, Candidate, ExternalIds, PaperRef};
    use serde_json::json;

    /// The wire format is a contract with clients written in other languages —
    /// `src/api/agent.ts` today, a mobile client later — and none of them will
    /// fail to compile if a `#[serde]` attribute changes underneath them. These
    /// assertions are the only thing that notices.
    #[test]
    fn events_serialize_to_the_documented_shape() {
        let started = RunEvent::Started {
            goal: "replay".into(),
            act: "find".into(),
            model: "openai/gpt-5.6-terra".into(),
        };
        assert_eq!(
            serde_json::to_value(&started).unwrap(),
            json!({"type": "started", "goal": "replay", "act": "find", "model": "openai/gpt-5.6-terra"})
        );

        let result = RunEvent::ToolResult {
            id: "call_1".into(),
            name: "search_papers".into(),
            ok: false,
            summary: "no results".into(),
        };
        assert_eq!(
            serde_json::to_value(&result).unwrap(),
            json!({"type": "toolResult", "id": "call_1", "name": "search_papers", "ok": false, "summary": "no results"})
        );

        let done = RunEvent::Done {
            reason: DoneReason::StepLimit,
            steps: 14,
            candidates: 6,
        };
        assert_eq!(
            serde_json::to_value(&done).unwrap(),
            json!({"type": "done", "reason": "stepLimit", "steps": 14, "candidates": 6})
        );
    }

    /// The newtype variant flattens into the tagged object rather than nesting,
    /// which is what lets the frontend spread it into a `Candidate`.
    #[test]
    fn candidate_flattens_into_the_tagged_object() {
        let candidate = Candidate {
            id: "doi:10.1038/nn.4650".into(),
            paper: PaperRef {
                ids: ExternalIds {
                    doi: Some("10.1038/nn.4650".into()),
                    ..Default::default()
                },
                title: "The hippocampus as a predictive map".into(),
                authors: vec![Author {
                    name: "Kimberly Stachenfeld".into(),
                    s2_id: None,
                }],
                ..Default::default()
            },
            why: "Place fields are predictive.".into(),
            agent_note: "Carries the SR half on its own.".into(),
            tags: vec!["q-bio.NC".into()],
            relevance: 0.93,
        };

        let value = serde_json::to_value(RunEvent::Candidate(Box::new(candidate))).unwrap();
        assert_eq!(value["type"], "candidate");
        assert_eq!(value["id"], "doi:10.1038/nn.4650");
        // camelCase, and the paper is nested one level under `paper`.
        assert_eq!(value["agentNote"], "Carries the SR half on its own.");
        assert_eq!(value["paper"]["ids"]["doi"], "10.1038/nn.4650");
        assert_eq!(value["paper"]["authors"][0]["name"], "Kimberly Stachenfeld");
        assert!(value["paper"].get("abstractText").is_some());
    }

    #[test]
    fn envelope_carries_run_id_and_seq_in_camel_case() {
        let envelope = Envelope {
            run_id: crate::RunId::new(),
            seq: 7,
            event: RunEvent::Thought { text: "hm".into() },
        };
        let value = serde_json::to_value(&envelope).unwrap();
        assert!(value["runId"].is_string());
        assert_eq!(value["seq"], 7);
        assert_eq!(value["event"], json!({"type": "thought", "text": "hm"}));
    }
}
