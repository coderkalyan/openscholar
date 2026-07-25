import { For, Show } from "solid-js";

import {
  clusterColors,
  edgePairs,
  papers,
  type Paper,
  type QueueItem,
} from "../data";
import {
  acceptedCount,
  clearVerdict,
  pendingCount,
  QUEUE_FILTERS,
  setUi,
  setVerdict,
  ui,
  visibleQueue,
} from "../ui";
import { ArrowRight, GraduationCap } from "./icons";

function QueueCard(props: { item: QueueItem }) {
  const verdict = () => ui.queue[props.item.id];

  return (
    <article class="os-queue-card" data-verdict={verdict()}>
      <h3 class="os-title">{props.item.title}</h3>
      <p class="os-byline">
        {props.item.authors} · {props.item.venue}
      </p>
      <p class="os-summary">{props.item.why}</p>
      <div class="os-agentline">
        <GraduationCap />
        <p class="os-agent-note">{props.item.agent}</p>
        <button
          class="os-discuss"
          disabled
          title="Thread is not implemented yet"
        >
          Discuss <ArrowRight />
        </button>
      </div>
      <div class="os-queue-actions">
        <a class="os-doi" href="#">
          {props.item.doi}
        </a>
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

function ReadingList() {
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
      <For each={visibleQueue()}>{(item) => <QueueCard item={item} />}</For>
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
        <header class="os-bar">
          <h2 class="os-bar-title flex-1">Relevance graph</h2>
          <span class="os-meta">248 items</span>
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
