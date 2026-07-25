import type { Mode } from "./data";

export type Verdict = "ok" | "no";
export type QueueFilter = "pending" | "accepted" | "discarded" | "all";
export type RunMode = "single" | "fork" | "duel";

export interface AppState {
  mode: Mode;
  qFilter: QueueFilter;
  /** Verdicts keyed by queue item id; absent means still pending. */
  queue: Record<string, Verdict>;
  /** Index into `papers` of the node selected in the relevance graph. */
  sel: number;
  run: RunMode;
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

const state: AppState = {
  mode: "graph",
  qFilter: "pending",
  queue: {},
  sel: 2,
  run: "single",
  draft: "",
  maximized: false,
};

type Listener = () => void;
const listeners: Listener[] = [];

export function getState(): Readonly<AppState> {
  return state;
}

export function subscribe(fn: Listener): void {
  listeners.push(fn);
}

export function setState(patch: Partial<AppState>): void {
  Object.assign(state, patch);
  listeners.forEach((fn) => fn());
}

/** Updates the draft without re-rendering — the input is the source of truth. */
export function setDraft(value: string): void {
  state.draft = value;
}

export function setVerdict(id: string, verdict: Verdict): void {
  setState({ queue: { ...state.queue, [id]: verdict } });
}

export function clearVerdict(id: string): void {
  const queue = { ...state.queue };
  delete queue[id];
  setState({ queue });
}
