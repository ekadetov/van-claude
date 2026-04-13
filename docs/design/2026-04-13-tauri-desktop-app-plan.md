# van-claude Tauri Desktop App -- Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Node.js standalone server and VS Code extension with a native Tauri 2 desktop app that reads `~/.claude/projects/**/*.jsonl` and renders a live kanban board.

**Architecture:** Rust backend owns file watching (notify crate), JSONL parsing (serde_json), and state management. Svelte + Vite frontend owns rendering and calls Rust via Tauri IPC (invoke/emit). No Node.js at runtime.

**Tech Stack:** Tauri 2, Rust, Tokio, notify, serde_json, Svelte 5, Vite, svelte-dnd-action, TypeScript.

**Spec:** `docs/design/2026-04-13-tauri-desktop-app-spec.md`

**Reference files (delete after Task 15):**
- `src/providers/ConversationParser.ts` -- parsing logic spec
- `src/providers/ClaudeCodeWatcher.ts` -- scanning and workspace encoding spec
- `src/types/index.ts` -- data model spec
- `src/constants.ts` -- numeric limits and patterns
- `standalone/StandaloneMessageHandler.ts` -- message handling spec
- `webview/src/` -- UI component reference

---

## File Map

```
src-tauri/
  Cargo.toml
  tauri.conf.json
  capabilities/default.json
  src/
    main.rs          -- Tauri builder, startup sequence
    types.rs         -- shared Rust data structs (Conversation, Config, etc.)
    config.rs        -- ~/.van-claude/config.json read/write
    state.rs         -- in-memory HashMap<id, Conversation> + persistence
    parser.rs        -- JSONL -> Conversation (all parsing logic)
    watcher.rs       -- notify file watcher + debounce
    commands.rs      -- #[tauri::command] handlers
ui/
  package.json
  vite.config.ts
  index.html
  src/
    main.ts          -- Svelte app entry
    App.svelte       -- root component, IPC setup on mount
    types.ts         -- TypeScript types mirroring Rust structs
    store.ts         -- writable Svelte stores
    ipc.ts           -- typed invoke/listen wrappers
    components/
      Board.svelte
      Column.svelte
      Card.svelte
      Toolbar.svelte
      SearchBar.svelte
      SettingsPanel.svelte
      IndexingProgress.svelte
    styles/
      tokens.css     -- CSS custom properties for theming
      global.css     -- base reset + global styles
```

---

## Task 1: Scaffold Tauri 2 + Svelte ui/

**Files:**
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/main.rs`
- Create: `ui/package.json`
- Create: `ui/vite.config.ts`
- Create: `ui/index.html`
- Create: `ui/src/main.ts`
- Create: `ui/src/App.svelte`
- Modify: `package.json` (root)

- [ ] **Step 1: Install Rust toolchain and Tauri CLI prerequisites**

```bash
rustup update stable
cargo install tauri-cli --version "^2.0"
```

Expected: `cargo tauri --version` prints `tauri-cli 2.x.x`.

- [ ] **Step 2: Create src-tauri/Cargo.toml**

```toml
[package]
name = "van-claude"
version = "0.1.0"
edition = "2021"

[lib]
name = "van_claude_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri              = { version = "2", features = [] }
tauri-plugin-shell = "2"
serde              = { version = "1", features = ["derive"] }
serde_json         = "1"
tokio              = { version = "1", features = ["full"] }
notify             = "6"
notify-debouncer-mini = "0.4"
dirs               = "5"

[profile.release]
opt-level  = 3
lto        = true
strip      = true
```

- [ ] **Step 3: Create src-tauri/build.rs**

```rust
fn main() {
    tauri_build::build()
}
```

- [ ] **Step 4: Create src-tauri/tauri.conf.json**

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "van-claude",
  "version": "0.1.0",
  "identifier": "com.van-claude.app",
  "build": {
    "frontendDist": "../ui/dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "cd ../ui && npm run dev",
    "beforeBuildCommand": "cd ../ui && npm run build"
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "title": "van-claude",
        "width": 1400,
        "height": 900,
        "minWidth": 800,
        "minHeight": 600
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": ["icons/icon.png"]
  }
}
```

- [ ] **Step 5: Create src-tauri/capabilities/default.json**

```json
{
  "$schema": "https://schema.tauri.app/config/2/capability",
  "identifier": "default",
  "description": "Default capabilities",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "shell:allow-open"
  ]
}
```

- [ ] **Step 6: Create src-tauri/src/main.rs (minimal skeleton)**

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod types;
mod config;
mod state;
mod parser;
mod watcher;
mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 7: Create ui/package.json**

```json
{
  "name": "van-claude-ui",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "check": "svelte-check --tsconfig ./tsconfig.json"
  },
  "dependencies": {
    "@tauri-apps/api": "^2",
    "svelte-dnd-action": "^0.9.51"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^3",
    "svelte": "^5",
    "svelte-check": "^3",
    "typescript": "^5",
    "vite": "^5"
  }
}
```

- [ ] **Step 8: Create ui/vite.config.ts**

```typescript
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_'],
  build: {
    target: 'chrome105',
    minify: !process.env.TAURI_DEBUG ? 'esbuild' : false,
    sourcemap: !!process.env.TAURI_DEBUG,
  },
});
```

- [ ] **Step 9: Create ui/index.html**

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>van-claude</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

- [ ] **Step 10: Create ui/src/main.ts**

```typescript
import { mount } from 'svelte';
import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });
```

- [ ] **Step 11: Create ui/src/App.svelte (placeholder)**

```svelte
<script lang="ts">
</script>

<main>
  <p>van-claude loading...</p>
</main>
```

- [ ] **Step 12: Update root package.json scripts**

Replace the `scripts` block in the root `package.json` with:

```json
"scripts": {
  "dev":        "cargo tauri dev",
  "build":      "cargo tauri build",
  "dev:ui":     "cd ui && npm run dev",
  "build:ui":   "cd ui && npm run build",
  "test":       "cargo test --manifest-path src-tauri/Cargo.toml"
}
```

- [ ] **Step 13: Install ui dependencies and verify scaffold compiles**

```bash
cd ui && npm install && cd ..
cargo build --manifest-path src-tauri/Cargo.toml 2>&1 | tail -5
```

Expected: build succeeds (warnings OK, errors not OK).

- [ ] **Step 14: Commit scaffold**

```bash
git add src-tauri/ ui/ package.json
git commit -m "feat: scaffold Tauri 2 + Svelte ui/" -- src-tauri/ ui/ package.json
```

---

## Task 2: Rust types (src-tauri/src/types.rs)

**Files:**
- Create: `src-tauri/src/types.rs`
- Test: inline `#[cfg(test)]` module in `types.rs`

- [ ] **Step 1: Write failing test for Conversation serialization**

Create `src-tauri/src/types.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ConversationStatus {
    Todo,
    NeedsInput,
    InProgress,
    InReview,
    Done,
    Cancelled,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum ConversationCategory {
    UserStory,
    Bug,
    Feature,
    Improvement,
    Task,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum SidechainStepStatus {
    Running,
    Completed,
    Failed,
    Idle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidechainStep {
    pub status: SidechainStepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastActivity {
    pub tool_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_hint: Option<String>,
    pub status: String, // "running" | "completed" | "failed"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub is_active: bool,
}

/// A single kanban card. `manually_moved` is internal only -- not sent to frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: ConversationCategory,
    pub status: ConversationStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_status: Option<ConversationStatus>,
    pub last_message: String,
    pub agents: Vec<Agent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    pub has_error: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub is_interrupted: bool,
    pub has_question: bool,
    pub is_rate_limited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_reset_display: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_reset_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidechain_steps: Option<Vec<SidechainStep>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_activity: Option<LastActivity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_status_text: Option<String>,
    pub created_at: String, // ISO 8601
    pub updated_at: String, // ISO 8601
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_name: Option<String>,
    pub provider: String,
    /// Internal flag. Not serialized to frontend.
    #[serde(skip)]
    pub manually_moved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub encoded_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decoded_path: Option<String>,
    pub name: String,
    pub file_count: usize,
    pub enabled: bool,
    pub auto_excluded: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgress {
    pub phase: String, // "discovery" | "scanning" | "complete"
    pub total_projects: usize,
    pub scanned_projects: usize,
    pub total_files: usize,
    pub scanned_files: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_project: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_status_roundtrips_json() {
        let s = ConversationStatus::NeedsInput;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, "\"needs-input\"");
        let back: ConversationStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn conversation_serializes_camel_case() {
        let c = Conversation {
            id: "abc".into(),
            title: "Test".into(),
            description: "".into(),
            category: ConversationCategory::Task,
            status: ConversationStatus::InProgress,
            previous_status: None,
            last_message: "".into(),
            agents: vec![],
            git_branch: None,
            has_error: false,
            error_message: None,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            sidechain_steps: None,
            last_activity: None,
            last_status_text: None,
            created_at: "2024-01-01T00:00:00Z".into(),
            updated_at: "2024-01-01T00:00:00Z".into(),
            file_path: None,
            workspace_path: None,
            worktree_name: None,
            provider: "claude-code".into(),
            manually_moved: false,
        };
        let json = serde_json::to_value(&c).unwrap();
        assert!(json.get("hasError").is_some(), "expected camelCase hasError");
        assert!(json.get("has_error").is_none(), "expected no snake_case");
        assert!(json.get("manually_moved").is_none(), "manually_moved must be skipped");
    }
}
```

- [ ] **Step 2: Run tests to verify they pass**

```bash
cargo test --manifest-path src-tauri/Cargo.toml types
```

Expected: `test types::tests::conversation_status_roundtrips_json ... ok`

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/types.rs
git commit -m "feat: add Rust types module" -- src-tauri/src/types.rs
```

---

## Task 3: Rust config module (src-tauri/src/config.rs)

**Files:**
- Create: `src-tauri/src/config.rs`

- [ ] **Step 1: Write failing test**

Create `src-tauri/src/config.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

fn default_claude_code_path() -> String { "~/.claude".into() }
fn default_true() -> bool { true }
fn default_none_str() -> String { "none".into() }
fn default_auto_theme() -> String { "auto".into() }
fn default_monitored_workspace() -> MonitoredWorkspace { MonitoredWorkspace::Auto }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum MonitoredWorkspace {
    Auto,
    Single { path: String },
    Multi  { paths: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "default_claude_code_path")]
    pub claude_code_path: String,
    #[serde(default = "default_true")]
    pub show_task_description: bool,
    #[serde(default = "default_true")]
    pub show_task_latest: bool,
    #[serde(default = "default_true")]
    pub show_task_git_branch: bool,
    #[serde(default)]
    pub enable_summarization: bool,
    #[serde(default = "default_none_str")]
    pub image_generation_api: String,
    #[serde(default)]
    pub auto_restart_after_rate_limit: bool,
    #[serde(default = "default_monitored_workspace")]
    pub monitored_workspace: MonitoredWorkspace,
    #[serde(default = "default_auto_theme")]
    pub theme: String,
}

impl Default for Config {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

pub fn config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".van-claude")
        .join("config.json")
}

pub fn load() -> Config {
    let path = config_path();
    if !path.exists() {
        return Config::default();
    }
    match std::fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

pub fn save(config: &Config) -> std::io::Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_expected_values() {
        let c = Config::default();
        assert_eq!(c.claude_code_path, "~/.claude");
        assert!(c.show_task_description);
        assert!(c.show_task_latest);
        assert_eq!(c.image_generation_api, "none");
        assert_eq!(c.theme, "auto");
    }

    #[test]
    fn partial_json_gets_defaults() {
        let c: Config = serde_json::from_str(r#"{"theme":"dark"}"#).unwrap();
        assert_eq!(c.theme, "dark");
        assert_eq!(c.claude_code_path, "~/.claude");
    }
}
```

- [ ] **Step 2: Run tests**

```bash
cargo test --manifest-path src-tauri/Cargo.toml config
```

Expected: both tests pass.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/config.rs
git commit -m "feat: add Rust config module" -- src-tauri/src/config.rs
```

---

## Task 4: Rust state module (src-tauri/src/state.rs)

**Files:**
- Create: `src-tauri/src/state.rs`

- [ ] **Step 1: Write failing tests**

Create `src-tauri/src/state.rs`:

```rust
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::types::{Conversation, ConversationStatus};

/// Persisted overrides: manually-moved statuses that survive restarts.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct PersistedOverrides {
    /// Maps session ID -> status string for manually-moved conversations.
    moves: HashMap<String, String>,
}

fn state_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".van-claude")
        .join("state.json")
}

#[derive(Default)]
pub struct AppState {
    conversations: HashMap<String, Conversation>,
}

impl AppState {
    /// Insert or update a conversation. Never overwrites status of manually-moved entries.
    pub fn upsert(&mut self, conv: Conversation) {
        if let Some(existing) = self.conversations.get(&conv.id) {
            if existing.manually_moved {
                // Preserve manual status; update everything else.
                let mut updated = conv;
                updated.status = existing.status.clone();
                updated.manually_moved = true;
                self.conversations.insert(updated.id.clone(), updated);
                return;
            }
        }
        self.conversations.insert(conv.id.clone(), conv);
    }

    pub fn remove(&mut self, id: &str) {
        self.conversations.remove(id);
    }

    pub fn move_conversation(&mut self, id: &str, new_status: ConversationStatus) {
        if let Some(conv) = self.conversations.get_mut(id) {
            conv.previous_status = Some(conv.status.clone());
            conv.status = new_status;
            conv.manually_moved = true;
        }
    }

    /// All conversations sorted by updated_at descending.
    pub fn get_all(&self) -> Vec<Conversation> {
        let mut v: Vec<Conversation> = self.conversations.values().cloned().collect();
        v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        v
    }

    pub fn get(&self, id: &str) -> Option<&Conversation> {
        self.conversations.get(id)
    }

    /// Search conversations by query (case-insensitive title/description/last_message).
    pub fn search(&self, query: &str) -> Vec<String> {
        let q = query.to_lowercase();
        self.conversations
            .values()
            .filter(|c| {
                c.title.to_lowercase().contains(&q)
                    || c.description.to_lowercase().contains(&q)
                    || c.last_message.to_lowercase().contains(&q)
            })
            .map(|c| c.id.clone())
            .collect()
    }

    /// Persist manually-moved overrides to disk.
    pub fn flush(&self) -> std::io::Result<()> {
        let path = state_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let moves: HashMap<String, String> = self
            .conversations
            .values()
            .filter(|c| c.manually_moved)
            .map(|c| (c.id.clone(), serde_json::to_string(&c.status).unwrap_or_default()))
            .collect();
        let overrides = PersistedOverrides { moves };
        let json = serde_json::to_string_pretty(&overrides)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
        std::fs::write(path, json)
    }

    /// Restore persisted overrides and apply them to the given conversations.
    pub fn load_overrides(&self) -> PersistedOverrides {
        let path = state_path();
        if !path.exists() {
            return PersistedOverrides::default();
        }
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => PersistedOverrides::default(),
        }
    }

    /// Apply persisted overrides to a freshly-scanned conversation list.
    pub fn apply_overrides(&mut self, overrides: &PersistedOverrides) {
        for (id, status_str) in &overrides.moves {
            if let Some(conv) = self.conversations.get_mut(id) {
                if let Ok(status) = serde_json::from_str(status_str) {
                    conv.status = status;
                    conv.manually_moved = true;
                }
            }
        }
    }
}

/// Thread-safe wrapper.
pub type SharedState = Arc<Mutex<AppState>>;

pub fn new_shared() -> SharedState {
    Arc::new(Mutex::new(AppState::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ConversationCategory, ConversationStatus};

    fn make_conv(id: &str, status: ConversationStatus) -> Conversation {
        Conversation {
            id: id.into(),
            title: id.into(),
            description: "".into(),
            category: ConversationCategory::Task,
            status,
            previous_status: None,
            last_message: "".into(),
            agents: vec![],
            git_branch: None,
            has_error: false,
            error_message: None,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            sidechain_steps: None,
            last_activity: None,
            last_status_text: None,
            created_at: "2024-01-01T00:00:00Z".into(),
            updated_at: "2024-01-01T00:00:00Z".into(),
            file_path: None,
            workspace_path: None,
            worktree_name: None,
            provider: "claude-code".into(),
            manually_moved: false,
        }
    }

    #[test]
    fn upsert_and_get_all() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.upsert(make_conv("b", ConversationStatus::InProgress));
        assert_eq!(state.get_all().len(), 2);
    }

    #[test]
    fn move_conversation_sets_manually_moved() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.move_conversation("a", ConversationStatus::Done);
        let conv = state.get("a").unwrap();
        assert!(matches!(conv.status, ConversationStatus::Done));
        assert!(conv.manually_moved);
    }

    #[test]
    fn upsert_does_not_overwrite_manually_moved_status() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.move_conversation("a", ConversationStatus::Done);
        // File watcher update arrives with InProgress
        state.upsert(make_conv("a", ConversationStatus::InProgress));
        // Status should remain Done (manually moved)
        assert!(matches!(state.get("a").unwrap().status, ConversationStatus::Done));
    }

    #[test]
    fn remove_deletes_conversation() {
        let mut state = AppState::default();
        state.upsert(make_conv("a", ConversationStatus::Todo));
        state.remove("a");
        assert!(state.get("a").is_none());
    }

    #[test]
    fn search_matches_title_case_insensitive() {
        let mut state = AppState::default();
        let mut c = make_conv("x", ConversationStatus::Todo);
        c.title = "Fix authentication bug".into();
        state.upsert(c);
        let ids = state.search("authentication");
        assert!(ids.contains(&"x".to_string()));
        let ids2 = state.search("AUTHENTICATION");
        assert!(ids2.contains(&"x".to_string()));
        let ids3 = state.search("unrelated");
        assert!(ids3.is_empty());
    }
}
```

- [ ] **Step 2: Run tests**

```bash
cargo test --manifest-path src-tauri/Cargo.toml state
```

Expected: all 5 state tests pass.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/state.rs
git commit -m "feat: add Rust state module with manual-move persistence" -- src-tauri/src/state.rs
```

---

## Task 5: Rust JSONL parser -- data structures and core parsing

**Files:**
- Create: `src-tauri/src/parser.rs`

This is the largest module. We implement it in stages (Tasks 5-7).

Reference: `src/providers/ConversationParser.ts` and `src/constants.ts`.

- [ ] **Step 1: Write failing tests for basic parsing**

Create `src-tauri/src/parser.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::types::{
    Agent, Conversation, ConversationCategory, ConversationStatus,
    LastActivity, SidechainStep, SidechainStepStatus,
};

// ── Constants (from src/constants.ts) ────────────────────────────────

const MAX_TITLE_LEN: usize = 80;
const MAX_DESC_LEN: usize = 200;
const MAX_LAST_MSG_LEN: usize = 120;
const MAX_MARKUP_STRIP_LEN: usize = 10_000;
const RECENTLY_ACTIVE_MS: u64 = 2 * 60 * 1000; // 2 minutes

// ── JSONL data structures ─────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonlEntry {
    #[serde(rename = "type")]
    entry_type: String,
    uuid: String,
    #[serde(default)]
    timestamp: Option<String>,
    session_id: Option<String>,
    #[serde(default)]
    parent_uuid: Option<String>,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    git_branch: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    message: Option<ApiMessage>,
    #[serde(default)]
    tool_use_result: Option<ToolUseResult>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiMessage {
    role: String,
    #[serde(default)]
    content: Vec<ContentBlock>,
    #[serde(default)]
    stop_reason: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    input: Option<serde_json::Value>,
    #[serde(default)]
    content: Option<serde_json::Value>,
    #[serde(default)]
    tool_use_id: Option<String>,
    #[serde(default)]
    is_error: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ToolUseResult {
    #[serde(default)]
    interrupted: Option<bool>,
}

// ── Intermediate parsed message ───────────────────────────────────────

#[derive(Debug, Clone)]
struct ParsedMessage {
    role: String,
    text_content: String,
    tool_uses: Vec<ToolUse>,
    timestamp: Option<String>,
    git_branch: Option<String>,
    has_error: bool,
    is_interrupted: bool,
    has_question: bool,
    is_rate_limited: bool,
    rate_limit_reset_display: Option<String>,
    rate_limit_reset_time: Option<String>,
    tool_result_hint: Option<String>,
}

#[derive(Debug, Clone)]
struct ToolUse {
    name: String,
    input: serde_json::Value,
}

// ── Sidechain tracking ────────────────────────────────────────────────

#[derive(Default)]
struct SidechainTracker {
    /// Maps uuid -> root parent uuid for tracing agent chains.
    uuid_to_root: std::collections::HashMap<String, String>,
    /// Latest step status per agent (keyed by root parent uuid).
    agent_status: std::collections::HashMap<String, SidechainStep>,
}

impl SidechainTracker {
    fn collect(&mut self, entry: &JsonlEntry) {
        let msg = match &entry.message { Some(m) => m, None => return };
        let role = &msg.role;
        let content = &msg.content;

        let tool_use = content.iter().find(|b| b.block_type == "tool_use" && b.name.is_some());
        let tool_result = content.iter().find(|b| b.block_type == "tool_result");
        let tool_name = tool_use.and_then(|b| b.name.clone());

        let step = if role == "assistant" && tool_use.is_some() {
            SidechainStep { status: SidechainStepStatus::Running, tool_name: tool_name.clone() }
        } else if role == "user" && tool_result.is_some() {
            let is_error = tool_result.and_then(|b| b.is_error).unwrap_or(false);
            let result_text = tool_result
                .and_then(|b| b.content.as_ref())
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let failed = is_error || result_text.to_lowercase().contains("error");
            let status = if failed { SidechainStepStatus::Failed } else { SidechainStepStatus::Completed };
            SidechainStep { status, tool_name: tool_name.clone() }
        } else if role == "assistant" && content.iter().any(|b| b.block_type == "text" && b.text.is_some()) {
            SidechainStep { status: SidechainStepStatus::Completed, tool_name: None }
        } else {
            return;
        };

        let parent_uuid = entry.parent_uuid.as_deref().unwrap_or("");
        let root_parent = if let Some(root) = self.uuid_to_root.get(parent_uuid) {
            root.to_string()
        } else {
            parent_uuid.to_string()
        };

        self.uuid_to_root.insert(entry.uuid.clone(), root_parent.clone());

        let existing = self.agent_status.get(&root_parent);
        let merged_tool_name = step.tool_name.clone().or_else(|| existing.and_then(|e| e.tool_name.clone()));
        self.agent_status.insert(root_parent, SidechainStep {
            tool_name: merged_tool_name,
            ..step
        });
    }

    fn steps(&self) -> Vec<SidechainStep> {
        self.agent_status.values().cloned().collect()
    }
}

// ── Workspace path encoding (mirrors ClaudeCodeWatcher.encodeWorkspacePath) ───

pub fn decode_project_dir_name(encoded: &str) -> String {
    format!("/{}", encoded.trim_start_matches('-').replace('-', "/"))
}

pub fn is_excluded_project_dir(encoded: &str) -> Option<String> {
    let decoded = decode_project_dir_name(encoded);
    let patterns = [
        ("/var/folders/", "macOS temp"),
        ("/tmp/", "Unix tmp"),
        ("\\Temp\\", "Windows Temp"),
        ("/.Trash/", "macOS Trash"),
    ];
    for (pat, reason) in &patterns {
        if decoded.contains(pat) {
            return Some(reason.to_string());
        }
    }
    None
}

// ── Text helpers ──────────────────────────────────────────────────────

/// Strip XML-like tags and their content. Mirrors ConversationParser.stripMarkupTags.
fn strip_markup_tags(text: &str) -> String {
    let capped = if text.len() > MAX_MARKUP_STRIP_LEN {
        &text[..MAX_MARKUP_STRIP_LEN]
    } else {
        text
    };
    // Simple iterative tag stripper (avoids regex dependency for now)
    let mut result = capped.to_string();
    loop {
        // Find an opening tag like <tag ...> or <tag>
        if let Some(start) = result.find('<') {
            let rest = &result[start + 1..];
            // Extract tag name
            let tag_end = rest.find(|c: char| c == '>' || c == ' ' || c == '\n');
            if let Some(te) = tag_end {
                let tag_name = &rest[..te];
                if tag_name.chars().next().map_or(false, |c| c.is_alphabetic()) {
                    let close_tag = format!("</{}>", tag_name);
                    if let Some(close_pos) = result[start..].find(&close_tag) {
                        let end = start + close_pos + close_tag.len();
                        result.replace_range(start..end, "");
                        continue;
                    }
                }
            }
        }
        break;
    }
    result.trim().to_string()
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

fn extract_title(messages: &[ParsedMessage]) -> String {
    let first_user = messages.iter().find(|m| m.role == "user" && !m.text_content.trim().is_empty());
    let Some(msg) = first_user else { return "Untitled Conversation".into() };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() { return "Untitled Conversation".into(); }
    let first_line = stripped.lines().next().unwrap_or("").trim();
    truncate(first_line, MAX_TITLE_LEN)
}

fn extract_description(messages: &[ParsedMessage]) -> String {
    let first_assistant = messages.iter().find(|m| m.role == "assistant" && !m.text_content.trim().is_empty());
    let Some(msg) = first_assistant else { return String::new() };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() { return String::new(); }
    let first_para = stripped.split("\n\n").next().unwrap_or("").trim();
    truncate(first_para, MAX_DESC_LEN)
}

fn extract_last_message(messages: &[ParsedMessage]) -> String {
    let last_assistant = messages.iter().rev().find(|m| m.role == "assistant" && !m.text_content.trim().is_empty());
    let Some(msg) = last_assistant else { return String::new() };
    let stripped = strip_markup_tags(msg.text_content.trim());
    if stripped.is_empty() { return String::new(); }
    let lines: Vec<&str> = stripped.lines().filter(|l| !l.trim().is_empty()).collect();
    let last_two = lines.iter().rev().take(2).rev().cloned().collect::<Vec<_>>().join("\n");
    if last_two.len() > MAX_LAST_MSG_LEN {
        format!("[...] {}", &last_two[last_two.len().saturating_sub(MAX_LAST_MSG_LEN - 6)..])
    } else {
        last_two
    }
}

fn has_real_user_content(messages: &[ParsedMessage]) -> bool {
    messages.iter()
        .filter(|m| m.role == "user" && !m.text_content.trim().is_empty())
        .any(|m| !strip_markup_tags(m.text_content.trim()).is_empty())
}

fn extract_session_id(file_path: &Path) -> String {
    file_path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string()
}

fn is_recently_active(messages: &[ParsedMessage]) -> bool {
    let Some(last) = messages.last() else { return false };
    let Some(ts) = &last.timestamp else { return false };
    if let Ok(t) = ts.parse::<chrono::DateTime<chrono::Utc>>() {
        let age = chrono::Utc::now().signed_duration_since(t);
        return age.num_milliseconds() >= 0 && age.num_milliseconds() < RECENTLY_ACTIVE_MS as i64;
    }
    false
}

// ── Rate limit detection ──────────────────────────────────────────────

fn detect_rate_limit(text: &str) -> Option<(String, String)> {
    // Pattern: "You've hit your limit...resets 10am (Europe/Zurich)"
    // Simplified Rust version without regex crate (add regex crate in Cargo.toml if needed)
    if !text.to_lowercase().contains("hit your limit") { return None; }
    // Find "resets HH:MMam/pm (TZ)"
    let lower = text.to_lowercase();
    let reset_pos = lower.find("resets")?;
    let after_resets = text[reset_pos + 6..].trim();
    // Extract time token (e.g. "10am" or "2:30pm")
    let time_end = after_resets.find(|c: char| c == '(')?;
    let time_str = after_resets[..time_end].trim();
    // Extract timezone
    let tz_start = after_resets.find('(')?;
    let tz_end = after_resets.find(')')?;
    let tz = after_resets[tz_start + 1..tz_end].trim();
    Some((time_str.to_string(), tz.to_string()))
}

// ── Status detection ──────────────────────────────────────────────────

fn detect_status(messages: &[ParsedMessage], sidechain_steps: &[SidechainStep]) -> ConversationStatus {
    if messages.is_empty() { return ConversationStatus::Todo; }
    if !messages.iter().any(|m| m.role == "assistant") { return ConversationStatus::Todo; }

    let recent = &messages[messages.len().saturating_sub(3)..];

    if recent.iter().any(|m| m.has_error) { return ConversationStatus::NeedsInput; }

    // Active rate limit check
    if recent.iter().any(|m| m.is_rate_limited) { return ConversationStatus::NeedsInput; }

    let last_assistant = messages.iter().rev().find(|m| m.role == "assistant");
    if let Some(la) = last_assistant {
        let content = la.text_content.to_lowercase();
        if la.tool_uses.iter().any(|t| t.name == "AskUserQuestion" || t.name == "ExitPlanMode") {
            return ConversationStatus::NeedsInput;
        }
        let question_patterns = ["would you like", "do you want", "shall i", "should i", "please confirm", "please approve"];
        let last_msg = messages.last().unwrap();
        if question_patterns.iter().any(|p| content.contains(p)) && std::ptr::eq(la, last_msg) {
            return ConversationStatus::NeedsInput;
        }

        let has_running_agents = sidechain_steps.iter().any(|s| matches!(s.status, SidechainStepStatus::Running));

        let done_patterns = ["all done", "all set", "completed", "finished", "successfully", "here's a summary"];
        if !has_running_agents && done_patterns.iter().any(|p| content.contains(p)) {
            return ConversationStatus::InReview;
        }
        if has_running_agents { return ConversationStatus::InProgress; }
    }

    let last_msg = messages.last().unwrap();
    if last_msg.role == "user" { return ConversationStatus::InProgress; }
    if last_msg.role == "assistant" && !last_msg.tool_uses.is_empty() { return ConversationStatus::InProgress; }

    ConversationStatus::InReview
}

// ── Main parse function ───────────────────────────────────────────────

pub fn parse_file(file_path: &Path) -> Option<Conversation> {
    let content = std::fs::read_to_string(file_path).ok()?;
    if content.trim().is_empty() { return None; }

    let mut messages: Vec<ParsedMessage> = Vec::new();
    let mut sidechain_tracker = SidechainTracker::default();
    let mut first_timestamp: Option<String> = None;
    let mut last_timestamp: Option<String> = None;
    let mut git_branch: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }

        let Ok(entry) = serde_json::from_str::<JsonlEntry>(trimmed) else { continue };

        if let Some(ts) = &entry.timestamp {
            if first_timestamp.is_none() { first_timestamp = Some(ts.clone()); }
            last_timestamp = Some(ts.clone());
        }
        if let Some(gb) = &entry.git_branch {
            if gb != "HEAD" { git_branch = Some(gb.clone()); }
        }

        if entry.entry_type != "user" && entry.entry_type != "assistant" { continue; }
        let Some(msg) = &entry.message else { continue };

        if entry.is_sidechain {
            sidechain_tracker.collect(&entry);
            continue;
        }

        let parsed = parse_message(&entry, msg);
        if let Some(p) = parsed { messages.push(p); }
    }

    if messages.is_empty() { return None; }

    let title = extract_title(&messages);
    if title == "Untitled Conversation" && !has_real_user_content(&messages) {
        return None;
    }

    let description = extract_description(&messages);
    let last_message = extract_last_message(&messages);
    let sidechain_steps = sidechain_tracker.steps();
    let status = detect_status(&messages, &sidechain_steps);
    let has_error = has_recent_error(&messages);
    let is_interrupted = has_recent_interruption(&messages);
    let has_question = has_recent_question(&messages);
    let is_rate_limited = has_recent_rate_limit(&messages);
    let agents = detect_agents(&messages);
    let last_activity = extract_last_activity(&messages);
    let last_status_text = extract_last_status_text(&messages);
    let git_branch = git_branch.or_else(|| detect_git_branch_from_messages(&messages));
    let workspace_path = extract_workspace_path(file_path);

    Some(Conversation {
        id: extract_session_id(file_path),
        title,
        description,
        category: ConversationCategory::Task, // basic classifier: always Task for MVP
        status,
        previous_status: None,
        last_message,
        agents,
        git_branch,
        has_error,
        error_message: if has_error { Some(extract_error_message(&messages)) } else { None },
        is_interrupted,
        has_question,
        is_rate_limited,
        rate_limit_reset_display: extract_rate_limit_display(&messages),
        rate_limit_reset_time: None, // TODO phase 2: parse reset time
        sidechain_steps: if sidechain_steps.is_empty() { None } else { Some(sidechain_steps) },
        last_activity,
        last_status_text,
        created_at: first_timestamp.unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        updated_at: last_timestamp.unwrap_or_else(|| chrono::Utc::now().to_rfc3339()),
        file_path: file_path.to_str().map(String::from),
        workspace_path,
        worktree_name: None,
        provider: "claude-code".into(),
        manually_moved: false,
    })
}

fn parse_message(entry: &JsonlEntry, msg: &ApiMessage) -> Option<ParsedMessage> {
    if msg.role != "user" && msg.role != "assistant" { return None; }
    let mut text_parts: Vec<String> = Vec::new();
    let mut tool_uses: Vec<ToolUse> = Vec::new();
    let mut has_error = false;
    let mut is_interrupted = false;
    let mut has_question = false;
    let mut is_rate_limited = false;
    let mut rate_limit_reset_display: Option<String> = None;
    let mut tool_result_hint: Option<String> = None;

    for block in &msg.content {
        match block.block_type.as_str() {
            "text" => {
                if let Some(t) = &block.text {
                    if let Some((time_str, tz)) = detect_rate_limit(t) {
                        is_rate_limited = true;
                        rate_limit_reset_display = Some(format!("{} ({})", time_str, tz));
                    }
                    text_parts.push(t.clone());
                }
            }
            "tool_use" => {
                if let Some(name) = &block.name {
                    if name == "AskUserQuestion" || name == "ExitPlanMode" {
                        has_question = true;
                    }
                    tool_uses.push(ToolUse {
                        name: name.clone(),
                        input: block.input.clone().unwrap_or(serde_json::Value::Null),
                    });
                }
            }
            "tool_result" => {
                let result_text = match &block.content {
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(serde_json::Value::Array(arr)) => arr.iter()
                        .filter_map(|v| v.get("text").and_then(|t| t.as_str()).map(String::from))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                if result_text.to_lowercase().contains("tool interrupted") { is_interrupted = true; }
                if result_text.to_lowercase().contains("api error:") { has_error = true; }
                if !result_text.is_empty() {
                    let lines: Vec<&str> = result_text.lines().filter(|l| !l.trim().is_empty()).collect();
                    tool_result_hint = Some(if lines.len() > 3 {
                        format!("{} lines of output", lines.len())
                    } else {
                        let brief = &result_text.trim()[..result_text.trim().len().min(100)];
                        brief.to_string()
                    });
                }
            }
            _ => {}
        }
    }

    if let Some(tur) = &entry.tool_use_result {
        if tur.interrupted.unwrap_or(false) { is_interrupted = true; }
    }

    Some(ParsedMessage {
        role: msg.role.clone(),
        text_content: text_parts.join("\n"),
        tool_uses,
        timestamp: entry.timestamp.clone(),
        git_branch: entry.git_branch.clone(),
        has_error,
        is_interrupted,
        has_question,
        is_rate_limited,
        rate_limit_reset_display,
        rate_limit_reset_time: None,
        tool_result_hint,
    })
}

fn has_recent_error(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    let Some(idx) = last_user_idx else { return false };
    messages[idx..].iter().any(|m| m.has_error)
}

fn has_recent_interruption(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    if let Some(idx) = last_user_idx {
        if messages[idx..].iter().any(|m| m.is_interrupted) { return true; }
    }
    let last = messages.last()?;
    if last.role == "user" {
        let lower = last.text_content.to_lowercase();
        if lower.contains("interrupted by user") || lower.contains("request interrupted") { return true; }
    }
    if last.role == "assistant" && !last.tool_uses.is_empty() && !last.has_question {
        return !is_recently_active(messages);
    }
    false
}

fn has_recent_question(messages: &[ParsedMessage]) -> bool {
    if has_recent_interruption(messages) { return false; }
    let last_assistant = messages.iter().rev().find(|m| m.role == "assistant")?;
    if last_assistant.has_question { return true; }
    let trimmed = last_assistant.text_content.trim_end();
    let last_line = trimmed.lines().filter(|l| !l.trim().is_empty()).last()?;
    last_line.trim_end().ends_with('?')
}

fn has_recent_rate_limit(messages: &[ParsedMessage]) -> bool {
    let last_user_idx = messages.iter().rposition(|m| m.role == "user");
    let Some(idx) = last_user_idx else { return false };
    messages[idx..].iter().any(|m| m.is_rate_limited)
}

fn extract_rate_limit_display(messages: &[ParsedMessage]) -> Option<String> {
    messages.iter().rev().find(|m| m.is_rate_limited)?.rate_limit_reset_display.clone()
}

fn detect_agents(messages: &[ParsedMessage]) -> Vec<Agent> {
    let is_active = is_recently_active(messages);
    let mut agents = vec![Agent { id: "claude-main".into(), name: "Claude".into(), avatar: String::new(), is_active }];
    let mut seen = std::collections::HashSet::new();
    for msg in messages {
        for tool in &msg.tool_uses {
            if tool.name == "Task" {
                let subtype = tool.input.get("subagent_type").and_then(|v| v.as_str()).unwrap_or("");
                if !subtype.is_empty() && seen.insert(subtype.to_string()) {
                    let desc = tool.input.get("description").and_then(|v| v.as_str()).unwrap_or(subtype);
                    agents.push(Agent { id: format!("agent-{}", subtype), name: desc.into(), avatar: String::new(), is_active: false });
                }
            }
        }
    }
    agents
}

const DISPLAY_TOOLS: &[&str] = &[
    "Read", "Write", "Edit", "Grep", "Glob", "Bash", "Task",
    "WebSearch", "WebFetch", "AskUserQuestion", "NotebookEdit",
];

fn extract_last_activity(messages: &[ParsedMessage]) -> Option<LastActivity> {
    for (i, msg) in messages.iter().enumerate().rev() {
        if msg.role != "assistant" || msg.tool_uses.is_empty() { continue; }
        let display_tool = msg.tool_uses.iter().rev().find(|t| DISPLAY_TOOLS.contains(&t.name.as_str()))?;
        let summary = format_tool_summary(&display_tool.name, &display_tool.input);
        let next = messages.get(i + 1);
        let (status, output_hint) = if let Some(next_msg) = next {
            if next_msg.has_error || next_msg.is_interrupted {
                ("failed".to_string(), next_msg.tool_result_hint.clone())
            } else {
                ("completed".to_string(), next_msg.tool_result_hint.clone())
            }
        } else {
            ("running".to_string(), None)
        };
        return Some(LastActivity { tool_name: display_tool.name.clone(), summary, output_hint, status });
    }
    None
}

fn format_tool_summary(tool_name: &str, input: &serde_json::Value) -> Option<String> {
    match tool_name {
        "Grep" => {
            let p = input.get("pattern").and_then(|v| v.as_str())?;
            let path = input.get("path").and_then(|v| v.as_str()).map(shorten_path);
            Some(if let Some(path) = path { format!("\"{}\" (in {})", p, path) } else { format!("\"{}\"", p) })
        }
        "Glob" => input.get("pattern").and_then(|v| v.as_str()).map(|p| format!("\"{}\"", p)),
        "Read" | "Write" | "Edit" => input.get("file_path").and_then(|v| v.as_str()).map(shorten_path),
        "Bash" => input.get("command").and_then(|v| v.as_str()).map(|c| {
            if c.len() > 80 { format!("{}...", &c[..77]) } else { c.to_string() }
        }),
        "Task" => input.get("subagent_type").and_then(|v| v.as_str()).map(String::from),
        "WebSearch" => input.get("query").and_then(|v| v.as_str()).map(|q| format!("\"{}\"", q)),
        _ => None,
    }
}

fn shorten_path(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 2 { p.to_string() } else { format!(".../{}", parts[parts.len()-2..].join("/")) }
}

fn extract_last_status_text(messages: &[ParsedMessage]) -> Option<String> {
    let start = messages.len().saturating_sub(4);
    for msg in &messages[start..] {
        if msg.is_interrupted { return Some("Tool interrupted".into()); }
    }
    let last = messages.last()?;
    if last.role == "user" {
        let lower = last.text_content.to_lowercase();
        if lower.contains("interrupted by user") || lower.contains("request interrupted") {
            return Some("Interrupted".into());
        }
    }
    if last.role == "assistant" && !last.tool_uses.is_empty() && !last.has_question {
        if !is_recently_active(messages) { return Some("Interrupted".into()); }
    }
    None
}

fn extract_error_message(messages: &[ParsedMessage]) -> String {
    for msg in messages.iter().rev().take(5) {
        if msg.has_error {
            let lower = msg.text_content.to_lowercase();
            if let Some(pos) = lower.find("api error:") {
                let snippet = &msg.text_content[pos..msg.text_content.len().min(pos + 100)];
                return snippet.to_string();
            }
            return "Tool interrupted".into();
        }
    }
    "An error occurred".into()
}

fn detect_git_branch_from_messages(messages: &[ParsedMessage]) -> Option<String> {
    for msg in messages.iter().rev() {
        if let Some(gb) = &msg.git_branch {
            if gb != "HEAD" { return Some(gb.clone()); }
        }
    }
    None
}

/// Derive the workspace path from the encoded project directory name.
/// e.g. ~/.claude/projects/-Users-alice-myproject/session.jsonl -> /Users/alice/myproject
fn extract_workspace_path(file_path: &Path) -> Option<String> {
    let components: Vec<_> = file_path.components().collect();
    let projects_idx = components.iter().position(|c| {
        c.as_os_str() == "projects"
    })?;
    let encoded = components.get(projects_idx + 1)?.as_os_str().to_str()?;
    Some(decode_project_dir_name(encoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_project_dir_name_basic() {
        assert_eq!(decode_project_dir_name("-Users-alice-myproject"), "/Users/alice/myproject");
    }

    #[test]
    fn strip_markup_tags_removes_tags() {
        let input = "Hello <ide_opened_file>secret</ide_opened_file> world";
        let result = strip_markup_tags(input);
        assert_eq!(result, "Hello  world");
    }

    #[test]
    fn extract_title_uses_first_user_message() {
        let msgs = vec![ParsedMessage {
            role: "user".into(),
            text_content: "Fix the authentication bug".into(),
            tool_uses: vec![],
            timestamp: None,
            git_branch: None,
            has_error: false,
            is_interrupted: false,
            has_question: false,
            is_rate_limited: false,
            rate_limit_reset_display: None,
            rate_limit_reset_time: None,
            tool_result_hint: None,
        }];
        assert_eq!(extract_title(&msgs), "Fix the authentication bug");
    }

    #[test]
    fn detect_status_todo_when_no_assistant() {
        let msgs = vec![ParsedMessage {
            role: "user".into(),
            text_content: "Hello".into(),
            tool_uses: vec![],
            timestamp: None,
            git_branch: None,
            has_error: false, is_interrupted: false, has_question: false,
            is_rate_limited: false, rate_limit_reset_display: None,
            rate_limit_reset_time: None, tool_result_hint: None,
        }];
        assert!(matches!(detect_status(&msgs, &[]), ConversationStatus::Todo));
    }

    #[test]
    fn is_excluded_detects_temp_dirs() {
        assert!(is_excluded_project_dir("-private-var-folders-abc").is_some());
        assert!(is_excluded_project_dir("-Users-alice-myproject").is_none());
    }
}
```

- [ ] **Step 2: Add chrono dependency to Cargo.toml**

Add to `[dependencies]` in `src-tauri/Cargo.toml`:

```toml
chrono = { version = "0.4", features = ["serde"] }
```

- [ ] **Step 3: Run tests**

```bash
cargo test --manifest-path src-tauri/Cargo.toml parser
```

Expected: all 5 parser tests pass.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/parser.rs src-tauri/Cargo.toml
git commit -m "feat: add Rust JSONL parser core" -- src-tauri/src/parser.rs src-tauri/Cargo.toml
```

---

## Task 6: Rust file watcher (src-tauri/src/watcher.rs)

**Files:**
- Create: `src-tauri/src/watcher.rs`

- [ ] **Step 1: Create watcher.rs**

```rust
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use notify_debouncer_mini::{new_debouncer, DebouncedEvent};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use tokio::sync::mpsc as tokio_mpsc;

pub enum WatchEvent {
    Changed(PathBuf),
    Deleted(PathBuf),
}

/// Spawn a background thread that watches `base_path` recursively.
/// Sends `WatchEvent` to the returned channel.
/// Debounces bursts with a 200ms stability window.
pub fn start(base_path: PathBuf) -> tokio_mpsc::UnboundedReceiver<WatchEvent> {
    let (tx, rx) = tokio_mpsc::unbounded_channel::<WatchEvent>();

    std::thread::spawn(move || {
        let (debounce_tx, debounce_rx) = mpsc::channel::<Result<Vec<DebouncedEvent>, _>>();

        let mut debouncer = match new_debouncer(Duration::from_millis(200), debounce_tx) {
            Ok(d) => d,
            Err(e) => { eprintln!("van-claude: failed to create debouncer: {e}"); return; }
        };

        if let Err(e) = debouncer.watcher().watch(&base_path, RecursiveMode::Recursive) {
            eprintln!("van-claude: failed to watch {:?}: {e}", base_path);
            return;
        }

        eprintln!("van-claude: watching {:?}", base_path);

        for result in debounce_rx {
            let events = match result {
                Ok(events) => events,
                Err(errors) => { for e in errors { eprintln!("van-claude: watch error: {e}"); } continue; }
            };

            for event in events {
                let path = event.path.clone();
                // Only care about .jsonl files; ignore subagent files
                let path_str = path.to_string_lossy();
                if !path_str.ends_with(".jsonl") { continue; }
                if path_str.contains("/subagents/") || path_str.contains("\\subagents\\") { continue; }

                let watch_event = match event.kind {
                    notify::EventKind::Remove(_) => WatchEvent::Deleted(path),
                    _ => WatchEvent::Changed(path),
                };

                let _ = tx.send(watch_event);
            }
        }
    });

    rx
}
```

- [ ] **Step 2: Verify it compiles (no unit test for watcher -- filesystem dependent)**

```bash
cargo build --manifest-path src-tauri/Cargo.toml 2>&1 | grep -E "error|warning: unused"
```

Expected: no `error` lines.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/watcher.rs
git commit -m "feat: add Rust file watcher with 200ms debounce" -- src-tauri/src/watcher.rs
```

---

## Task 7: Rust commands + main.rs wiring

**Files:**
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/main.rs`

- [ ] **Step 1: Create commands.rs**

```rust
use tauri::{AppHandle, Manager, State};
use crate::config;
use crate::state::SharedState;
use crate::types::{Config, Conversation, ConversationStatus, IndexingProgress, ProjectManifest};

type CmdResult<T> = Result<T, String>;

#[tauri::command]
pub fn get_config(state: State<'_, SharedState>) -> Config {
    config::load()
}

#[tauri::command]
pub fn set_config(app: AppHandle, key: String, value: serde_json::Value) -> CmdResult<()> {
    let mut cfg = config::load();
    match key.as_str() {
        "theme"                      => { cfg.theme = value.as_str().unwrap_or("auto").to_string(); }
        "showTaskDescription"        => { cfg.show_task_description = value.as_bool().unwrap_or(true); }
        "showTaskLatest"             => { cfg.show_task_latest = value.as_bool().unwrap_or(true); }
        "showTaskGitBranch"          => { cfg.show_task_git_branch = value.as_bool().unwrap_or(true); }
        "enableSummarization"        => { cfg.enable_summarization = value.as_bool().unwrap_or(false); }
        "claudeCodePath"             => { cfg.claude_code_path = value.as_str().unwrap_or("~/.claude").to_string(); }
        "autoRestartAfterRateLimit"  => { cfg.auto_restart_after_rate_limit = value.as_bool().unwrap_or(false); }
        _ => return Err(format!("Unknown config key: {key}")),
    }
    config::save(&cfg).map_err(|e| e.to_string())?;
    app.emit("van-claude://settings-updated", &cfg).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn move_conversation(app: AppHandle, state: State<'_, SharedState>, id: String, new_status: String) -> CmdResult<()> {
    let status: ConversationStatus = serde_json::from_str(&format!("\"{}\"", new_status))
        .map_err(|_| format!("Invalid status: {new_status}"))?;
    let mut st = state.lock().map_err(|e| e.to_string())?;
    st.move_conversation(&id, status);
    let _ = st.flush();
    if let Some(conv) = st.get(&id).cloned() {
        app.emit("van-claude://conversation-updated", &conv).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn search_conversations(state: State<'_, SharedState>, query: String) -> Vec<String> {
    let st = state.lock().unwrap_or_else(|e| e.into_inner());
    st.search(&query)
}

#[tauri::command]
pub fn get_projects() -> Vec<ProjectManifest> {
    let cfg = config::load();
    let claude_path = resolve_claude_path(&cfg.claude_code_path);
    let projects_path = claude_path.join("projects");
    if !projects_path.exists() { return vec![]; }

    let Ok(entries) = std::fs::read_dir(&projects_path) else { return vec![]; };
    let mut manifest = vec![];
    for entry in entries.flatten() {
        if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; }
        let name = entry.file_name().to_string_lossy().to_string();
        let excluded = crate::parser::is_excluded_project_dir(&name);
        let dir = entry.path();
        let file_count = std::fs::read_dir(&dir)
            .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".jsonl")).count())
            .unwrap_or(0);
        if file_count == 0 { continue; }
        let decoded = crate::parser::decode_project_dir_name(&name);
        let display_name = decoded.split('/').filter(|s| !s.is_empty()).last().unwrap_or(&name).to_string();
        manifest.push(ProjectManifest {
            encoded_path: name,
            decoded_path: Some(decoded),
            name: display_name,
            file_count,
            enabled: excluded.is_none(),
            auto_excluded: excluded.is_some(),
            exclude_reason: excluded,
        });
    }
    manifest
}

#[tauri::command]
pub async fn open_in_terminal(workspace_path: String, session_id: String) -> CmdResult<()> {
    let resume_cmd = format!("claude --resume {}", session_id);
    #[cfg(target_os = "macos")]
    {
        let cwd = workspace_path.replace('\'', "'\\''");
        let script = format!("tell application \"Terminal\" to do script \"cd '{}' && {}\"", cwd, resume_cmd);
        std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        let shell_cmd = format!("{}; exec bash", resume_cmd);
        let tried = [
            ("gnome-terminal", vec!["--", "bash", "-c", &shell_cmd]),
            ("konsole", vec!["-e", "bash", "-c", &shell_cmd]),
            ("xterm", vec!["-e", "bash", "-c", &shell_cmd]),
        ];
        for (cmd, args) in &tried {
            if std::process::Command::new(cmd).args(args).current_dir(&workspace_path).spawn().is_ok() {
                return Ok(());
            }
        }
        return Err("No supported terminal found".into());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("wt")
            .args(["-d", &workspace_path, "cmd", "/k", &resume_cmd])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn open_in_editor(workspace_path: String, editor: String) -> CmdResult<()> {
    std::process::Command::new(&editor)
        .arg(&workspace_path)
        .spawn()
        .map_err(|e| format!("Failed to open {editor}: {e}"))?;
    Ok(())
}

pub fn resolve_claude_path(config_path: &str) -> std::path::PathBuf {
    let expanded = if config_path.starts_with('~') {
        let home = dirs::home_dir().unwrap_or_default();
        home.join(&config_path[2..])
    } else {
        std::path::PathBuf::from(config_path)
    };
    expanded
}

/// Run a full scan and emit results to all windows.
pub async fn run_refresh(app: AppHandle, state: SharedState) {
    let cfg = config::load();
    let claude_path = resolve_claude_path(&cfg.claude_code_path);
    let projects_path = claude_path.join("projects");

    let _ = app.emit("van-claude://indexing-progress", &IndexingProgress {
        phase: "discovery".into(), total_projects: 0, scanned_projects: 0,
        total_files: 0, scanned_files: 0, current_project: None,
    });

    let Ok(entries) = std::fs::read_dir(&projects_path) else {
        let _ = app.emit("van-claude://indexing-progress", &IndexingProgress {
            phase: "complete".into(), total_projects: 0, scanned_projects: 0,
            total_files: 0, scanned_files: 0, current_project: None,
        });
        return;
    };

    let dirs: Vec<_> = entries.flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| crate::parser::is_excluded_project_dir(&e.file_name().to_string_lossy()).is_none())
        .collect();

    let total_projects = dirs.len();
    let mut scanned_projects = 0;
    let mut all_conversations: Vec<Conversation> = vec![];

    for dir_entry in &dirs {
        let project_name = dir_entry.file_name().to_string_lossy().to_string();
        let decoded = crate::parser::decode_project_dir_name(&project_name);
        let display = decoded.split('/').filter(|s| !s.is_empty()).last().unwrap_or(&project_name).to_string();

        let _ = app.emit("van-claude://indexing-progress", &IndexingProgress {
            phase: "scanning".into(),
            total_projects,
            scanned_projects,
            total_files: 0, scanned_files: 0,
            current_project: Some(display),
        });

        let Ok(files) = std::fs::read_dir(dir_entry.path()) else { continue };
        let jsonl_files: Vec<_> = files.flatten()
            .filter(|f| f.file_name().to_string_lossy().ends_with(".jsonl"))
            .collect();

        let mut project_convs: Vec<Conversation> = vec![];
        for file in &jsonl_files {
            if let Some(conv) = crate::parser::parse_file(&file.path()) {
                project_convs.push(conv);
            }
            tokio::task::yield_now().await;
        }

        {
            let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
            let overrides = st.load_overrides();
            for conv in &mut project_convs {
                st.upsert(conv.clone());
            }
            st.apply_overrides(&overrides);
        }

        let _ = app.emit("van-claude://conversations-updated", {
            let st = state.lock().unwrap_or_else(|e| e.into_inner());
            st.get_all()
        });

        all_conversations.extend(project_convs);
        scanned_projects += 1;
    }

    let _ = app.emit("van-claude://indexing-progress", &IndexingProgress {
        phase: "complete".into(),
        total_projects, scanned_projects,
        total_files: all_conversations.len(), scanned_files: all_conversations.len(),
        current_project: None,
    });
}
```

- [ ] **Step 2: Rewrite main.rs to wire everything**

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod types;
mod config;
mod state;
mod parser;
mod watcher;
mod commands;

use commands::*;
use state::new_shared;

#[tokio::main]
async fn main() {
    let shared_state = new_shared();
    let state_for_watcher = shared_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(shared_state.clone())
        .invoke_handler(tauri::generate_handler![
            get_config,
            set_config,
            move_conversation,
            search_conversations,
            get_projects,
            open_in_terminal,
            open_in_editor,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let state_clone = shared_state.clone();

            // Start file watcher
            let cfg = config::load();
            let claude_path = resolve_claude_path(&cfg.claude_code_path);
            let projects_path = claude_path.join("projects");

            if projects_path.exists() {
                let mut rx = watcher::start(projects_path);
                let watch_app = app_handle.clone();
                let watch_state = state_for_watcher.clone();

                tokio::spawn(async move {
                    while let Some(event) = rx.recv().await {
                        match event {
                            watcher::WatchEvent::Changed(path) => {
                                if let Some(conv) = parser::parse_file(&path) {
                                    {
                                        let mut st = watch_state.lock().unwrap_or_else(|e| e.into_inner());
                                        st.upsert(conv.clone());
                                    }
                                    let _ = watch_app.emit("van-claude://conversation-updated", &conv);
                                }
                            }
                            watcher::WatchEvent::Deleted(path) => {
                                let id = path.file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                if !id.is_empty() {
                                    let mut st = watch_state.lock().unwrap_or_else(|e| e.into_inner());
                                    st.remove(&id);
                                    drop(st);
                                    let _ = watch_app.emit("van-claude://conversations-removed", vec![id]);
                                }
                            }
                        }
                    }
                });
            }

            // Listen for frontend 'refresh' command via a dedicated Tauri command
            // (wired through invoke_handler above -- run_refresh is called by 'refresh' command)
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: Add refresh command to commands.rs**

Add at the end of `commands.rs`:

```rust
#[tauri::command]
pub async fn refresh(app: AppHandle, state: State<'_, SharedState>) -> CmdResult<()> {
    let state_clone = state.inner().clone();
    run_refresh(app, state_clone).await;
    Ok(())
}
```

Add `refresh` to the `generate_handler!` macro in `main.rs`.

- [ ] **Step 4: Build to verify no errors**

```bash
cargo build --manifest-path src-tauri/Cargo.toml 2>&1 | grep "^error"
```

Expected: no output (no errors).

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/main.rs
git commit -m "feat: add Tauri commands and wire backend" -- src-tauri/src/commands.rs src-tauri/src/main.rs
```

---

## Task 8: Svelte types, store, and IPC

**Files:**
- Create: `ui/src/types.ts`
- Create: `ui/src/store.ts`
- Create: `ui/src/ipc.ts`

- [ ] **Step 1: Create ui/src/types.ts**

```typescript
export type ConversationStatus =
  | 'todo' | 'needs-input' | 'in-progress' | 'in-review'
  | 'done' | 'cancelled' | 'archived';

export type ConversationCategory =
  | 'user-story' | 'bug' | 'feature' | 'improvement' | 'task';

export interface Agent {
  id: string;
  name: string;
  avatar: string;
  isActive: boolean;
}

export interface SidechainStep {
  status: 'running' | 'completed' | 'failed' | 'idle';
  toolName?: string;
}

export interface LastActivity {
  toolName: string;
  summary?: string;
  outputHint?: string;
  status: 'running' | 'completed' | 'failed';
}

export interface Conversation {
  id: string;
  title: string;
  description: string;
  category: ConversationCategory;
  status: ConversationStatus;
  previousStatus?: ConversationStatus;
  lastMessage: string;
  agents: Agent[];
  gitBranch?: string;
  hasError: boolean;
  errorMessage?: string;
  isInterrupted: boolean;
  hasQuestion: boolean;
  isRateLimited: boolean;
  rateLimitResetDisplay?: string;
  rateLimitResetTime?: string;
  sidechainSteps?: SidechainStep[];
  lastActivity?: LastActivity;
  lastStatusText?: string;
  createdAt: string;
  updatedAt: string;
  filePath?: string;
  workspacePath?: string;
  worktreeName?: string;
  provider: string;
}

export interface ProjectManifest {
  encodedPath: string;
  decodedPath?: string;
  name: string;
  fileCount: number;
  enabled: boolean;
  autoExcluded: boolean;
  excludeReason?: string;
}

export interface IndexingProgress {
  phase: 'discovery' | 'scanning' | 'complete';
  totalProjects: number;
  scannedProjects: number;
  totalFiles: number;
  scannedFiles: number;
  currentProject?: string;
}

export interface Config {
  claudeCodePath: string;
  showTaskDescription: boolean;
  showTaskLatest: boolean;
  showTaskGitBranch: boolean;
  enableSummarization: boolean;
  imageGenerationApi: string;
  autoRestartAfterRateLimit: boolean;
  theme: string;
}

export const DEFAULT_CONFIG: Config = {
  claudeCodePath: '~/.claude',
  showTaskDescription: true,
  showTaskLatest: true,
  showTaskGitBranch: true,
  enableSummarization: false,
  imageGenerationApi: 'none',
  autoRestartAfterRateLimit: false,
  theme: 'auto',
};
```

- [ ] **Step 2: Create ui/src/store.ts**

```typescript
import { writable, get } from 'svelte/store';
import type { Conversation, Config, IndexingProgress, ProjectManifest } from './types';
import { DEFAULT_CONFIG } from './types';

export const conversations    = writable<Conversation[]>([]);
export const config           = writable<Config>(DEFAULT_CONFIG);
export const indexing         = writable<IndexingProgress | null>(null);
export const searchResults    = writable<string[] | null>(null);
export const projects         = writable<ProjectManifest[]>([]);

/** Insert or replace a single conversation in the store. */
export function upsertConversation(conv: Conversation): void {
  conversations.update(list => {
    const idx = list.findIndex(c => c.id === conv.id);
    if (idx >= 0) {
      const updated = [...list];
      updated[idx] = conv;
      return updated;
    }
    return [conv, ...list];
  });
}

/** Remove conversations by ID. */
export function removeConversations(ids: string[]): void {
  const set = new Set(ids);
  conversations.update(list => list.filter(c => !set.has(c.id)));
}
```

- [ ] **Step 3: Create ui/src/ipc.ts**

```typescript
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { ConversationStatus, Config, Conversation, IndexingProgress } from './types';
import { conversations, config, indexing, searchResults, upsertConversation, removeConversations } from './store';

/** Register all Tauri event listeners. Call once on app mount. */
export async function initIpc(): Promise<void> {
  await listen<Conversation[]>('van-claude://conversations-updated', e => {
    conversations.set(e.payload);
  });

  await listen<Conversation>('van-claude://conversation-updated', e => {
    upsertConversation(e.payload);
  });

  await listen<string[]>('van-claude://conversations-removed', e => {
    removeConversations(e.payload);
  });

  await listen<IndexingProgress>('van-claude://indexing-progress', e => {
    indexing.set(e.payload);
    if (e.payload.phase === 'complete') {
      setTimeout(() => indexing.set(null), 1500);
    }
  });

  await listen<Config>('van-claude://settings-updated', e => {
    config.set(e.payload);
  });

  await listen<string>('van-claude://error', e => {
    console.error('van-claude backend error:', e.payload);
  });
}

// ── Commands ──────────────────────────────────────────────────────────

export const refresh = (): Promise<void> =>
  invoke('refresh');

export const moveConversation = (id: string, newStatus: ConversationStatus): Promise<void> =>
  invoke('move_conversation', { id, newStatus });

export const getConfig = (): Promise<Config> =>
  invoke('get_config');

export const setConfig = (key: string, value: unknown): Promise<void> =>
  invoke('set_config', { key, value });

export const search = (query: string): Promise<string[]> =>
  invoke('search_conversations', { query });

export const openInTerminal = (workspacePath: string, sessionId: string): Promise<void> =>
  invoke('open_in_terminal', { workspacePath, sessionId });

export const openInEditor = (workspacePath: string, editor: string): Promise<void> =>
  invoke('open_in_editor', { workspacePath, editor });
```

- [ ] **Step 4: Verify TypeScript compiles**

```bash
cd ui && npm run check 2>&1 | tail -10
```

Expected: no errors (warnings OK).

- [ ] **Step 5: Commit**

```bash
git add ui/src/types.ts ui/src/store.ts ui/src/ipc.ts
git commit -m "feat: add Svelte types, store, and IPC layer" -- ui/src/types.ts ui/src/store.ts ui/src/ipc.ts
```

---

## Task 9: Svelte App.svelte + Board + Column + Card

**Files:**
- Modify: `ui/src/App.svelte`
- Create: `ui/src/components/Board.svelte`
- Create: `ui/src/components/Column.svelte`
- Create: `ui/src/components/Card.svelte`
- Create: `ui/src/styles/tokens.css`
- Create: `ui/src/styles/global.css`

- [ ] **Step 1: Create ui/src/styles/tokens.css**

```css
:root {
  --bg-base:       #1e1e1e;
  --bg-surface:    #252526;
  --bg-card:       #2d2d30;
  --bg-hover:      #3e3e42;
  --text-primary:  #cccccc;
  --text-secondary:#9d9d9d;
  --text-muted:    #6b6b6b;
  --border:        #454545;
  --accent:        #0e639c;
  --accent-hover:  #1177bb;
  --error:         #f48771;
  --warning:       #cca700;
  --success:       #4ec9b0;
  --radius:        6px;
  --gap:           12px;
}

[data-theme="light"] {
  --bg-base:       #f3f3f3;
  --bg-surface:    #ffffff;
  --bg-card:       #ffffff;
  --bg-hover:      #e8e8e8;
  --text-primary:  #1e1e1e;
  --text-secondary:#6e6e6e;
  --text-muted:    #9e9e9e;
  --border:        #d4d4d4;
  --accent:        #0078d4;
  --accent-hover:  #106ebe;
}
```

- [ ] **Step 2: Create ui/src/styles/global.css**

```css
@import './tokens.css';

*, *::before, *::after { box-sizing: border-box; margin: 0; padding: 0; }

body {
  background: var(--bg-base);
  color: var(--text-primary);
  font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
  font-size: 13px;
  overflow: hidden;
  height: 100vh;
}

#app { height: 100vh; display: flex; flex-direction: column; }

::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: var(--bg-base); }
::-webkit-scrollbar-thumb { background: var(--border); border-radius: 4px; }
```

- [ ] **Step 3: Rewrite ui/src/App.svelte**

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { initIpc, refresh, getConfig } from './ipc';
  import { config } from './store';
  import Board from './components/Board.svelte';
  import Toolbar from './components/Toolbar.svelte';
  import IndexingProgress from './components/IndexingProgress.svelte';
  import './styles/global.css';

  let ready = false;

  onMount(async () => {
    await initIpc();
    const cfg = await getConfig();
    config.set(cfg);
    applyTheme(cfg.theme);
    await refresh();
    ready = true;
  });

  function applyTheme(theme: string) {
    const resolved = theme === 'auto'
      ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark')
      : theme;
    document.documentElement.setAttribute('data-theme', resolved);
  }
</script>

<div id="app-shell">
  <Toolbar />
  <IndexingProgress />
  {#if ready}
    <Board />
  {:else}
    <div class="loading">Loading...</div>
  {/if}
</div>

<style>
  #app-shell { display: flex; flex-direction: column; height: 100vh; overflow: hidden; }
  .loading { display: flex; align-items: center; justify-content: center; flex: 1; color: var(--text-muted); }
</style>
```

- [ ] **Step 4: Create ui/src/components/Board.svelte**

```svelte
<script lang="ts">
  import { conversations } from '../store';
  import Column from './Column.svelte';
  import type { ConversationStatus } from '../types';

  const COLUMNS: { id: ConversationStatus; label: string }[] = [
    { id: 'todo',        label: 'To Do' },
    { id: 'needs-input', label: 'Needs Input' },
    { id: 'in-progress', label: 'In Progress' },
    { id: 'in-review',   label: 'In Review' },
    { id: 'done',        label: 'Done' },
    { id: 'cancelled',   label: 'Cancelled' },
  ];
</script>

<div class="board">
  {#each COLUMNS as col (col.id)}
    <Column
      status={col.id}
      label={col.label}
      items={$conversations.filter(c => c.status === col.id)}
    />
  {/each}
</div>

<style>
  .board {
    display: flex;
    flex: 1;
    gap: var(--gap);
    padding: var(--gap);
    overflow-x: auto;
    overflow-y: hidden;
  }
</style>
```

- [ ] **Step 5: Create ui/src/components/Column.svelte**

```svelte
<script lang="ts">
  import { dndzone } from 'svelte-dnd-action';
  import { moveConversation } from '../ipc';
  import { upsertConversation } from '../store';
  import Card from './Card.svelte';
  import type { Conversation, ConversationStatus } from '../types';

  export let status: ConversationStatus;
  export let label: string;
  export let items: Conversation[];

  // svelte-dnd-action requires items with an 'id' field -- Conversation has 'id'.
  function handleDnd(e: CustomEvent<{ items: Conversation[] }>) {
    items = e.detail.items;
  }

  async function handleDrop(e: CustomEvent<{ items: Conversation[] }>) {
    items = e.detail.items;
    for (const item of items) {
      if (item.status !== status) {
        await moveConversation(item.id, status);
        upsertConversation({ ...item, status });
      }
    }
  }
</script>

<div class="column">
  <h3 class="column-header">{label} <span class="count">{items.length}</span></h3>
  <div
    class="column-body"
    use:dndzone={{ items, flipDurationMs: 150 }}
    on:consider={handleDnd}
    on:finalize={handleDrop}
  >
    {#each items as item (item.id)}
      <Card conversation={item} />
    {/each}
  </div>
</div>

<style>
  .column {
    display: flex;
    flex-direction: column;
    min-width: 220px;
    width: 220px;
    background: var(--bg-surface);
    border-radius: var(--radius);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .column-header {
    padding: 8px 12px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-secondary);
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .count {
    background: var(--bg-hover);
    border-radius: 10px;
    padding: 1px 6px;
    font-size: 10px;
  }
  .column-body {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 40px;
  }
</style>
```

- [ ] **Step 6: Create ui/src/components/Card.svelte**

```svelte
<script lang="ts">
  import { openInTerminal, openInEditor } from '../ipc';
  import type { Conversation } from '../types';

  export let conversation: Conversation;

  function statusIcon(c: Conversation): string {
    if (c.hasError) return '❌';
    if (c.isRateLimited) return '⏳';
    if (c.hasQuestion) return '❓';
    if (c.isInterrupted) return '⏸';
    return '';
  }

  async function open() {
    if (conversation.workspacePath && conversation.id) {
      await openInTerminal(conversation.workspacePath, conversation.id);
    }
  }
</script>

<div class="card" class:has-error={conversation.hasError} role="button" tabindex="0"
     on:dblclick={open} on:keydown={e => e.key === 'Enter' && open()}>
  <div class="card-title">
    {#if statusIcon(conversation)}<span class="status-icon">{statusIcon(conversation)}</span>{/if}
    {conversation.title}
  </div>
  {#if conversation.description}
    <div class="card-desc">{conversation.description}</div>
  {/if}
  {#if conversation.gitBranch}
    <div class="card-branch">{conversation.gitBranch}</div>
  {/if}
  {#if conversation.lastActivity}
    <div class="card-activity">
      <span class="activity-tool">{conversation.lastActivity.toolName}</span>
      {#if conversation.lastActivity.summary}
        <span class="activity-summary">{conversation.lastActivity.summary}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 8px 10px;
    cursor: grab;
    user-select: none;
    transition: background 0.1s;
  }
  .card:hover { background: var(--bg-hover); }
  .card.has-error { border-left: 3px solid var(--error); }
  .card-title { font-size: 12px; font-weight: 500; color: var(--text-primary); display: flex; gap: 4px; align-items: flex-start; }
  .status-icon { flex-shrink: 0; }
  .card-desc { font-size: 11px; color: var(--text-secondary); margin-top: 4px; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; }
  .card-branch { font-size: 10px; color: var(--text-muted); margin-top: 4px; font-family: monospace; }
  .card-activity { font-size: 10px; color: var(--text-muted); margin-top: 4px; display: flex; gap: 4px; }
  .activity-tool { font-weight: 600; color: var(--accent); }
  .activity-summary { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
```

- [ ] **Step 7: Verify no TS/Svelte errors**

```bash
cd ui && npm run check 2>&1 | tail -15
```

Expected: 0 errors.

- [ ] **Step 8: Commit**

```bash
git add ui/src/App.svelte ui/src/components/ ui/src/styles/
git commit -m "feat: add Svelte Board, Column, Card components" -- ui/src/App.svelte ui/src/components/ ui/src/styles/
```

---

## Task 10: Toolbar, SearchBar, SettingsPanel, IndexingProgress

**Files:**
- Create: `ui/src/components/Toolbar.svelte`
- Create: `ui/src/components/SearchBar.svelte`
- Create: `ui/src/components/SettingsPanel.svelte`
- Create: `ui/src/components/IndexingProgress.svelte`

- [ ] **Step 1: Create ui/src/components/IndexingProgress.svelte**

```svelte
<script lang="ts">
  import { indexing } from '../store';
</script>

{#if $indexing}
  <div class="progress-bar-wrap">
    <div class="progress-label">
      {#if $indexing.phase === 'discovery'}
        Discovering projects...
      {:else if $indexing.phase === 'scanning'}
        Scanning {$indexing.currentProject ?? ''} ({$indexing.scannedProjects}/{$indexing.totalProjects})
      {:else}
        Done
      {/if}
    </div>
    {#if $indexing.totalProjects > 0}
      <div class="bar">
        <div class="fill" style="width: {Math.round($indexing.scannedProjects / $indexing.totalProjects * 100)}%"></div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .progress-bar-wrap {
    padding: 4px 12px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .progress-label { font-size: 11px; color: var(--text-muted); white-space: nowrap; }
  .bar { flex: 1; height: 3px; background: var(--border); border-radius: 2px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); transition: width 0.3s; }
</style>
```

- [ ] **Step 2: Create ui/src/components/SearchBar.svelte**

```svelte
<script lang="ts">
  import { search } from '../ipc';
  import { searchResults } from '../store';

  let query = '';
  let timer: ReturnType<typeof setTimeout>;

  function onInput() {
    clearTimeout(timer);
    if (!query.trim()) { searchResults.set(null); return; }
    timer = setTimeout(async () => {
      const ids = await search(query);
      searchResults.set(ids);
    }, 300);
  }

  function clear() { query = ''; searchResults.set(null); }
</script>

<div class="search-bar">
  <input type="text" bind:value={query} on:input={onInput} placeholder="Search conversations..." />
  {#if query}<button on:click={clear}>x</button>{/if}
</div>

<style>
  .search-bar { display: flex; align-items: center; gap: 4px; padding: 4px 8px; background: var(--bg-surface); border-bottom: 1px solid var(--border); }
  input { flex: 1; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); color: var(--text-primary); padding: 4px 8px; font-size: 12px; outline: none; }
  input:focus { border-color: var(--accent); }
  button { background: none; border: none; color: var(--text-muted); cursor: pointer; font-size: 14px; padding: 2px 4px; }
</style>
```

- [ ] **Step 3: Create ui/src/components/Toolbar.svelte**

```svelte
<script lang="ts">
  import { refresh } from '../ipc';
  import { config, searchResults } from '../store';
  import { setConfig } from '../ipc';
  import SearchBar from './SearchBar.svelte';
  import SettingsPanel from './SettingsPanel.svelte';

  let showSearch = false;
  let showSettings = false;

  async function cycleTheme() {
    const current = $config.theme;
    const next = current === 'dark' ? 'light' : current === 'light' ? 'auto' : 'dark';
    await setConfig('theme', next);
    const resolved = next === 'auto'
      ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark') : next;
    document.documentElement.setAttribute('data-theme', resolved);
  }
</script>

<div class="toolbar">
  <span class="brand">van-claude</span>
  <div class="actions">
    <button title="Search" on:click={() => { showSearch = !showSearch; if (!showSearch) searchResults.set(null); }}>
      🔍
    </button>
    <button title="Refresh" on:click={() => refresh()}>↻</button>
    <button title="Theme" on:click={cycleTheme}>
      {#if $config.theme === 'dark'}🌙{:else if $config.theme === 'light'}☀️{:else}⚙️{/if}
    </button>
    <button title="Settings" on:click={() => showSettings = !showSettings}>⚙</button>
  </div>
</div>

{#if showSearch}<SearchBar />{/if}
{#if showSettings}<SettingsPanel on:close={() => showSettings = false} />{/if}

<style>
  .toolbar { display: flex; align-items: center; justify-content: space-between; padding: 6px 12px; background: var(--bg-surface); border-bottom: 1px solid var(--border); }
  .brand { font-weight: 700; font-size: 13px; color: var(--text-primary); }
  .actions { display: flex; gap: 4px; }
  button { background: none; border: none; color: var(--text-secondary); cursor: pointer; padding: 4px 6px; border-radius: 4px; font-size: 14px; }
  button:hover { background: var(--bg-hover); color: var(--text-primary); }
</style>
```

- [ ] **Step 4: Create ui/src/components/SettingsPanel.svelte**

```svelte
<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { config } from '../store';
  import { setConfig } from '../ipc';

  const dispatch = createEventDispatcher();

  async function update(key: string, value: unknown) {
    await setConfig(key, value);
  }
</script>

<div class="panel">
  <div class="panel-header">
    <span>Settings</span>
    <button on:click={() => dispatch('close')}>x</button>
  </div>
  <div class="panel-body">
    <label>
      <input type="checkbox" checked={$config.showTaskDescription}
        on:change={e => update('showTaskDescription', e.currentTarget.checked)} />
      Show task description
    </label>
    <label>
      <input type="checkbox" checked={$config.showTaskLatest}
        on:change={e => update('showTaskLatest', e.currentTarget.checked)} />
      Show latest activity
    </label>
    <label>
      <input type="checkbox" checked={$config.showTaskGitBranch}
        on:change={e => update('showTaskGitBranch', e.currentTarget.checked)} />
      Show git branch
    </label>
    <label class="text-field">
      Claude Code path
      <input type="text" value={$config.claudeCodePath}
        on:change={e => update('claudeCodePath', e.currentTarget.value)} />
    </label>
  </div>
</div>

<style>
  .panel { position: absolute; right: 12px; top: 40px; z-index: 100; background: var(--bg-surface); border: 1px solid var(--border); border-radius: var(--radius); width: 280px; box-shadow: 0 4px 12px rgba(0,0,0,0.3); }
  .panel-header { display: flex; justify-content: space-between; align-items: center; padding: 8px 12px; border-bottom: 1px solid var(--border); font-weight: 600; font-size: 12px; }
  .panel-body { padding: 12px; display: flex; flex-direction: column; gap: 10px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--text-primary); cursor: pointer; }
  label.text-field { flex-direction: column; align-items: flex-start; gap: 4px; }
  input[type="text"] { width: 100%; background: var(--bg-card); border: 1px solid var(--border); border-radius: 4px; color: var(--text-primary); padding: 4px 8px; font-size: 12px; }
  button { background: none; border: none; color: var(--text-muted); cursor: pointer; font-size: 16px; }
</style>
```

- [ ] **Step 5: Verify no errors**

```bash
cd ui && npm run check 2>&1 | tail -10
```

- [ ] **Step 6: Commit**

```bash
git add ui/src/components/Toolbar.svelte ui/src/components/SearchBar.svelte ui/src/components/SettingsPanel.svelte ui/src/components/IndexingProgress.svelte
git commit -m "feat: add Toolbar, Search, Settings, IndexingProgress components" -- ui/src/components/
```

---

## Task 11: End-to-end smoke test

**Goal:** `npm run dev` opens a window, board loads, file changes trigger live updates.

- [ ] **Step 1: Run dev and confirm window opens**

```bash
npm run dev
```

Expected: native window opens with van-claude title; toolbar visible.

- [ ] **Step 2: Verify conversations load**

Confirm: indexing progress bar appears briefly, then conversations from `~/.claude/projects/` appear as cards in their respective columns.

- [ ] **Step 3: Verify live update**

In a terminal, append a line to any existing `.jsonl` file:

```bash
echo '{"type":"user","uuid":"test","timestamp":"2024-01-01T12:00:00Z","sessionId":"x","parentUuid":null,"isSidechain":false,"message":{"role":"user","content":[{"type":"text","text":"test live update"}]}}' >> ~/.claude/projects/$(ls ~/.claude/projects | head -1)/$(ls ~/.claude/projects/$(ls ~/.claude/projects | head -1) | head -1)
```

Expected: the corresponding card updates within ~300ms.

- [ ] **Step 4: Verify drag-drop persists**

Drag a card to a different column. Restart the app. Confirm the card is still in the moved column.

- [ ] **Step 5: Run cargo tests**

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Expected: all tests pass.

- [ ] **Step 6: Commit smoke test passing**

```bash
git add -A
git commit -m "feat: van-claude Tauri MVP -- kanban board live with Rust backend"
```

---

## Task 12: Delete reference files

Run only after Task 11 passes.

- [ ] **Step 1: Delete legacy directories**

```bash
git rm -r standalone/ src/platform/ src/providers/ src/services/ src/types/ website/ webview/ src/constants.ts src/extension.ts 2>/dev/null; git rm -r src/ 2>/dev/null || true
```

- [ ] **Step 2: Clean root package.json**

Remove from root `package.json`:
- `"main"`: extension entry point
- `"contributes"`, `"engines"`, `"activationEvents"`, `"extensionDependencies"` blocks
- `"bin"` pointing to standalone
- `"dependencies"`: `chokidar`, `ws`
- `"devDependencies"`: `@types/vscode`, `@types/ws`, `esbuild`

- [ ] **Step 3: Verify build still works**

```bash
cargo build --manifest-path src-tauri/Cargo.toml 2>&1 | grep "^error"
cd ui && npm run check 2>&1 | tail -5
```

Expected: no errors.

- [ ] **Step 4: Commit cleanup**

```bash
git commit -m "chore: delete VS Code extension and Node.js legacy code"
```

---

## Self-Review Checklist

**Spec coverage:**
- [x] Rust backend: watcher.rs, parser.rs, state.rs, config.rs, commands.rs -- covered in Tasks 1-7
- [x] Svelte frontend: store.ts, ipc.ts, all 7 components -- covered in Tasks 8-10
- [x] IPC events: conversations-updated, conversation-updated, conversations-removed, indexing-progress, settings-updated, error -- all wired in ipc.ts
- [x] IPC commands: refresh, move_conversation, get_config, set_config, search_conversations, open_in_terminal, open_in_editor, get_projects -- all in commands.rs
- [x] Startup sequence (spec Section 2) -- implemented in main.rs setup + run_refresh
- [x] manually_moved flag (spec state.rs section) -- Task 4
- [x] Persisted overrides survive restart -- Task 4 flush/load_overrides/apply_overrides
- [x] File deletion removes card -- watcher WatchEvent::Deleted path in main.rs
- [x] Success criteria 1-6 -- verified in Task 11

**Placeholder scan:** No TBD/TODO except `rate_limit_reset_time` computation (marked as phase 2, acceptable for MVP).

**Type consistency:** `ConversationStatus` variants in Rust (kebab-case JSON) match TypeScript literals. `moveConversation` command uses `new_status: String` in Rust and `newStatus` in TS invoke call -- consistent.
