# ChuQin

![License](https://img.shields.io/badge/开源许可证-Apache2.0-green)

[English](README.md) | 简体中文

**ChuQin** 是一款本地优先的个人工作台，基于 Rust 与 NSH 原生构建，专注做好两件事：**永不下架的纯文本 ToDo** 与 **带本地目录上下文的 CLI Agent 聊天**。

- **纯文本待办（`$CHUQIN_DIR/Todo/*.md`）**：涵盖「我的一天」「收集箱」「重要」「计划中」与自定义清单，底层直接存为兼容 Obsidian、iCloud 与 OneDrive 的标准 Markdown。
- **待办与聊天闭环**：待办事项可一键「交给聊天推进」，对话结论可一键「收进待办」，配合本地 `OpenCode`、`Claude Code` 或自定义 Agent 命令高效推进工作。
- **模块化 Rust 库与 CLI**：底层能力沉淀为职责单一的独立 Crate（`chuqin-core`、`chuqin-todo`、`chuqin-agent`、`chuqin-office`、`chuqin-forge`），同时支撑桌面端与 `chuqin` 命令行。

## 工作目录

ChuQin 优先读取环境变量 `CHUQIN_DIR` 作为工作根目录；未设置时读取 `~/.config/chuqin/config.toml` 中的 `workdir`：

```toml
workdir = "/Users/example/ChuQin"
```

若两者均未配置，则回退至当前用户主目录。

## 文档导航

- **[CLI](./docs/cli/README.md)**：命令行能力、模块说明与使用方式。
- **[UI](./docs/ui/README.md)**：NSH 原生桌面端结构与交互说明。

## macOS 本地安装与 Dock 更新

在当前工作树（如 `ChuQin-dev`）中直接运行：

```bash
pnpm macos:install
```

即可通过 NSH 打包原生应用、原子替换 `~/Applications/ChuQin.app`、原位刷新 Dock 图标书签并自动打开应用。详细参数见 [macOS 开发安装说明](./docs/development/macos.md)。
