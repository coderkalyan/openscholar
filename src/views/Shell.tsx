import { For } from "solid-js";

import {
  closeWindow,
  minimize,
  startResize,
  type ResizeEdge,
} from "../api/window";
import { NAV_MODES, RUN_MODES, SLASH_COMMANDS } from "../data";
import { pendingCount, setUi, ui, type RunMode } from "../ui";
import { Explore } from "./Explore";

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

function ResizeEdges() {
  return (
    <For each={RESIZE_EDGES}>
      {(edge) => (
        <div
          class={`os-resize os-resize-${edge.toLowerCase()}`}
          onMouseDown={() => void startResize(edge)}
        />
      )}
    </For>
  );
}

function Topbar(props: { onMaximize: () => void }) {
  return (
    <header class="os-topbar" data-tauri-drag-region>
      <div class="os-brand" data-tauri-drag-region>
        OpenScholar
      </div>
      <div class="flex-1" data-tauri-drag-region />
      <div class="os-status-pill">
        <span class="os-status-dot" />
        <span class="text-[9px] tracking-[0.14em] uppercase">
          2 agents running
        </span>
      </div>
      <div class="os-wincontrols">
        <button class="os-winbtn" title="Minimize" onClick={() => void minimize()}>
          –
        </button>
        <button
          class="os-winbtn"
          title={ui.maximized ? "Restore" : "Maximize"}
          onClick={props.onMaximize}
        >
          {ui.maximized ? "❐" : "□"}
        </button>
        <button
          class="os-winbtn os-winbtn-close"
          title="Close"
          onClick={() => void closeWindow()}
        >
          ✕
        </button>
      </div>
    </header>
  );
}

function Sidebar() {
  return (
    <aside class="os-sidebar">
      <nav class="os-nav">
        <For each={NAV_MODES}>
          {(m) => (
            <div
              class="os-navitem"
              aria-current={m.key === ui.mode ? "page" : "false"}
              aria-disabled={m.enabled ? "false" : "true"}
              title={m.enabled ? m.label : `${m.label} — not implemented yet`}
              onClick={() => {
                if (m.enabled) setUi("mode", m.key);
              }}
            >
              <span class="os-navmark" />
              <span class="os-navlabel">{m.label}</span>
              <span class="os-navbadge">
                {m.key === "graph" ? pendingCount() : m.badge}
              </span>
            </div>
          )}
        </For>
      </nav>
      <div class="flex-1" />
      <div class="os-sidefoot">Zotero · 248 items · 4m</div>
    </aside>
  );
}

function Composer() {
  let input!: HTMLInputElement;

  return (
    <div class="os-composer">
      <div class="os-dispatch">
        <span class="os-dispatch-label">Dispatch</span>
        <For each={RUN_MODES}>
          {(r) => (
            <button
              class="os-runmode"
              aria-pressed={r.key === ui.run ? "true" : "false"}
              onClick={() => setUi("run", r.key)}
            >
              {r.label}
            </button>
          )}
        </For>
        <span class="os-divider" />
        <For each={SLASH_COMMANDS}>
          {(cmd) => (
            <button
              class="os-slash"
              onClick={() => {
                setUi("draft", `${cmd} `);
                input.focus();
              }}
            >
              {cmd}
            </button>
          )}
        </For>
        <span class="os-meta ml-auto text-[8.5px]">{DISPATCH_NOTES[ui.run]}</span>
      </div>
      <div class="os-prompt">
        <span class="os-caret">›</span>
        <input
          ref={input}
          class="os-input"
          value={ui.draft}
          placeholder={PLACEHOLDERS[ui.run]}
          onInput={(e) => setUi("draft", e.currentTarget.value)}
        />
        <button class="os-send" disabled title="Thread is not implemented yet">
          {RUN_LABELS[ui.run]} ⏎
        </button>
      </div>
      <div class="os-hints">
        <span>⌘K commands</span>
        <span>⇧⌘F fork here</span>
        <span>⇧⌘D duel here</span>
        <span class="ml-auto">248 items · §2 live · 2 agents</span>
      </div>
    </div>
  );
}

export function Shell(props: { onMaximize: () => void }) {
  return (
    <div class="os-frame">
      <ResizeEdges />
      <Topbar onMaximize={props.onMaximize} />
      <div class="os-body">
        <Sidebar />
        <main class="os-main">
          <div class="os-scroll">
            <Explore />
          </div>
          <Composer />
        </main>
      </div>
    </div>
  );
}
