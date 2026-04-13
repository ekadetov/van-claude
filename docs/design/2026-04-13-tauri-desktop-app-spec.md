# van-claude Tauri Desktop App -- Design Spec

**Date:** 2026-04-13
**Status:** Approved for implementation planning

---

## Overview

Replace the VS Code extension and Node.js standalone server with a native Tauri 2 desktop app.
The app reads `~/.claude/projects/**/*.jsonl` files, parses them in Rust, and renders a live
kanban board in a Svelte frontend. No Node.js at runtime. No VS Code dependency.

The existing codebase (`src/providers/`, `src/services/`, `src/types/`, `webview/src/`) serves
as a feature reference and porting spec -- not as implementation code to carry forward.

---

## Decisions

| Decision | Choice | Rationale |
|---|---|---|
| Desktop framework | Tauri 2 | Native binaries, no Node.js runtime, Rust backend |
| UI framework | Svelte + Vite | Fits reactive kanban use case, existing UI is Svelte |
| JSONL parsing | Rust (serde_json) | User-confirmed; CPU/IO belongs in Rust |
| VS Code extension | Dropped | Out of scope; Tauri app is the primary product |
| Node.js standalone server | Dropped | Replaced by Rust backend |
| Website (Astro) | Dropped | Premature; add back when app is released |
| Frontend strategy | Separate from VS Code webview | Different constraints; no shared transport shim |
| DnD library | svelte-dnd-action | Solid kanban support for Svelte |

---

## What Gets Deleted

- `standalone/` -- Node.js HTTP + WebSocket server
- `src/platform/` -- IPlatformAdapter, VsCodeAdapter, StandaloneAdapter
- `src/extension.ts` and VS Code extension entry points
- `webview/` -- replaced by `ui/`
- `website/` -- dropped
- VS Code extension fields from `package.json` (contributes, engines.vscode, activationEvents)
- npm dependencies: `chokidar`, `ws`, `@types/vscode`, `@types/ws`

**Kept as porting reference (deleted after Rust port is complete):**
- `src/providers/` -- JSONL parsing logic spec
- `src/services/` -- state management spec
- `src/types/index.ts` -- data model spec (Conversation, Config, message protocol)

---

## Repository Layout

```
van-claude/
  src-tauri/                Rust backend (Tauri 2)
    src/
      main.rs               app entry, window setup, Tauri builder
      watcher.rs            file watching via notify crate
      parser.rs             JSONL -> Conversation structs
      state.rs              in-memory kanban state + disk persistence
      commands.rs           #[tauri::command] handlers
      config.rs             ~/.van-claude/config.json read/write
    Cargo.toml
    tauri.conf.json
    capabilities/
      default.json          Tauri 2 capability declarations
  ui/                       Svelte + Vite frontend
    src/
      App.svelte            root component, registers IPC listeners on mount
      store.ts              writable stores (conversations, config, indexing, search)
      ipc.ts                typed wrappers for all invoke() and listen() calls
      components/
        Board.svelte
        Column.svelte
        Card.svelte
        Toolbar.svelte
        SettingsPanel.svelte
        SearchBar.svelte
        IndexingProgress.svelte
    vite.config.ts
    package.json
  src/
    types/                  reference only -- ported to Rust, then deleted
    providers/              reference only -- ported to Rust, then deleted
    services/               reference only -- ported to Rust, then deleted
  docs/
    design/                 specs
```

---

## Section 1: Rust Backend

### `watcher.rs`

Watches `~/.claude/projects/` recursively using the `notify` crate (`RecommendedWatcher`).
Handles `Create` and `Modify` events on `*.jsonl` files. Debounces bursts with a 200ms
stability window (matches chokidar's `awaitWriteFinish` behavior in the existing code) before
forwarding the file path to the parser. Runs on a Tokio task, communicates via an
`mpsc::channel`.

Reference: `src/platform/StandaloneAdapter.ts` watchFiles() -- specifically the BUG9 comment
explaining why directory-level watching with extension filtering is more reliable than glob
watching.

### `parser.rs`

Reads a `.jsonl` file line by line, deserializes each line with `serde_json` into a `JsonlEntry`
struct. Walks entries to produce a `Conversation` struct.

Parsing rules (ported from `src/providers/ClaudeCodeWatcher.ts`):

- **Title/description:** extracted from the `slug` field of the first user entry, or the first
  text content block.
- **Status:** inferred from the last assistant message:
  - `stop_reason: "end_turn"` with no error -> `in-progress` or `done` depending on context
  - Error content block present -> `needs-input` (has error)
  - Text ends with `?` -> `needs-input` (has question)
  - Rate limit pattern in text -> `needs-input` (rate limited), extract reset time
  - Tool interrupted -> `needs-input` (interrupted)
  - Active tool_use with no result -> `in-progress`
- **Git branch:** from `gitBranch` field on any entry.
- **Workspace path:** decoded from the directory name under `~/.claude/projects/` (URL-encoded
  path -> filesystem path).
- **Sidechain steps:** entries with `isSidechain: true`, extract tool names and statuses.
- **Last activity:** last tool_use name + brief input summary + status.
- **Timestamps:** `createdAt` from first entry, `updatedAt` from last entry.

### `state.rs`

Holds `HashMap<String, Conversation>` keyed by session ID. Thread-safe via `Arc<Mutex<...>>`.

Methods:
- `upsert(conversation)` -- insert or update; never overwrites a `manually_moved` conversation's
  status from file-watcher updates.
- `remove(id)`
- `move_conversation(id, new_status)` -- marks conversation as `manually_moved = true`.
- `get_all() -> Vec<Conversation>` -- sorted by `updated_at` descending.
- `flush()` -- serializes manually-moved overrides to `~/.van-claude/state.json`.
- `load()` -- restores overrides on startup, merges with fresh file scan.

`manually_moved` is not exposed to the frontend. It is an internal flag that prevents the
file watcher from reverting user-made kanban moves.

### `config.rs`

Reads and writes `~/.van-claude/config.json`. Typed `Config` struct with `#[serde(default)]`
on every field.

Fields (mirrors `ClaudineSettings` from `src/types/index.ts`):

```rust
pub struct Config {
    pub claude_code_path: String,        // default: "~/.claude"
    pub show_task_description: bool,     // default: true
    pub show_task_latest: bool,          // default: true
    pub show_task_git_branch: bool,      // default: true
    pub enable_summarization: bool,      // default: false
    pub image_generation_api: String,    // default: "none"
    pub auto_restart_after_rate_limit: bool, // default: false
    pub monitored_workspace: MonitoredWorkspace, // default: Auto
    pub theme: String,                           // default: "auto" ("auto" | "dark" | "light")
}
```

### `commands.rs`

All `#[tauri::command]` functions. No business logic -- delegates to state/config modules.

```rust
get_config()                    -> Config
set_config(key, value)          -> ()
move_conversation(id, status)   -> ()
refresh()                       -> ()
search(query)                   -> Vec<String>   // returns matching session IDs
set_project_enabled(path, bool) -> ()
open_in_terminal(workspace_path, session_id) -> Result<(), String>
open_in_editor(workspace_path, editor)       -> Result<(), String>
get_projects()                  -> Vec<ProjectManifest>
```

`open_in_terminal` uses Tauri's shell plugin to launch the system terminal with
`claude --resume <session_id>`. Supports macOS (Terminal.app via osascript), Linux
(gnome-terminal, konsole, xterm fallback chain), Windows (wt, cmd fallback).
Reference: `standalone/StandaloneMessageHandler.ts` openInTerminal().

---

## Section 2: IPC Layer

### Rust -> Svelte events

All events use the `van-claude://` scheme prefix.

| Event | Payload | When |
|---|---|---|
| `van-claude://conversations-updated` | `Conversation[]` | Full state refresh |
| `van-claude://conversation-updated` | `Conversation` | Single card changed by watcher |
| `van-claude://conversations-removed` | `string[]` | Session IDs removed |
| `van-claude://indexing-progress` | `IndexingProgress` | Discovery / scanning / complete |
| `van-claude://settings-updated` | `Config` | Config written |
| `van-claude://error` | `string` | Any backend error |

`IndexingProgress`:
```typescript
{ phase: 'discovery' | 'scanning' | 'complete', totalProjects: number,
  scannedProjects: number, totalFiles: number, scannedFiles: number,
  currentProject?: string }
```

### Svelte -> Rust commands

```typescript
invoke('get_config')
invoke('set_config',             { key: string, value: unknown })
invoke('move_conversation',      { id: string, newStatus: ConversationStatus })
invoke('refresh')
invoke('search',                 { query: string }) -> string[]
invoke('set_project_enabled',    { encodedPath: string, enabled: boolean })
invoke('open_in_terminal',       { workspacePath: string, sessionId: string })
invoke('open_in_editor',         { workspacePath: string, editor: 'code' | 'cursor' })
invoke('get_projects')           -> ProjectManifest[]
```

### Startup sequence

1. Rust app starts; loads config, restores persisted state overrides, starts file watcher.
2. Tauri window opens, Svelte app loads.
3. `App.svelte` on mount: registers all `listen()` handlers, then calls `invoke('refresh')`.
4. Rust runs project discovery, emits `indexing-progress` (phase: discovery).
5. Rust scans projects progressively; emits `indexing-progress` (phase: scanning) per project.
6. On each project scan complete, emits `conversations-updated` with that project's conversations.
7. Rust emits `indexing-progress` (phase: complete).
8. File watcher runs continuously; any `.jsonl` change triggers incremental `conversation-updated`.

---

## Section 3: Svelte Frontend

### `store.ts`

```typescript
export const conversations = writable<Conversation[]>([]);
export const config        = writable<Config>(defaultConfig);
export const indexing      = writable<IndexingProgress | null>(null);
export const searchResults = writable<string[] | null>(null);
export const projects      = writable<ProjectManifest[]>([]);
```

### `ipc.ts`

Single file. Registers all Tauri event listeners and exports typed command wrappers.
Components never call `invoke` or `listen` directly.

```typescript
export async function initIpc() {
  await listen('van-claude://conversations-updated', e => conversations.set(e.payload));
  await listen('van-claude://conversation-updated',  e => upsertConversation(e.payload));
  await listen('van-claude://indexing-progress',     e => indexing.set(e.payload));
  await listen('van-claude://settings-updated',      e => config.set(e.payload));
  await listen('van-claude://error',                 e => console.error(e.payload));
}

export const moveConversation  = (id: string, status: ConversationStatus) =>
  invoke('move_conversation', { id, newStatus: status });
export const refresh           = () => invoke('refresh');
export const search            = (query: string) => invoke<string[]>('search', { query });
export const setConfig         = (key: string, value: unknown) =>
  invoke('set_config', { key, value });
export const openInTerminal    = (workspacePath: string, sessionId: string) =>
  invoke('open_in_terminal', { workspacePath, sessionId });
```

### Components

Ported from `webview/src/` with VS Code-specific code removed:

- `Board.svelte` -- reads `$conversations`, groups by project, renders columns
- `Column.svelte` -- renders a `ConversationStatus` column, uses `svelte-dnd-action`
- `Card.svelte` -- renders a single conversation card; on drag-drop calls `ipc.moveConversation`
- `Toolbar.svelte` -- search, filter, refresh, settings toggle
- `SettingsPanel.svelte` -- reads/writes `$config` via `ipc.setConfig`
- `SearchBar.svelte` -- calls `ipc.search`, highlights matching cards via `$searchResults`
- `IndexingProgress.svelte` -- progress bar driven by `$indexing`

### Theming

CSS custom properties for dark/light. Detect `prefers-color-scheme` on load. Persist
preference to `Config.theme` (new field). No VS Code CSS variable dependencies.

---

## Section 4: Build

### `src-tauri/Cargo.toml` key dependencies

```toml
[dependencies]
tauri        = { version = "2", features = ["shell-open"] }
tauri-plugin-shell = "2"
notify       = "6"
serde        = { version = "1", features = ["derive"] }
serde_json   = "1"
tokio        = { version = "1", features = ["full"] }
```

### `ui/package.json` scripts

```json
"dev":   "vite",
"build": "vite build",
"check": "svelte-check --tsconfig ./tsconfig.json"
```

### Root `package.json` scripts

```json
"dev":   "tauri dev",
"build": "tauri build",
"test":  "cargo test --manifest-path src-tauri/Cargo.toml"
```

`tauri dev` starts Vite and the Rust process together. HMR on Svelte changes; Rust recompiles
on backend changes.

### Build outputs

| Platform | Artifacts |
|---|---|
| macOS | `.app`, `.dmg` |
| Windows | `.exe`, `.msi` |
| Linux | `.deb`, `.AppImage` |

---

## Success Criteria

1. `npm run dev` opens a native window showing the kanban board.
2. Board live-updates within ~300ms when `~/.claude/projects/**/*.jsonl` files change.
3. Kanban status moves survive app restarts (persisted overrides).
4. `cargo test` passes.
5. `npm run build` produces a working `.app` / `.exe` / `.deb`.
6. No Node.js required at runtime.

---

## Out of Scope (v1)

- Image generation (DALL-E / Stability AI thumbnails)
- AI summarization
- Codex session support (OpenAI Codex JSONL format -- add in v2)
- Auto-restart after rate limit
- VS Code extension
- Website / marketing page
- Auto-updater
