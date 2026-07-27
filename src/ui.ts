import { createStore, produce } from "solid-js/store";

import {
  agentStatus,
  cancelRun,
  startExplore,
  type Act,
  type AgentStatus,
  type Candidate,
  type DoneReason,
  type Envelope,
} from "./api/agent";
import { COMPOSER, type ComposerAct, type ComposerSpec, type Mode } from "./data";

export type Verdict = "ok" | "no";
export type QueueFilter = "pending" | "accepted" | "discarded" | "all";

/**
 * Ephemeral view state only. Anything that outlives a session — verdicts,
 * papers, todos — belongs in SQLite behind a Tauri command, not here.
 */
export interface UiState {
  mode: Mode;
  qFilter: QueueFilter;
  /** Verdicts keyed by candidate id; absent means still pending. */
  queue: Record<string, Verdict>;
  /** Index into `papers` of the node selected in the relevance graph. */
  sel: number;
  /** Selected dispatch act per tab; absent means the tab's first act. */
  acts: Partial<Record<Mode, string>>;
  draft: string;
  /** Mirrors the OS window state so the titlebar can show the right glyph. */
  maximized: boolean;
}

export const QUEUE_FILTERS: QueueFilter[] = [
  "pending",
  "accepted",
  "discarded",
  "all",
];

export const [ui, setUi] = createStore<UiState>({
  mode: "graph",
  qFilter: "pending",
  queue: {},
  sel: 2,
  acts: {},
  draft: "",
  maximized: false,
});

export function setAct(key: string): void {
  setUi("acts", ui.mode, key);
}

export function setVerdict(id: string, verdict: Verdict): void {
  setUi("queue", id, verdict);
}

export function clearVerdict(id: string): void {
  setUi(
    "queue",
    produce((queue) => {
      delete queue[id];
    }),
  );
}

/* ── The live run ──────────────────────────────────────────────────────────
   One run at a time, for now. The runtime supports several; the Explore tab
   has nowhere to show them yet. */

export type RunStatus = "idle" | "running" | "done" | "failed";

/** One line of the visible trace: what the agent thought or did. */
export interface TraceLine {
  key: number;
  kind: "thought" | "call" | "result";
  text: string;
  ok?: boolean;
}

export interface RunState {
  runId: string | null;
  status: RunStatus;
  goal: string;
  model: string | null;
  candidates: Candidate[];
  trace: TraceLine[];
  /**
   * The agent's last piece of prose. Kept separately from the trace because the
   * trace is transient scaffolding, and this outlives the run — when a run ends
   * with nothing proposed, it is the only account of what happened.
   */
  summary: string | null;
  /** Terminal message: why it failed, or how it finished. */
  message: string | null;
  /** Highest seq applied. A gap means the frontend fell behind. */
  lastSeq: number;
}

export const [run, setRun] = createStore<RunState>({
  runId: null,
  status: "idle",
  goal: "",
  model: null,
  candidates: [],
  trace: [],
  summary: null,
  message: null,
  lastSeq: -1,
});

export const [agent, setAgent] = createStore<AgentStatus>({
  ready: false,
  model: null,
  detail: null,
});

export async function refreshAgentStatus(): Promise<void> {
  setAgent(await agentStatus());
}

/** Dispatch the composer. Clears the previous run's results. */
export async function dispatchRun(goal: string, act: Act): Promise<void> {
  if (!goal.trim() || run.status === "running") return;

  setRun({
    runId: null,
    status: "running",
    goal,
    model: null,
    candidates: [],
    trace: [],
    summary: null,
    message: null,
    lastSeq: -1,
  });
  // Store writes merge, so assigning {} would leave the old verdicts in place.
  setUi(
    "queue",
    produce((queue) => {
      for (const id of Object.keys(queue)) delete queue[id];
    }),
  );

  try {
    const runId = await startExplore(goal, act, applyEvent);
    setRun("runId", runId);
  } catch (e) {
    setRun({ status: "failed", message: String(e) });
  }
}

export async function cancelActiveRun(): Promise<void> {
  if (run.runId && run.status === "running") await cancelRun(run.runId);
}

function trace(kind: TraceLine["kind"], text: string, ok?: boolean): void {
  setRun(
    "trace",
    produce((lines: TraceLine[]) => {
      lines.push({ key: lines.length, kind, text, ok });
    }),
  );
}

function applyEvent(envelope: Envelope): void {
  // Sequence numbers exist so a client can notice it missed something. The
  // desktop app cannot recover here — it has no second channel to refill from —
  // but saying so beats silently rendering a partial list as complete.
  if (envelope.seq > run.lastSeq + 1 && run.lastSeq >= 0) {
    trace("result", `${envelope.seq - run.lastSeq - 1} events dropped`, false);
  }
  setRun("lastSeq", envelope.seq);

  const event = envelope.event;
  switch (event.type) {
    case "started":
      setRun("model", event.model);
      break;

    case "thought":
      trace("thought", event.text);
      setRun("summary", event.text);
      break;

    case "toolCall":
      trace("call", describeCall(event.name, event.args));
      break;

    case "toolResult":
      trace("result", event.summary, event.ok);
      break;

    case "candidate": {
      const { type: _type, ...candidate } = event;
      setRun(
        "candidates",
        produce((candidates: Candidate[]) => {
          candidates.push(candidate);
        }),
      );
      break;
    }

    case "done":
      setRun({
        status: "done",
        message: doneMessage(event.reason, event.steps, event.candidates),
      });
      break;

    case "failed":
      setRun({ status: "failed", message: event.message });
      break;
  }
}

function doneMessage(
  reason: DoneReason,
  steps: number,
  candidates: number,
): string | null {
  if (reason === "cancelled") return "Cancelled.";
  if (reason === "stepLimit") {
    return `Stopped at the step limit after ${steps} steps` +
      (candidates === 0 ? ", with nothing proposed." : ".");
  }
  // A clean finish that produced nothing is a result too, and saying so beats
  // an empty list that looks like a bug.
  return candidates === 0 ? "Finished without proposing anything." : null;
}

/** "search_papers · replay prioritized" — the argument that identifies the call. */
function describeCall(name: string, args: unknown): string {
  const record = (args ?? {}) as Record<string, unknown>;
  const subject = record.query ?? record.id ?? record.goal;
  return typeof subject === "string" ? `${name} · ${subject}` : name;
}

/* ── Derived reads ─────────────────────────────────────────────────────────
   Plain functions, not memos — they are cheap and stay reactive because they
   read the store inside whatever effect calls them. */

/** Candidates surviving the active filter, best first. */
export function visibleQueue(): Candidate[] {
  return run.candidates
    .filter((c) => {
      const verdict = ui.queue[c.id];
      switch (ui.qFilter) {
        case "all":
          return true;
        case "pending":
          return !verdict;
        case "accepted":
          return verdict === "ok";
        case "discarded":
          return verdict === "no";
      }
    })
    .slice()
    .sort((a, b) => b.relevance - a.relevance);
}

export function pendingCount(): number {
  return run.candidates.filter((c) => !ui.queue[c.id]).length;
}

export function acceptedCount(): number {
  return run.candidates.filter((c) => ui.queue[c.id] === "ok").length;
}

/** The composer spec for the active tab, plus the act currently selected on it. */
export function composer(): { spec: ComposerSpec; act: ComposerAct } {
  const spec = COMPOSER[ui.mode];
  const key = ui.acts[ui.mode];
  return {
    spec,
    act: spec.acts.find((a) => a.key === key) ?? spec.acts[0],
  };
}
