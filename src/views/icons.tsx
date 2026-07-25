/**
 * Lucide 0.470 paths, inlined. The design loads lucide from a CDN; a Tauri
 * window has no network guarantee and this is two icons, so they live here.
 * Size and colour come from the CSS class on each element.
 */
import type { JSX } from "solid-js";

function Icon(props: { class: string; children: JSX.Element }) {
  return (
    <svg
      class={props.class}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.75"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {props.children}
    </svg>
  );
}

export function GraduationCap() {
  return (
    <Icon class="os-agent-icon">
      <path d="M21.42 10.922a1 1 0 0 0-.019-1.838L12.83 5.18a2 2 0 0 0-1.66 0L2.6 9.08a1 1 0 0 0 0 1.832l8.57 3.908a2 2 0 0 0 1.66 0z" />
      <path d="M22 10v6" />
      <path d="M6 12.5V16a6 3 0 0 0 12 0v-3.5" />
    </Icon>
  );
}

export function ArrowRight() {
  return (
    <Icon class="os-arrow">
      <path d="M5 12h14" />
      <path d="m12 5 7 7-7 7" />
    </Icon>
  );
}
