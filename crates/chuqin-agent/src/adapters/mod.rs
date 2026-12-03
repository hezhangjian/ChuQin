mod claude;
mod opencode;

use std::path::PathBuf;
use std::process::Command;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    ClaudeCode,
    Custom,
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

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            arguments: Vec::new(),
            executable: "opencode".into(),
            kind: AgentKind::OpenCode,
            model: String::new(),
        }
    }
}

impl AgentConfig {
    pub fn label(&self) -> &'static str {
        match self.kind {
            AgentKind::ClaudeCode => "Claude Code",
            AgentKind::Custom => "自定义命令",
            AgentKind::OpenCode => "OpenCode",
        }
    }

    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.executable.trim().is_empty(),
            "请填写 Agent 可执行文件路径或命令名"
        );
        let path = std::path::Path::new(self.executable.trim());
        anyhow::ensure!(
            path.is_absolute() || path.components().count() == 1,
            "可执行文件请使用绝对路径或 PATH 中的命令名"
        );
        Ok(())
    }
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
        AgentKind::ClaudeCode => Box::new(claude::ClaudeCodeAdapter),
        AgentKind::Custom => Box::new(CustomAdapter),
        AgentKind::OpenCode => Box::new(opencode::OpenCodeAdapter),
    }
}

pub(crate) fn resolve_executable(executable: &str) -> PathBuf {
    let trimmed = executable.trim();
    let path = PathBuf::from(trimmed);
    if path.is_absolute() {
        return path;
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            if directory.is_absolute() && directory.join(&path).is_file() {
                return directory.join(path);
            }
        }
    }
    for directory in [PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")]
        .into_iter()
        .chain(dirs::home_dir().map(|home| home.join(".local/bin")))
        .chain(dirs::home_dir().map(|home| home.join(".opencode/bin")))
    {
        if directory.join(&path).is_file() {
            return directory.join(path);
        }
    }
    path
}
