import type { Mode } from "./data";
import type { QueueFilter, RunMode } from "./state";
import {
  clearVerdict,
  getState,
  setDraft,
  setState,
  setVerdict,
  subscribe,
} from "./state";
import { renderApp } from "./views/shell";
import {
  closeWindow,
  inTauri,
  isMaximized,
  minimize,
  onWindowResized,
  startResize,
  toggleMaximize,
  type ResizeEdge,
} from "./window";

const root = document.querySelector<HTMLDivElement>("#app")!;

// Gates the custom resize edges — they only mean anything in an undecorated window.
if (inTauri) document.documentElement.dataset.tauri = "";

function composerInput(): HTMLInputElement | null {
  return document.querySelector<HTMLInputElement>("#composer-input");
}

/** Re-renders the whole app, preserving the composer caret across the swap. */
function render(): void {
  const previous = composerInput();
  const caret =
    previous && previous === document.activeElement
      ? previous.selectionStart
      : null;

  root.innerHTML = renderApp();

  if (caret !== null) {
    const next = composerInput();
    next?.focus();
    next?.setSelectionRange(caret, caret);
  }
}

root.addEventListener("click", (event) => {
  const el = (event.target as HTMLElement).closest<HTMLElement>("[data-action]");
  if (!el) return;

  const { action, value, id, index } = el.dataset;

  switch (action) {
    case "mode":
      setState({ mode: value as Mode });
      break;
    case "filter":
      setState({ qFilter: value as QueueFilter });
      break;
    case "accept":
      setVerdict(id!, "ok");
      break;
    case "discard":
      setVerdict(id!, "no");
      break;
    case "undo":
      clearVerdict(id!);
      break;
    case "select":
      setState({ sel: Number(index) });
      break;
    case "runmode":
      setState({ run: value as RunMode });
      break;
    case "slash":
      setState({ draft: `${value} ` });
      composerInput()?.focus();
      break;
    case "minimize":
      void minimize();
      break;
    case "maximize":
      void toggleMaximize().then(syncMaximized);
      break;
    case "close":
      void closeWindow();
      break;
  }
});

root.addEventListener("mousedown", (event) => {
  const edge = (event.target as HTMLElement).dataset.resize as ResizeEdge | undefined;
  if (edge) void startResize(edge);
});

async function syncMaximized(): Promise<void> {
  const maximized = await isMaximized();
  if (maximized !== getState().maximized) setState({ maximized });
}

root.addEventListener("input", (event) => {
  const el = event.target as HTMLElement;
  if (el.id === "composer-input") setDraft((el as HTMLInputElement).value);
});

subscribe(render);
render();

void onWindowResized(syncMaximized);
void syncMaximized();
