import { Channel, invoke } from "@tauri-apps/api/core";

import { inTauri } from "./window";

/* Mirrors of the Rust types in `crates/os-core`. Kept hand-written rather than
   generated: the surface is small, and the event protocol is the contract other
   clients will implement too, so it is worth reading as prose. */

export interface ExternalIds {
  doi: string | null;
  arxiv: string | null;
  s2: string | null;
  openalex: string | null;
  corpusId: number | null;
}

export interface Author {
  name: string;
  s2Id: string | null;
}

export interface PaperRef {
  ids: ExternalIds;
  title: string;
  authors: Author[];
  venue: string | null;
  year: number | null;
  abstractText: string | null;
  tldr: string | null;
  citationCount: number | null;
  referenceCount: number | null;
  openAccessPdf: string | null;
  url: string | null;
}

export interface Candidate {
  id: string;
  paper: PaperRef;
  /** Neutral one-liner: what the paper found. */
  why: string;
  /** The agent's take on why it matters for this goal. */
  agentNote: string;
  tags: string[];
  relevance: number;
}

export type DoneReason = "finished" | "stepLimit" | "cancelled";

/** Discriminated on `type`, matching serde's internal tagging. */
export type RunEvent =
  | { type: "started"; goal: string; act: string; model: string }
  | { type: "thought"; text: string }
  | { type: "toolCall"; id: string; name: string; args: unknown }
  | { type: "toolResult"; id: string; name: string; ok: boolean; summary: string }
  | ({ type: "candidate" } & Candidate)
  | { type: "done"; reason: DoneReason; steps: number; candidates: number }
  | { type: "failed"; message: string };

export interface Envelope {
  runId: string;
  /** Per-run, gap-free, from 0. A jump means events were dropped. */
  seq: number;
  event: RunEvent;
}

export type Act = "find" | "counter" | "outward";

export interface AgentStatus {
  ready: boolean;
  model: string | null;
  /** Why it is not ready — missing API key, most often. */
  detail: string | null;
}

const NOT_IN_TAURI: AgentStatus = {
  ready: false,
  model: null,
  detail: "The agent runs in the desktop app; this is a browser preview.",
};

export async function agentStatus(): Promise<AgentStatus> {
  if (!inTauri) return NOT_IN_TAURI;
  return invoke<AgentStatus>("agent_status");
}

/**
 * Start an exploration run. Resolves with the run id once the run is
 * registered; results arrive on `onEvent` until a terminal event.
 */
export async function startExplore(
  goal: string,
  act: Act,
  onEvent: (envelope: Envelope) => void,
): Promise<string> {
  if (!inTauri) throw new Error(NOT_IN_TAURI.detail ?? "The agent is unavailable");

  const channel = new Channel<Envelope>();
  channel.onmessage = onEvent;
  return invoke<string>("start_explore", { goal, act, onEvent: channel });
}

export async function cancelRun(runId: string): Promise<void> {
  if (inTauri) await invoke("cancel_run", { runId });
}

export function isTerminal(event: RunEvent): boolean {
  return event.type === "done" || event.type === "failed";
}

/** "Ólafsdóttir, Bush, Barry" — three names, then et al. */
export function byline(paper: PaperRef): string {
  const names = paper.authors.map((a) => a.name);
  if (names.length === 0) return "Unknown authors";
  if (names.length <= 3) return names.join(", ");
  return `${names.slice(0, 3).join(", ")}, et al.`;
}

/** "Nature Neuroscience · 2018", skipping whichever half is missing. */
export function venueLine(paper: PaperRef): string {
  return [paper.venue, paper.year?.toString()].filter(Boolean).join(" · ");
}

export function doiLabel(paper: PaperRef): string | null {
  if (paper.ids.doi) return `doi:${paper.ids.doi}`;
  if (paper.ids.arxiv) return `arXiv:${paper.ids.arxiv}`;
  return null;
}

export function paperUrl(paper: PaperRef): string | null {
  if (paper.openAccessPdf) return paper.openAccessPdf;
  if (paper.ids.doi) return `https://doi.org/${paper.ids.doi}`;
  return paper.url;
}
