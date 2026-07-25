/* @refresh reload */
import { render } from "solid-js/web";

import { inTauri, isMaximized, onWindowResized, toggleMaximize } from "./api/window";
import { setUi, ui } from "./ui";
import { Shell } from "./views/Shell";

// Gates the custom resize edges — they only mean anything in an undecorated window.
if (inTauri) document.documentElement.dataset.tauri = "";

async function syncMaximized(): Promise<void> {
  const maximized = await isMaximized();
  if (maximized !== ui.maximized) setUi("maximized", maximized);
}

function onMaximize(): void {
  void toggleMaximize().then(syncMaximized);
}

render(
  () => <Shell onMaximize={onMaximize} />,
  document.querySelector<HTMLDivElement>("#app")!,
);

void onWindowResized(syncMaximized);
void syncMaximized();
