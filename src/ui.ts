import { createStore, produce } from "solid-js/store";

import { queueItems, type Mode, type QueueItem } from "./data";

export type Verdict = "ok" | "no";
export type QueueFilter = "pending" | "accepted" | "discarded" | "all";
export type RunMode = "single" | "fork" | "duel";

/**
 * Ephemeral view state only. Anything that outlives a session — verdicts,
 * papers, todos — belongs in SQLite behind a Tauri command, not here.
 */
export interface UiState {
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

export const [ui, setUi] = createStore<UiState>({
  mode: "graph",
  qFilter: "pending",
  queue: {},
  sel: 2,
  run: "single",
  draft: "",
  maximized: false,
});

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

/* Derived reads. Plain functions, not memos — they are cheap and stay reactive
   because they read the store inside whatever effect calls them. */

/** Queue items surviving the active filter. */
export function visibleQueue(): QueueItem[] {
  return queueItems.filter((q) => {
    const v = ui.queue[q.id];
    switch (ui.qFilter) {
      case "all":
        return true;
      case "pending":
        return !v;
      case "accepted":
        return v === "ok";
      case "discarded":
        return v === "no";
    }
  });
}

export function pendingCount(): number {
  return queueItems.filter((q) => !ui.queue[q.id]).length;
}

export function acceptedCount(): number {
  return queueItems.filter((q) => ui.queue[q.id] === "ok").length;
}
