# OpenScholar

Tauri + SolidJS + Tailwind.

## Layout

Frontend:

- `src/ui.ts` — ephemeral view state (`createStore`) plus derived reads. Nothing persistent lives here.
- `src/api/` — the Tauri boundary. One module per surface; `window.ts` drives the undecorated window, `agent.ts` starts runs and receives their events.
- `src/views/` — Solid components.
- `src/data.ts` — placeholder corpus for the relevance graph, to be replaced by SQLite-backed queries.

Rust, as a Cargo workspace. Nothing under `crates/` depends on `tauri`: the
desktop shell is one adapter over `os-agent::Runtime`, and a headless server for
a future mobile client is meant to be a second one.

- `crates/os-core` — domain types and the run event protocol. The contract every client implements.
- `crates/os-llm` — OpenRouter client: chat completions with tool calling.
- `crates/os-tools` — the `Tool` trait and the tools; `PaperSource` and its OpenAlex and Semantic Scholar implementations.
- `crates/os-agent` — `Runtime` (run registry, event bus, replay, cancellation) and the loop that drives one run.
- `crates/os-cli` — headless driver. Iterate on prompts and tools without rebuilding the app.
- `src-tauri/` — the desktop adapter, plus persistence and the Zotero client when those land.

## Running the agent

```sh
export OPENROUTER_API_KEY=sk-or-...
export OPENSCHOLAR_CONTACT_EMAIL=you@example.com   # OpenAlex's polite pool

cargo run -p os-cli -- search "hippocampal replay"          # retrieval only, no model
cargo run -p os-cli -- explore --dev "how does replay relate to the successor representation"
cargo run -p os-cli -- explore --act counter "replay is a value-update mechanism"
```

Every build runs `deepseek/deepseek-v4-flash`. `OPENSCHOLAR_MODEL` overrides it —
`openai/gpt-5.6-terra` is the frontier comparison, at eighty times the output
cost, and worth a run when a failure might be the model rather than the prompt.

The loop leans on a model that can hold a plan across a dozen turns and choose to
deliver partway through rather than at the end. When swapping models, the thing
to check is not answer quality but whether `propose` gets called at all.

## Prompting

```sh
cargo run -p os-cli -- explore --trace .traces "copy and patch compilation"
```

Writes `.traces/<run id>/transcript.md` — the rendered conversation, with tool
definitions once at the top and each turn showing only what is new — alongside
`turn-NN.json`, the byte-exact request as sent. `OPENSCHOLAR_TRACE_DIR` sets a
default so the desktop app records too.

Recording is hooked into the LLM client rather than the loop, so what you read is
what the model received, not a reconstruction of it.


Everything the model reads lives in five places, in the order it sees them:

| what | where |
|---|---|
| System prompt, shared body and per-act paragraphs | `crates/os-agent/src/prompt.rs` |
| Tool names, descriptions, argument schemas | `crates/os-tools/src/search.rs`, `propose.rs` |
| The shape of a tool result — what the model learns about a paper | `brief()` in `crates/os-tools/src/search.rs` |
| Failure text handed back mid-run | `crates/os-agent/src/exec.rs`, `propose.rs` |
| The late reminder when nothing has been proposed | `NUDGE` in `crates/os-agent/src/exec.rs` |

Tool descriptions are read at call time and carry more weight per word than the
system prompt. `brief()` is the sleeper: it decides what the model knows about
each paper, so a field omitted there is a judgment the agent cannot make.

`OPENSCHOLAR_MAX_TOKENS` caps completion tokens per turn (default 8192).
OpenRouter reserves that whole amount against your balance before running the
request, so a 402 on credits often means the ceiling is too high rather than the
wallet too empty.

The desktop app inherits all of this from the environment it is launched from, so
export the keys in the shell you run `pnpm tauri dev` in.
 `SEMANTIC_SCHOLAR_API_KEY`, if
set, puts Semantic Scholar in front of OpenAlex in the retrieval chain;
anonymous S2 answers roughly one request in ten, so it is left out without a key.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) + [Solid](https://marketplace.visualstudio.com/items?itemName=solidjs-community.solid-snippets)
