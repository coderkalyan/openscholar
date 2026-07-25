import { getCurrentWindow } from "@tauri-apps/api/window";

export type ResizeEdge =
  | "North"
  | "NorthEast"
  | "East"
  | "SouthEast"
  | "South"
  | "SouthWest"
  | "West"
  | "NorthWest";

/** The app also runs in a plain browser (vite dev/preview), where there is no window to drive. */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function minimize(): Promise<void> {
  if (inTauri) await getCurrentWindow().minimize();
}

export async function toggleMaximize(): Promise<void> {
  if (inTauri) await getCurrentWindow().toggleMaximize();
}

export async function closeWindow(): Promise<void> {
  if (inTauri) await getCurrentWindow().close();
}

export async function isMaximized(): Promise<boolean> {
  return inTauri ? getCurrentWindow().isMaximized() : false;
}

/** Undecorated windows lose the native resize borders, so the edges drive it manually. */
export async function startResize(edge: ResizeEdge): Promise<void> {
  if (inTauri) await getCurrentWindow().startResizeDragging(edge);
}

export async function onWindowResized(handler: () => void): Promise<void> {
  if (inTauri) await getCurrentWindow().onResized(handler);
}
