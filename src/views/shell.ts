import { NAV_MODES, RUN_MODES, SLASH_COMMANDS } from "../data";
import { html, raw } from "../html";
import { getState, type RunMode } from "../state";
import type { ResizeEdge } from "../window";
import { pendingCount, renderExplore } from "./explore";

const PLACEHOLDERS: Record<RunMode, string> = {
  single: "ask, argue, or capture a thought…",
  fork: "a question worth three agents…",
  duel: "a claim you want attacked…",
};

const DISPATCH_NOTES: Record<RunMode, string> = {
  single: "one agent, inline",
  fork: "grows a branch set in the thread",
  duel: "grows a duel in the thread",
};

const RUN_LABELS: Record<RunMode, string> = {
  single: "Run",
  fork: "Fork",
  duel: "Duel",
};

/** Edges that drive manual resizing, since the window is undecorated. */
const RESIZE_EDGES: ResizeEdge[] = [
  "North",
  "NorthEast",
  "East",
  "SouthEast",
  "South",
  "SouthWest",
  "West",
  "NorthWest",
];

function resizeEdges(): string {
  return RESIZE_EDGES.map(
    (edge) => html`
      <div class="os-resize os-resize-${edge.toLowerCase()}" data-resize="${edge}"></div>
    `,
  ).join("");
}

function topbar(): string {
  const { maximized } = getState();

  return html`
    <header class="os-topbar" data-tauri-drag-region>
      <div class="os-brand" data-tauri-drag-region>OpenScholar</div>
      <div class="flex-1" data-tauri-drag-region></div>
      <div class="os-status-pill">
        <span class="os-status-dot"></span>
        <span class="text-[9px] tracking-[0.14em] uppercase">
          2 agents running
        </span>
      </div>
      <div class="os-wincontrols">
        <button class="os-winbtn" data-action="minimize" title="Minimize">
          –
        </button>
        <button
          class="os-winbtn"
          data-action="maximize"
          title="${maximized ? "Restore" : "Maximize"}"
        >
          ${maximized ? "❐" : "□"}
        </button>
        <button
          class="os-winbtn os-winbtn-close"
          data-action="close"
          title="Close"
        >
          ✕
        </button>
      </div>
    </header>
  `;
}

function sidebar(): string {
  const { mode } = getState();

  return html`
    <aside class="os-sidebar">
      <nav class="os-nav">
        ${NAV_MODES.map((m) => {
          const badge = m.key === "graph" ? String(pendingCount()) : m.badge;
          return raw(html`
            <div
              class="os-navitem"
              ${m.enabled ? raw(`data-action="mode"`) : ""}
              data-value="${m.key}"
              aria-current="${m.key === mode ? "page" : "false"}"
              aria-disabled="${String(!m.enabled)}"
              title="${m.enabled ? m.label : `${m.label} — not implemented yet`}"
            >
              <span class="os-navmark"></span>
              <span class="os-navlabel">${m.label}</span>
              <span class="os-navbadge">${badge}</span>
            </div>
          `);
        })}
      </nav>
      <div class="flex-1"></div>
      <div class="os-sidefoot">Zotero · 248 items · 4m</div>
    </aside>
  `;
}

function composer(): string {
  const { run, draft } = getState();

  return html`
    <div class="os-composer">
      <div class="os-dispatch">
        <span class="os-dispatch-label">Dispatch</span>
        ${RUN_MODES.map(
          (r) => raw(html`
            <button
              class="os-runmode"
              data-action="runmode"
              data-value="${r.key}"
              aria-pressed="${String(r.key === run)}"
            >
              ${r.label}
            </button>
          `),
        )}
        <span class="os-divider"></span>
        ${SLASH_COMMANDS.map(
          (cmd) => raw(html`
            <button class="os-slash" data-action="slash" data-value="${cmd}">
              ${cmd}
            </button>
          `),
        )}
        <span class="os-meta ml-auto text-[8.5px]">${DISPATCH_NOTES[run]}</span>
      </div>
      <div class="os-prompt">
        <span class="os-caret">›</span>
        <input
          id="composer-input"
          class="os-input"
          value="${draft}"
          placeholder="${PLACEHOLDERS[run]}"
        />
        <button class="os-send" disabled title="Thread is not implemented yet">
          ${RUN_LABELS[run]} ⏎
        </button>
      </div>
      <div class="os-hints">
        <span>⌘K commands</span>
        <span>⇧⌘F fork here</span>
        <span>⇧⌘D duel here</span>
        <span class="ml-auto">248 items · §2 live · 2 agents</span>
      </div>
    </div>
  `;
}

export function renderApp(): string {
  return html`
    <div class="os-frame">
      ${raw(resizeEdges())}
      ${raw(topbar())}
      <div class="os-body">
        ${raw(sidebar())}
        <main class="os-main">
          <div class="os-scroll">${raw(renderExplore())}</div>
          ${raw(composer())}
        </main>
      </div>
    </div>
  `;
}
