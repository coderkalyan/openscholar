import { For, Show, createMemo, onMount } from "solid-js";
import { openUrl } from "@tauri-apps/plugin-opener";

import {
  byline,
  doiLabel,
  paperUrl,
  venueLine,
  type Candidate,
} from "../api/agent";
import { inTauri } from "../api/window";
import { clusterColors, edgePairs, papers, type Paper } from "../data";
import {
  acceptedCount,
  agent,
  cancelActiveRun,
  clearVerdict,
  pendingCount,
  QUEUE_FILTERS,
  refreshAgentStatus,
  run,
  setUi,
  setVerdict,
  ui,
  visibleQueue,
} from "../ui";
import { ArrowRight, GraduationCap } from "./icons";

function QueueCard(props: { item: Candidate }) {
  const verdict = () => ui.queue[props.item.id];
  const paper = () => props.item.paper;
  const href = () => paperUrl(paper());

  return (
    <article class="os-queue-card" data-verdict={verdict()}>
      <h3 class="os-title">{paper().title}</h3>
      <p class="os-byline">
        {byline(paper())}
        <Show when={venueLine(paper())}>{(line) => <> · {line()}</>}</Show>
      </p>
      <p class="os-summary">{props.item.why}</p>
      <div class="os-agentline">
        <GraduationCap />
        <p class="os-agent-note">{props.item.agentNote}</p>
        <button
          class="os-discuss"
          disabled
          title="Thread is not implemented yet"
        >
          Discuss <ArrowRight />
        </button>
      </div>
      <Show when={props.item.tags.length}>
        <div class="os-tags">
          <For each={props.item.tags}>
            {(tag) => <span class="os-tag">{tag}</span>}
          </For>
        </div>
      </Show>
      <div class="os-queue-actions">
        <Show
          when={doiLabel(paper())}
          fallback={<span class="os-doi-none">no doi</span>}
        >
          {(label) => (
            <a
              class="os-doi"
              href={href() ?? "#"}
              onClick={(e) => {
                // Without this the webview navigates away from the app.
                e.preventDefault();
                const url = href();
                if (url && inTauri) void openUrl(url);
              }}
            >
              {label()}
            </a>
          )}
        </Show>
        <Show
          when={verdict()}
          fallback={
            <>
              <button
                class="os-btn os-btn-accept"
                onClick={() => setVerdict(props.item.id, "ok")}
              >
                Accept
              </button>
              <button
                class="os-btn-ghost"
                onClick={() => setVerdict(props.item.id, "no")}
              >
                Discard
              </button>
            </>
          }
        >
          <span class="os-verdict" data-verdict={verdict()}>
            {verdict() === "ok" ? "accepted" : "discarded"}
          </span>
          <button class="os-undo" onClick={() => clearVerdict(props.item.id)}>
            undo
          </button>
        </Show>
      </div>
    </article>
  );
}

/** What the agent is doing right now. Absent unless a run is in flight. */
function RunTrace() {
  // Newest first and bounded — this is a progress indicator, not a log viewer.
  const recent = createMemo(() => run.trace.slice(-6).reverse());

  return (
    <Show when={run.status === "running"}>
      <section class="os-trace">
        <header class="os-trace-head">
          <span class="os-trace-dot" />
          <span class="os-meta flex-1">
            working{run.model ? ` · ${run.model}` : ""}
          </span>
          <button class="os-undo" onClick={() => void cancelActiveRun()}>
            stop
          </button>
        </header>
        <For each={recent()}>
          {(line) => (
            <p
              class="os-trace-line"
              data-kind={line.kind}
              data-ok={line.ok === false ? "false" : undefined}
            >
              {line.text}
            </p>
          )}
        </For>
      </section>
    </Show>
  );
}

/** Stands in for the card list when there is nothing to show yet. */
function ReadingListEmpty() {
  return (
    <section class="os-blank">
      <Show
        when={agent.ready}
        fallback={
          <>
            <p class="os-blank-title">Agent unavailable</p>
            <p class="os-blank-body">
              {agent.detail ?? "The agent could not be started."}
            </p>
            <p class="os-blank-body">
              Set <code class="os-code">OPENROUTER_API_KEY</code> in the
              environment the app is launched from, then reopen it.
            </p>
          </>
        }
      >
        <Show
          when={run.status === "failed"}
          fallback={
            <Show
              when={run.status === "done"}
              fallback={
                <>
                  <p class="os-blank-title">Nothing fetched yet</p>
                  <p class="os-blank-body">
                    Describe what you are looking for in the composer below. The
                    agent searches the literature and files what it finds here,
                    with its reasoning attached.
                  </p>
                </>
              }
            >
              {/* The run did work and produced no cards. Whatever the agent
                  said last is the only account of why, so show it rather than
                  an empty list that reads as a crash. */}
              <p class="os-blank-title">Nothing proposed</p>
              <p class="os-blank-body">{run.message}</p>
              <Show when={run.summary}>
                {(summary) => (
                  <p class="os-blank-body os-blank-quote">{summary()}</p>
                )}
              </Show>
              {/* The whole trace, not the rolling tail: when the outcome is
                  nothing, what it tried is the entire story. Failed calls are
                  the ones that matter, so they keep their colour. */}
              <details class="os-details">
                <summary class="os-details-summary">
                  what it did · {run.trace.length} steps
                </summary>
                <div class="os-details-body">
                  <For each={run.trace}>
                    {(line) => (
                      <p
                        class="os-trace-line"
                        data-kind={line.kind}
                        data-ok={line.ok === false ? "false" : undefined}
                      >
                        {line.text}
                      </p>
                    )}
                  </For>
                </div>
              </details>
            </Show>
          }
        >
          <p class="os-blank-title">Run failed</p>
          <p class="os-blank-body">{run.message}</p>
        </Show>
      </Show>
    </section>
  );
}

function ReadingList() {
  onMount(() => void refreshAgentStatus());

  return (
    <section class="os-column">
      <header class="os-bar">
        <h2 class="os-bar-title">Reading list</h2>
        <For each={QUEUE_FILTERS}>
          {(f) => (
            <button
              class="os-chip"
              aria-pressed={f === ui.qFilter ? "true" : "false"}
              onClick={() => setUi("qFilter", f)}
            >
              {f}
            </button>
          )}
        </For>
        <span class="os-meta ml-auto">
          {pendingCount()} pending · {acceptedCount()} accepted
        </span>
      </header>

      <RunTrace />

      <Show when={run.candidates.length} fallback={<ReadingListEmpty />}>
        <For each={visibleQueue()}>{(item) => <QueueCard item={item} />}</For>
      </Show>

      {/* A failure with candidates already on screen still needs saying — the
          empty state is not there to say it. */}
      <Show when={run.candidates.length > 0 && run.message}>
        {(message) => (
          <p class="os-runnote" data-failed={run.status === "failed"}>
            {message()}
          </p>
        )}
      </Show>
    </section>
  );
}

function GraphNode(props: { paper: Paper; index: number }) {
  const selected = () => props.index === ui.sel;
  const ring = () =>
    selected()
      ? "0 0 0 5px rgba(220,60,30,0.28)"
      : props.paper.cited
        ? "0 0 0 2.5px #E8B33C"
        : "none";

  return (
    <button
      class="os-gnode"
      style={{
        "--gx": `${props.paper.x}%`,
        "--gy": `${props.paper.y}%`,
        "--gz": selected() ? 3 : 1,
        "--gd": `${(15 + props.paper.relevance * 23).toFixed(0)}px`,
        "--gfill": clusterColors[props.paper.cluster],
        "--gring": ring(),
      }}
      aria-selected={selected() ? "true" : "false"}
      onClick={() => setUi("sel", props.index)}
    >
      <span class="os-gnode-dot" />
      <span class="os-gnode-label">{props.paper.title.split(" — ")[0]}</span>
    </button>
  );
}

function SelectedPaper() {
  const paper = () => papers[ui.sel];
  const doi = () => `doi:10.1038/${10000 + ui.sel * 137}-${ui.sel + 3}`;

  return (
    <div class="os-selected">
      <div class="os-selected-head">
        <span class="os-meta flex-1 tracking-[0.18em]">Selected</span>
        <span class="os-relevance">{paper().relevance.toFixed(2)}</span>
        <span class="os-meta text-[8.5px]">rel. to draft</span>
      </div>
      <h3 class="os-title">{paper().title}</h3>
      <p class="os-byline">{paper().meta}</p>
      <p class="os-prose leading-[1.4]">{paper().note}</p>
      <div class="flex items-center gap-[6px]">
        <a class="os-doi" href="#">
          {doi()}
        </a>
        <button class="os-btn" disabled title="Thread is not implemented yet">
          Duel
        </button>
        <button class="os-btn" disabled title="Thread is not implemented yet">
          Fork ×3
        </button>
      </div>
    </div>
  );
}

export function Explore() {
  return (
    <div class="os-explore">
      <ReadingList />
      <section class="os-column">
        {/* Still the placeholder corpus. Laying real candidates out needs
            embeddings and a projection, which is its own slice. */}
        <header class="os-bar">
          <h2 class="os-bar-title flex-1">Relevance graph</h2>
          <span class="os-meta">placeholder</span>
        </header>
        <div class="os-graph">
          <div class="os-graph-grid" />
          <svg
            class="os-graph-edges"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
          >
            <For each={edgePairs}>
              {([a, b]) => {
                const hot = () => a === ui.sel || b === ui.sel;
                return (
                  <line
                    x1={papers[a].x}
                    y1={papers[a].y}
                    x2={papers[b].x}
                    y2={papers[b].y}
                    stroke="#14120F"
                    stroke-width={hot() ? 2.2 : 1}
                    stroke-opacity={hot() ? 0.95 : 0.28}
                    vector-effect="non-scaling-stroke"
                  />
                );
              }}
            </For>
          </svg>
          <For each={papers}>
            {(paper, i) => <GraphNode paper={paper} index={i()} />}
          </For>
        </div>
        <SelectedPaper />
      </section>
    </div>
  );
}
