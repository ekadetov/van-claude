# Quick Start

## Prerequisites

- [Rust](https://rustup.rs) (stable toolchain)
- [Node.js](https://nodejs.org) 18+
- [Claude Code](https://claude.ai/code) -- must have run at least once so `~/.claude/projects/` exists

## Setup

```bash
# Install UI build tools (one time)
cd ui && npm install && cd ..
```

## Run

```bash
npm run dev
```

Tauri builds the Rust backend and launches the Svelte UI automatically. The board loads all Claude Code conversations from `~/.claude/projects/`.

## Build

```bash
npm run build
```

Produces a signed app bundle in `src-tauri/target/release/bundle/`.

## The Board

Conversations appear as cards across six columns. Card placement updates automatically as Claude Code writes to its log files.

| Column | When |
|--------|------|
| To Do | Conversation started, no activity yet |
| Needs Input | Claude asked you a question |
| In Progress | Claude is actively working |
| In Review | Claude finished -- review the result |
| Done | Marked complete |
| Cancelled | Abandoned |

Drag cards between columns to override placement. That position is remembered even when the underlying file changes.

Double-click a card to resume the conversation in your terminal via `claude --resume`.

## Tests

```bash
npm test          # Rust unit tests (20 tests)
cd ui && npm run check   # Svelte type check
```
