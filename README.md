# OpenScholar

Tauri + SolidJS + Tailwind.

## Layout

- `src/ui.ts` — ephemeral view state (`createStore`) plus derived reads. Nothing persistent lives here.
- `src/api/` — the Tauri boundary. One module per surface; `window.ts` drives the undecorated window.
- `src/views/` — Solid components.
- `src/data.ts` — placeholder corpus, to be replaced by SQLite-backed queries.
- `src-tauri/` — Rust. Owns persistence, the Zotero client, and agent runs.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) + [Solid](https://marketplace.visualstudio.com/items?itemName=solidjs-community.solid-snippets)
