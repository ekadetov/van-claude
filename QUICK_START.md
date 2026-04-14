# Quick Start

Get up and running with Van Claude in under 2 minutes.

## 1. Prerequisites

- [Rust + Cargo](https://rustup.rs) (stable toolchain)
- [Node.js](https://nodejs.org) 18 or later
- [Claude Code](https://claude.ai/code) installed and used at least once
  (Van Claude reads the conversation logs it creates at `~/.claude/projects/`)

## 2. Install Dependencies

```bash
# Install root dev dependencies
npm install

# Install UI dependencies
cd ui && npm install && cd ..
```

## 3. Run in Development Mode

```bash
npm run dev
```

This launches the Tauri window. The board loads all Claude Code conversations
found under `~/.claude/projects/` automatically.

## 4. The Board

Conversations appear as cards in six columns:

| Column | Meaning |
|--------|---------|
| **To Do** | Conversation created, no activity yet |
| **Needs Input** | Claude asked you a question |
| **In Progress** | Claude is actively working |
| **In Review** | Claude finished -- review the result |
| **Done** | Marked complete |
| **Cancelled** | Abandoned or cancelled |

Claude Code updates conversation files as you work. Van Claude watches those
files and moves cards automatically. You can also drag cards between columns
manually -- that placement is remembered even when files change.

## 5. Open a Conversation

Double-click any card to open that conversation in your terminal via
`claude --resume <session-id>`.

## 6. Search

Type in the search bar to filter cards by title, description, or git branch.
Results update as you type (300 ms debounce).

## 7. Settings

Click the gear icon in the toolbar to configure:

- **Claude Code path** -- where your conversation logs live (default: `~/.claude`)
- **Theme** -- dark / light / system
- **Editor** -- terminal command used when opening conversations
- **Show git branch** -- toggle the branch tag on each card

## 8. Build for Distribution

```bash
npm run build
```

The signed app bundle is written to `src-tauri/target/release/bundle/`.

---

Questions? Open an issue at [github.com/ekadetov/van-claude/issues](https://github.com/ekadetov/van-claude/issues).
