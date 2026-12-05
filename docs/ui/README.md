# ChuQin Native UI

ChuQin Desktop is built natively with **NSH 0.4.0** (`desktop/`) and focuses exclusively on two peer workflows: **ToDo (`待办`)** and **Chat (`聊天`)**.

## Shell Structure

- **Draggable 44pt Title Bar**: Sidebar toggle, `Mod+K` contextual search filter, and active `$CHUQIN_DIR` indicator.
- **Compact 64pt Icon Rail**: Top entries for `待办` (`Mod+1`) and `聊天` (`Mod+2`); bottom entry for `设置` (`Mod+,`).
- **228pt Secondary Navigator**: Switches between ToDo smart scopes / Markdown lists and Chat conversations.
- **Main Surface**:
  - **ToDo**: Shorthand quick-add bar (`!`, `@today`, `@waiting`, `@paused`, `due:YYYY-MM-DD`), workflow status filtering (`等待/暂缓`), list renaming, and an on-demand 332pt detail drawer with one-click handoff to Chat (`交给聊天推进`).
  - **Chat**: Directory-scoped CLI Agent conversations (`ACP`, `Antigravity`, `Claude Code`, `Codex`, `Gemini CLI`, `OpenCode`, or custom JSONL commands), per-chat engine switching, one-click writeback to linked ToDo (`写回来源待办…`), capture to new ToDo (`收进待办…`), fresh-context continuation fallback, and configurable session aging GC in Settings.
