//! Tauri adapter over `os_agent::Runtime`.
//!
//! The whole job of this module is translation: turn an `invoke` into a run, and
//! forward that run's event stream into an IPC channel. It holds no agent logic,
//! and deliberately no state beyond the runtime handle — anything a second
//! client would also need (replay, cancellation, sequencing) lives in the
//! runtime so a future HTTP adapter gets it for free.

use std::sync::Arc;

use os_agent::{Runtime, RuntimeConfig};
use os_core::{Act, Envelope, RunId, StartRun};
use os_llm::Config;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;
use tokio::sync::Mutex;

/// Built on first use rather than at startup, so the app still launches when no
/// API key is configured and can report that as a status instead of a crash.
#[derive(Default)]
pub struct AgentState {
    runtime: Mutex<Option<Arc<Runtime>>>,
}

impl AgentState {
    async fn runtime(&self) -> Result<Arc<Runtime>, String> {
        let mut slot = self.runtime.lock().await;
        if let Some(runtime) = slot.as_ref() {
            return Ok(runtime.clone());
        }

        let config = Config::from_env().map_err(|e| e.to_string())?;
        let runtime = os_agent::build(config, RuntimeConfig::default())
            .map_err(|e| format!("could not start the agent: {e}"))?;
        *slot = Some(runtime.clone());
        Ok(runtime)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    /// False when there is no OpenRouter key; the composer disables itself.
    pub ready: bool,
    pub model: Option<String>,
    pub detail: Option<String>,
}

#[tauri::command]
pub async fn agent_status(state: State<'_, AgentState>) -> Result<AgentStatus, String> {
    match state.runtime().await {
        Ok(runtime) => Ok(AgentStatus {
            ready: true,
            model: Some(runtime.model().to_string()),
            detail: None,
        }),
        Err(detail) => Ok(AgentStatus {
            ready: false,
            model: None,
            detail: Some(detail),
        }),
    }
}

/// Start a run and stream its events into `on_event`.
///
/// Returns as soon as the run is registered; the events arrive on the channel.
#[tauri::command]
pub async fn start_explore(
    state: State<'_, AgentState>,
    goal: String,
    act: Act,
    on_event: Channel<Envelope>,
) -> Result<RunId, String> {
    let runtime = state.runtime().await?;

    let run_id = runtime
        .start(StartRun {
            goal,
            act,
            max_steps: None,
        })
        .await;

    // Attach from seq 0 before anything can be missed. `attach` hands back the
    // backlog and a live receiver taken under one lock, so the join is exact
    // even though the run is already executing.
    let (backlog, mut live) = runtime
        .attach(run_id, 0)
        .await
        .ok_or_else(|| format!("run {run_id} disappeared before it could be attached to"))?;

    let forwarder = runtime.clone();
    tokio::spawn(async move {
        for envelope in backlog {
            let terminal = envelope.event.is_terminal();
            if on_event.send(envelope).is_err() {
                // The webview went away — reloaded, or the window closed.
                break;
            }
            if terminal {
                forwarder.forget(run_id).await;
                return;
            }
        }

        loop {
            match live.recv().await {
                Ok(envelope) => {
                    let terminal = envelope.event.is_terminal();
                    if on_event.send(envelope).is_err() {
                        break;
                    }
                    if terminal {
                        break;
                    }
                }
                // The frontend is behind. It has the seq numbers, so it can tell
                // a gap happened; nothing here can un-drop the events.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(%run_id, skipped, "frontend fell behind the event stream");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }

        // Until runs are persisted, this is what bounds memory.
        forwarder.forget(run_id).await;
    });

    Ok(run_id)
}

#[tauri::command]
pub async fn cancel_run(state: State<'_, AgentState>, run_id: RunId) -> Result<(), String> {
    state.runtime().await?.cancel(run_id).await;
    Ok(())
}
