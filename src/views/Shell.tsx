import { For, Show } from "solid-js";

import { type Act } from "../api/agent";
import {
  closeWindow,
  minimize,
  startResize,
  type ResizeEdge,
} from "../api/window";
import { NAV_MODES } from "../data";
import {
  agent,
  composer,
  dispatchRun,
  pendingCount,
  run,
  setAct,
  setUi,
  ui,
} from "../ui";
import { Explore } from "./Explore";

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
      <div class="os-status-pill" data-live={run.status === "running"}>
        <span class="os-status-dot" />
        <span class="text-[9px] tracking-[0.14em] uppercase">
          <Show
            when={run.status === "running"}
            fallback={agent.ready ? "idle" : "no agent"}
          >
            exploring
          </Show>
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

  // Only Explore dispatches for now; the other tabs' acts have no runtime
  // behind them yet.
  const canDispatch = () =>
    agent.ready &&
    ui.mode === "graph" &&
    run.status !== "running" &&
    ui.draft.trim().length > 0;

  const submit = () => {
    if (!canDispatch()) return;
    void dispatchRun(ui.draft.trim(), composer().act.key as Act);
    setUi("draft", "");
  };

  const sendTitle = () => {
    if (!agent.ready) return agent.detail ?? "The agent is not available";
    if (ui.mode !== "graph") return "This tab is not implemented yet";
    if (run.status === "running") return "A run is already in flight";
    return undefined;
  };

  return (
    <div class="os-composer">
      <div class="os-dispatch">
        <span class="os-dispatch-label">{composer().spec.label}</span>
        <For each={composer().spec.acts}>
          {(a) => (
            <button
              class="os-runmode"
              aria-pressed={a.key === composer().act.key ? "true" : "false"}
              onClick={() => setAct(a.key)}
            >
              {a.label}
            </button>
          )}
        </For>
        <span class="os-divider" />
        <For each={composer().spec.cmds}>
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
      </div>
      <div class="os-prompt">
        <span class="os-caret">›</span>
        <input
          ref={input}
          class="os-input"
          value={ui.draft}
          placeholder={composer().act.placeholder}
          onInput={(e) => setUi("draft", e.currentTarget.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
          }}
        />
        <button
          class="os-send"
          disabled={!canDispatch()}
          title={sendTitle()}
          onClick={submit}
        >
          {composer().act.btn} ⏎
        </button>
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
