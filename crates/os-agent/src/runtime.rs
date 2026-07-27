//! The seam between the agent and whatever is driving it.
//!
//! `Runtime` knows nothing about Tauri, HTTP, or terminals. It owns runs and
//! publishes their events; a desktop shell, a CLI, and eventually a phone all
//! attach to it the same way. Anything a client needs — replay for late joiners,
//! cancellation, per-run isolation — lives here rather than in the adapter, so
//! adding a transport does not mean reimplementing it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use os_core::{Envelope, RunEvent, RunId, StartRun};
use os_llm::Client;
use os_tools::{EventSink, RunCtx, ToolRegistry};
use tokio::sync::{broadcast, Mutex};
use tokio_util::sync::CancellationToken;

use crate::exec::Loop;

/// Buffer depth for live subscribers. A slow client that overruns it gets a
/// `Lagged` error and can recover with `replay`, which is why history is kept.
const BROADCAST_CAPACITY: usize = 256;

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub max_steps: u32,
    /// Where to write run transcripts. `None` disables tracing entirely.
    pub trace_dir: Option<PathBuf>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            // Enough for a handful of searches, some detail reads, and six or
            // seven proposals.
            max_steps: 14,
            trace_dir: std::env::var_os("OPENSCHOLAR_TRACE_DIR").map(PathBuf::from),
        }
    }
}

/// Builds a fresh `ToolRegistry` per run. Tools carry run-scoped state — the
/// propose tool's dedup set, most obviously — so one shared registry would leak
/// state between runs.
pub type ToolFactory = Arc<dyn Fn() -> ToolRegistry + Send + Sync>;

pub struct Runtime {
    llm: Client,
    tool_factory: ToolFactory,
    runs: Mutex<HashMap<RunId, Arc<RunState>>>,
    config: RuntimeConfig,
}

impl Runtime {
    pub fn new(llm: Client, tool_factory: ToolFactory, config: RuntimeConfig) -> Arc<Self> {
        Arc::new(Self {
            llm,
            tool_factory,
            runs: Mutex::new(HashMap::new()),
            config,
        })
    }

    pub fn model(&self) -> &str {
        self.llm.model()
    }

    /// Start a run and return immediately. Events arrive through `attach`.
    pub async fn start(self: &Arc<Self>, request: StartRun) -> RunId {
        let run_id = RunId::new();
        let state = Arc::new(RunState::new());
        self.runs.lock().await.insert(run_id, state.clone());

        let runtime = self.clone();
        tokio::spawn(async move {
            runtime.execute(run_id, state, request).await;
        });

        run_id
    }

    /// Subscribe to a run, catching up first.
    ///
    /// Returns everything from `from_seq` onward plus a live receiver. The
    /// snapshot and the subscription are taken under one lock, so the boundary
    /// between them is exact — no gap, no duplicate. Pass `from_seq: 0` to get
    /// the run from the beginning.
    pub async fn attach(
        &self,
        run_id: RunId,
        from_seq: u64,
    ) -> Option<(Vec<Envelope>, broadcast::Receiver<Envelope>)> {
        let state = self.runs.lock().await.get(&run_id).cloned()?;
        let history = state.log.lock().await;
        let backlog = history
            .events
            .iter()
            .filter(|e| e.seq >= from_seq)
            .cloned()
            .collect();
        Some((backlog, state.tx.subscribe()))
    }

    pub async fn replay(&self, run_id: RunId, from_seq: u64) -> Vec<Envelope> {
        let Some(state) = self.runs.lock().await.get(&run_id).cloned() else {
            return Vec::new();
        };
        let history = state.log.lock().await;
        history
            .events
            .iter()
            .filter(|e| e.seq >= from_seq)
            .cloned()
            .collect()
    }

    /// Ask a run to stop. It ends at the next step boundary, keeping whatever it
    /// has already proposed.
    pub async fn cancel(&self, run_id: RunId) {
        if let Some(state) = self.runs.lock().await.get(&run_id) {
            state.cancel.cancel();
        }
    }

    /// Drop a finished run's history. Until runs are persisted this is the only
    /// thing keeping memory bounded, so a long-lived client should call it once
    /// it has consumed the run.
    pub async fn forget(&self, run_id: RunId) {
        self.runs.lock().await.remove(&run_id);
    }

    fn recorder_for(&self, run_id: RunId) -> Option<Arc<dyn os_llm::Recorder>> {
        let dir = self.config.trace_dir.as_ref()?;
        match crate::trace::FileRecorder::new(dir, run_id, self.llm.model()) {
            Ok(recorder) => {
                tracing::info!(dir = %recorder.dir().display(), "writing run transcript");
                Some(Arc::new(recorder))
            }
            Err(e) => {
                tracing::warn!(dir = %dir.display(), error = %e, "could not open trace directory");
                None
            }
        }
    }

    async fn execute(&self, run_id: RunId, state: Arc<RunState>, request: StartRun) {
        let sink: Arc<dyn EventSink> = Arc::new(BusSink {
            run_id,
            state: state.clone(),
        });
        let ctx = RunCtx::new(run_id, &request.goal, sink.clone());
        let max_steps = request.max_steps.unwrap_or(self.config.max_steps);

        sink.emit(RunEvent::Started {
            goal: request.goal.clone(),
            act: request.act.as_str().to_string(),
            model: self.llm.model().to_string(),
        })
        .await;

        // A transcript is a development aid; failing to open one must not take
        // the run down with it.
        let llm = match self.recorder_for(run_id) {
            Some(recorder) => self.llm.with_recorder(recorder),
            None => self.llm.clone(),
        };

        let registry = (self.tool_factory)();
        let (reason, steps) = Loop {
            llm: &llm,
            registry: &registry,
            ctx: &ctx,
            cancel: state.cancel.clone(),
            max_steps,
        }
        .drive(&request.goal, request.act)
        .await;

        let candidates = state.log.lock().await.candidates;
        sink.emit(RunEvent::Done {
            reason,
            steps,
            candidates,
        })
        .await;
    }
}

struct RunState {
    tx: broadcast::Sender<Envelope>,
    log: Mutex<Log>,
    cancel: CancellationToken,
}

impl RunState {
    fn new() -> Self {
        let (tx, _) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            tx,
            log: Mutex::new(Log::default()),
            cancel: CancellationToken::new(),
        }
    }
}

#[derive(Default)]
struct Log {
    events: Vec<Envelope>,
    next_seq: u64,
    candidates: u32,
}

/// Numbers events and fans them out. Holding the log lock across the broadcast
/// send is what guarantees subscribers see them in seq order.
struct BusSink {
    run_id: RunId,
    state: Arc<RunState>,
}

#[async_trait]
impl EventSink for BusSink {
    async fn emit(&self, event: RunEvent) {
        let mut log = self.state.log.lock().await;

        if matches!(event, RunEvent::Candidate(_)) {
            log.candidates += 1;
        }

        let envelope = Envelope {
            run_id: self.run_id,
            seq: log.next_seq,
            event,
        };
        log.next_seq += 1;
        log.events.push(envelope.clone());

        // An error here only means nobody is listening yet, which is normal:
        // history has the event and `attach` will hand it over.
        let _ = self.state.tx.send(envelope);
    }
}
