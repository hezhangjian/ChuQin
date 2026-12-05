pub(crate) mod acp;
pub mod antigravity;
mod claude;
mod codex;
mod gemini;
mod opencode;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    Acp,
    Antigravity,
    ClaudeCode,
    Codex,
    Custom,
    GeminiCli,
    #[default]
    OpenCode,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AgentConfig {
    #[serde(default)]
    pub arguments: Vec<String>,
    pub executable: String,
    pub kind: AgentKind,
    #[serde(default)]
    pub model: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DetectedAgent {
    pub default_arguments: Vec<String>,
    pub default_executable: String,
    pub installed: bool,
    pub kind: AgentKind,
    pub label: String,
    pub resolved_path: Option<String>,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self::preset(AgentKind::OpenCode)
    }
}

impl AgentConfig {
    pub fn preset(kind: AgentKind) -> Self {
        match kind {
            AgentKind::Acp => Self {
                arguments: vec!["acp".into()],
                executable: "agy".into(),
                kind,
                model: String::new(),
            },
            AgentKind::Antigravity => Self {
                arguments: Vec::new(),
                executable: "agy".into(),
                kind,
                model: String::new(),
            },
            AgentKind::ClaudeCode => Self {
                arguments: Vec::new(),
                executable: "claude".into(),
                kind,
                model: String::new(),
            },
            AgentKind::Codex => Self {
                arguments: Vec::new(),
                executable: "codex".into(),
                kind,
                model: String::new(),
            },
            AgentKind::Custom => Self {
                arguments: Vec::new(),
                executable: String::new(),
                kind,
                model: String::new(),
            },
            AgentKind::GeminiCli => Self {
                arguments: Vec::new(),
                executable: "gemini".into(),
                kind,
                model: String::new(),
            },
            AgentKind::OpenCode => Self {
                arguments: Vec::new(),
                executable: "opencode".into(),
                kind,
                model: String::new(),
            },
        }
    }

    pub fn label(&self) -> &'static str {
        kind_label(self.kind)
    }

    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.executable.trim().is_empty(),
            "请填写 Agent 可执行文件路径或命令名"
        );
        let path = Path::new(self.executable.trim());
        anyhow::ensure!(
            path.is_absolute() || path.components().count() == 1,
            "可执行文件请使用绝对路径或 PATH 中的命令名"
        );
        Ok(())
    }
}

pub fn kind_label(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Acp => "ACP (Agent Client Protocol)",
        AgentKind::Antigravity => "Antigravity CLI (agy)",
        AgentKind::ClaudeCode => "Claude Code",
        AgentKind::Codex => "Codex CLI",
        AgentKind::Custom => "自定义命令",
        AgentKind::GeminiCli => "Gemini CLI",
        AgentKind::OpenCode => "OpenCode",
    }
}

/// Detects locally installed CLI agents and resolves their executable paths.
pub fn detect_available_agents() -> Vec<DetectedAgent> {
    let presets = [
        AgentKind::Acp,
        AgentKind::Antigravity,
        AgentKind::ClaudeCode,
        AgentKind::Codex,
        AgentKind::GeminiCli,
        AgentKind::OpenCode,
    ];
    presets
        .into_iter()
        .map(|kind| {
            let preset = AgentConfig::preset(kind);
            let resolved = find_executable(&preset.executable);
            DetectedAgent {
                default_arguments: preset.arguments,
                default_executable: preset.executable,
                installed: resolved.is_some(),
                kind,
                label: kind_label(kind).to_string(),
                resolved_path: resolved.map(|p| p.to_string_lossy().into_owned()),
            }
        })
        .collect()
}

/// Attempts to delete a remote CLI conversation on disk if the engine supports explicit cleanup.
pub fn clean_remote_session(config: &AgentConfig, remote_session_id: &str) -> Result<bool> {
    let exe_name = Path::new(config.executable.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let is_agy = config.kind == AgentKind::Antigravity
        || (config.kind == AgentKind::Acp && exe_name.eq_ignore_ascii_case("agy"));
    if is_agy {
        antigravity::clean_remote_conversation(&config.executable, remote_session_id)?;
        return Ok(true);
    }
    Ok(false)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RunRequest {
    pub directory: PathBuf,
    pub model: String,
    pub prompt: String,
    pub session_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    Error {
        message: String,
    },
    #[serde(skip)]
    Finished {
        cancelled: bool,
        success: bool,
    },
    Notice {
        message: String,
    },
    Session {
        id: String,
    },
    Text {
        #[serde(default)]
        delta: bool,
        id: String,
        text: String,
    },
    Tool {
        details: String,
        #[serde(default)]
        failed: bool,
        id: String,
        name: String,
    },
}

pub trait AgentAdapter: Send + Sync {
    fn command(&self, config: &AgentConfig, request: &RunRequest) -> Command;
    fn decode(&self, line: &str) -> Result<Vec<AgentEvent>>;
    fn input(&self, request: &RunRequest) -> Result<Vec<u8>>;
}

struct CustomAdapter;

impl AgentAdapter for CustomAdapter {
    fn command(&self, config: &AgentConfig, _: &RunRequest) -> Command {
        let mut command = Command::new(resolve_executable(&config.executable));
        command.args(&config.arguments);
        command
    }

    fn decode(&self, line: &str) -> Result<Vec<AgentEvent>> {
        Ok(vec![serde_json::from_str(line)?])
    }

    fn input(&self, request: &RunRequest) -> Result<Vec<u8>> {
        let mut data = serde_json::to_vec(request)?;
        data.push(b'\n');
        Ok(data)
    }
}

pub fn adapter(kind: &AgentKind) -> Box<dyn AgentAdapter> {
    match kind {
        AgentKind::Acp => unreachable!("ACP uses bidirectional JSON-RPC runner directly"),
        AgentKind::Antigravity => Box::new(antigravity::AntigravityAdapter),
        AgentKind::ClaudeCode => Box::new(claude::ClaudeCodeAdapter),
        AgentKind::Codex => Box::new(codex::CodexAdapter),
        AgentKind::Custom => Box::new(CustomAdapter),
        AgentKind::GeminiCli => Box::new(gemini::GeminiCliAdapter),
        AgentKind::OpenCode => Box::new(opencode::OpenCodeAdapter),
    }
}

pub(crate) fn find_executable(executable: &str) -> Option<PathBuf> {
    let trimmed = executable.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = PathBuf::from(trimmed);
    if path.is_absolute() {
        return path.is_file().then_some(path);
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            let candidate = directory.join(&path);
            if directory.is_absolute() && candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for directory in [PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]
        .into_iter()
        .chain(dirs::home_dir().map(|home| home.join(".local/bin")))
        .chain(dirs::home_dir().map(|home| home.join(".opencode/bin")))
        .chain(dirs::home_dir().map(|home| home.join(".cargo/bin")))
        .chain(dirs::home_dir().map(|home| home.join(".npm-global/bin")))
    {
        let candidate = directory.join(&path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn resolve_executable(executable: &str) -> PathBuf {
    find_executable(executable).unwrap_or_else(|| PathBuf::from(executable.trim()))
}
