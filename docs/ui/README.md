# ChuQin Native UI

ChuQin Desktop is built natively with **NSH 0.4.0** (`desktop/`) and focuses exclusively on two peer workflows: **ToDo (`待办`)** and **Chat (`聊天`)**.

## Shell Structure

- **Draggable 44pt Title Bar**: Sidebar toggle, `Mod+K` contextual search filter, and active `$CHUQIN_DIR` indicator.
- **Compact 64pt Icon Rail**: Top entries for `待办` (`Mod+1`) and `聊天` (`Mod+2`); bottom entry for `设置` (`Mod+,`).
- **228pt Secondary Navigator**: Switches between ToDo smart scopes / Markdown lists and Chat conversations.
- **Main Surface**:
  - **ToDo**: Quick-add input bar, task list, and an on-demand 332pt detail drawer with one-click handoff to Chat (`交给聊天推进`).
  - **Chat**: Directory-scoped CLI Agent conversations (`OpenCode`, `Claude Code`, or custom JSONL commands) with one-click capture back to ToDo (`收进待办…`).
