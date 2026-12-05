# AGENTS.md

## Project Overview

ChuQin is a pure Rust + NSH local-first personal workbench built around `$CHUQIN_DIR`, focusing on plain-text Markdown **ToDo** management and directory-scoped **CLI Agent Chat**.

The primary product surface is the native NSH desktop app (`desktop/`). The companion `chuqin` CLI (`cli/`) exposes terminal-friendly commands for ToDo, Office template creation, email archiving, and Git forge automation.

This repository is organized as a modular Cargo workspace:

- `crates/chuqin-core/`: zero-network core library for `$CHUQIN_DIR` context resolution, configuration, atomic file writes, and cross-process file locking.
- `crates/chuqin-todo/`: lossless plain-text Markdown ToDo parser, serializer, and store (`$CHUQIN_DIR/Todo/*.md`) supporting Obsidian-compatible statuses (`active`, `waiting`, `paused`, `cancelled`, `done`), shorthand quick-add, and note writeback.
- `crates/chuqin-agent/`: CLI Agent subprocess supervisor (`ACP`, `Antigravity`, `Claude Code`, `Codex`, `Gemini CLI`, `OpenCode`, and custom JSONL commands), local CLI detection, durable conversation state, retention aging GC, and drafts.
- `crates/chuqin-office/`: Word, PowerPoint, Excel template generation and Outlook PST backup helpers.
- `crates/chuqin-forge/`: Gitee and GitCode repository management clients.
- `cli/`: `chuqin` command-line binary built with `clap`.
- `desktop/`: native NSH 0.4.0 desktop application (`ToDo` + `Chat`).
- `xtask/`: pure Rust developer task runner exposed via `.cargo/config.toml` aliases (`cargo dev`, `cargo dock` / `cargo macos-install`, `cargo check-all`, `cargo build-app`, `cargo test-ui`).
- `docs/`: CLI, UI, and development documentation.

## Code Style

- All code comments must be written in English.
- Commit messages must follow Conventional Commits specification.
- All commits must be signed-off using the `-s` flag (`git commit -s`).
- When listing parallel items with no specific logical relationship, sort them alphabetically.

## Native UI & Verification

- NSH CLI and `nsh-core` are pinned to `0.4.0`. Inspect generated `desktop/.nsh/types` for exact TSX bindings.
- Components run once; read signals and props inside reactive JSX bindings or closures.
- Keep semantic theme tokens in `desktop/theme.json`, shared controls in `desktop/ui/`, reactive store in `desktop/state/`, and feature views in `desktop/features/`.
- Run `cargo test --workspace`, `cargo check-all`, `cargo build-app`, and `cargo test-ui`.
- Never run unisolated desktop tests against real user state; `cargo test-ui` isolates both `CHUQIN_DIR` and `CHUQIN_DATA_DIR` under the system temporary directory.
