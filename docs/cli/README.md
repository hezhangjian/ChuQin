# ChuQin CLI

ChuQin CLI provides command-line capabilities outside of the desktop application for terminal usage, shell scripting, and AI Agent automation.

CLI shares the same root directory resolution as the desktop application (`$CHUQIN_DIR` -> `~/.config/chuqin/config.toml` -> `$HOME`).

## Examples

- `chuqin todo`: List tasks in "My Day" and overdue items.
- `chuqin todo add "Review evaluation metrics" --today --important`: Add a task directly into `$CHUQIN_DIR/Todo/Inbox.md`.
- `chuqin excel create "Project Tracker"`: Create `./Project Tracker.xlsx` in the current directory.
- `chuqin ppt create "Engineering Planning"`: Create `./Engineering Planning.pptx` in the current directory.
- `chuqin word create "Weekly Sync"`: Create `./Weekly Sync.docx` using your template.
- `chuqin version`: Show the installed ChuQin version.

## Command Modules

- **[excel](./excel.md)**: Commands for Excel workbook creation.
- **[gitcode](./gitcode.md)**: Commands for GitCode repository management.
- **[gitee](./gitee.md)**: Commands for Gitee repository management.
- **[outlook](./outlook.md)**: Commands for Outlook PST email backup.
- **[pdf](./pdf.md)**: Commands for PDF integrations.
- **[ppt](./ppt.md)**: Commands for PowerPoint deck creation.
- **[todo](./todo.md)**: Commands for plain-text Markdown ToDo management.
- **[word](./word.md)**: Commands for Word document creation.
