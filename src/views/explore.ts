import {
  clusterColors,
  edgePairs,
  papers,
  queueItems,
  type QueueItem,
} from "../data";
import { html, raw } from "../html";
import { getState, QUEUE_FILTERS, type AppState } from "../state";

/** Queue items surviving the active filter. */
function visibleQueue(state: AppState | Readonly<AppState>): QueueItem[] {
  return queueItems.filter((q) => {
    const v = state.queue[q.id];
    switch (state.qFilter) {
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
  const { queue } = getState();
  return queueItems.filter((q) => !queue[q.id]).length;
}

function queueMeta(): string {
  const { queue } = getState();
  const accepted = queueItems.filter((q) => queue[q.id] === "ok").length;
  return `${pendingCount()} pending · ${accepted} accepted`;
}

function queueCard(item: QueueItem): string {
  const verdict = getState().queue[item.id];
  const settled = Boolean(verdict);

  return html`
    <article class="os-queue-card" data-verdict="${verdict ?? ""}">
      <h3 class="os-title">${item.title}</h3>
      <p class="os-byline">${item.authors} · ${item.venue}</p>
      <p class="os-prose mt-[2px]">${item.why}</p>
      <div class="os-queue-actions">
        <a class="os-doi" href="#">${item.doi}</a>
        ${settled
          ? raw(html`
              <span class="os-verdict" data-verdict="${verdict}">
                ${verdict === "ok" ? "accepted" : "discarded"}
              </span>
              <button class="os-undo" data-action="undo" data-id="${item.id}">
                undo
              </button>
            `)
          : raw(html`
              <button
                class="os-btn os-btn-accept"
                data-action="accept"
                data-id="${item.id}"
              >
                Accept
              </button>
              <button
                class="os-btn-ghost"
                data-action="discard"
                data-id="${item.id}"
              >
                Discard
              </button>
            `)}
      </div>
    </article>
  `;
}

function readingList(): string {
  const { qFilter } = getState();

  return html`
    <section class="os-column">
      <header class="os-bar">
        <h2 class="os-bar-title">Reading list</h2>
        ${QUEUE_FILTERS.map(
          (f) => raw(html`
            <button
              class="os-chip"
              data-action="filter"
              data-value="${f}"
              aria-pressed="${String(f === qFilter)}"
            >
              ${f}
            </button>
          `),
        )}
        <span class="os-meta ml-auto">${queueMeta()}</span>
      </header>
      ${visibleQueue(getState()).map((item) => raw(queueCard(item)))}
    </section>
  `;
}

function graphEdges(sel: number): string {
  return edgePairs.map(([a, b]) => {
    const hot = a === sel || b === sel;
    return html`
      <line
        x1="${papers[a].x}"
        y1="${papers[a].y}"
        x2="${papers[b].x}"
        y2="${papers[b].y}"
        stroke="#14120F"
        stroke-width="${hot ? 2.2 : 1}"
        stroke-opacity="${hot ? 0.95 : 0.28}"
        vector-effect="non-scaling-stroke"
      />
    `;
  }).join("");
}

function graphNodes(sel: number): string {
  return papers.map((p, i) => {
    const selected = i === sel;
    const ring = selected
      ? "0 0 0 5px rgba(220,60,30,0.28)"
      : p.cited
        ? "0 0 0 2.5px #E8B33C"
        : "none";
    const vars = [
      `--gx:${p.x}%`,
      `--gy:${p.y}%`,
      `--gz:${selected ? 3 : 1}`,
      `--gd:${(15 + p.relevance * 23).toFixed(0)}px`,
      `--gfill:${clusterColors[p.cluster]}`,
      `--gring:${ring}`,
    ].join(";");

    return html`
      <button
        class="os-gnode"
        style="${vars}"
        data-action="select"
        data-index="${i}"
        aria-selected="${String(selected)}"
      >
        <span class="os-gnode-dot"></span>
        <span class="os-gnode-label">${p.title.split(" — ")[0]}</span>
      </button>
    `;
  }).join("");
}

function selectedPaper(sel: number): string {
  const p = papers[sel];
  const doi = `doi:10.1038/${10000 + sel * 137}-${sel + 3}`;

  return html`
    <div class="os-selected">
      <div class="os-selected-head">
        <span class="os-meta flex-1 tracking-[0.18em]">Selected</span>
        <span class="os-relevance">${p.relevance.toFixed(2)}</span>
        <span class="os-meta text-[8.5px]">rel. to draft</span>
      </div>
      <h3 class="os-title">${p.title}</h3>
      <p class="os-byline">${p.meta}</p>
      <p class="os-prose leading-[1.4]">${p.note}</p>
      <div class="flex items-center gap-[6px]">
        <a class="os-doi" href="#">${doi}</a>
        <button class="os-btn" disabled title="Thread is not implemented yet">
          Duel
        </button>
        <button class="os-btn" disabled title="Thread is not implemented yet">
          Fork ×3
        </button>
      </div>
    </div>
  `;
}

export function renderExplore(): string {
  const { sel } = getState();

  return html`
    <div class="os-explore">
      ${raw(readingList())}
      <section class="os-column">
        <header class="os-bar">
          <h2 class="os-bar-title flex-1">Relevance graph</h2>
          <span class="os-meta">248 items</span>
        </header>
        <div class="os-graph">
          <div class="os-graph-grid"></div>
          <svg
            class="os-graph-edges"
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
          >
            ${raw(graphEdges(sel))}
          </svg>
          ${raw(graphNodes(sel))}
        </div>
        ${raw(selectedPaper(sel))}
      </section>
    </div>
  `;
}
