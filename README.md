# ChuQin

![License](https://img.shields.io/badge/License-Apache2.0-green)

English | [简体中文](README_CN.md)

**ChuQin** is a local-first personal workbench centered on plain-text Markdown **ToDo** lists and directory-scoped **CLI Agent Chat**, built natively with Rust and NSH (zero Node.js dependency).

- **Plain-Text ToDo (`$CHUQIN_DIR/Todo/*.md`)**: Human-readable Markdown tasks compatible with Obsidian, iCloud, Google Drive, OneDrive, and Git—with workflow statuses (`active`, `waiting`, `paused`, `cancelled`, `done`) and shorthand quick-add (`!`, `@today`, `@waiting`, `due:YYYY-MM-DD`).
- **Directory-Scoped Chat & Aging GC**: Collaborate with local CLI Agents (`ACP`, `Antigravity`, `Claude Code`, `Codex`, `Gemini CLI`, `OpenCode`, or custom JSONL runners), write conclusions directly back into linked ToDo items, and manage disk retention with built-in session aging cleanup (`chuqin chat clean` & Settings GC).
- **Reusable Rust Libraries & CLI**: Cleanly separated workspace crates (`chuqin-core`, `chuqin-todo`, `chuqin-agent`, `chuqin-office`, `chuqin-forge`) powering both the desktop app and the `chuqin` CLI.

## Working Directory

ChuQin resolves `$CHUQIN_DIR` first. If unset, it reads `workdir` from `~/.config/chuqin/config.toml`:

```toml
workdir = "/Users/example/ChuQin"
```

If neither is configured, ChuQin falls back to the current user's home directory.

## Documentation

- **[CLI](./docs/cli/README.md)**: Command-line modules and usage.
- **[UI](./docs/ui/README.md)**: Native NSH desktop architecture and workflows.

## Developer Commands & macOS Dock Install

All workflows run through `cargo`:

- `cargo dev`: Launch native desktop app in hot-reload mode.
- `cargo dock` (or `cargo macos-install`): Package the macOS `.app` bundle, atomically install `~/Applications/ChuQin.app`, refresh its Dock slot in place, and open it. See [macOS installation docs](./docs/development/macos.md).
- `cargo check-all`: Run `rustfmt`, `clippy`, and `nsh check`.
- `cargo test-ui`: Run isolated end-to-end UI tests.
