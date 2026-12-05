use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::{AgentAdapter, AgentConfig, AgentEvent, RunRequest, resolve_executable};
use crate::model::new_id;

pub(super) struct AntigravityAdapter;

impl AgentAdapter for AntigravityAdapter {
    fn command(&self, config: &AgentConfig, request: &RunRequest) -> Command {
        let mut command = Command::new(resolve_executable(&config.executable));
        command.args(["-p", &request.prompt, "--output-format", "stream-json"]);
        if let Some(id) = &request.session_id {
            command.args(["--conversation", id]);
        }
        if !request.model.is_empty() {
            command.args(["--model", &request.model]);
        }
        command.args(&config.arguments);
        command
    }

    fn decode(&self, line: &str) -> Result<Vec<AgentEvent>> {
        let value: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => {
                return Ok(vec![AgentEvent::Notice {
                    message: line.to_owned(),
                }]);
            }
        };

        let mut events = Vec::new();
        if let Some(id) = value["conversation_id"]
            .as_str()
            .or_else(|| value["session_id"].as_str())
            .filter(|s| !s.is_empty())
        {
            events.push(AgentEvent::Session { id: id.to_string() });
        }

        match value["type"].as_str().unwrap_or_default() {
            "message" if value["role"].as_str() == Some("assistant") => {
                let text = value["content"].as_str().unwrap_or_default();
                if !text.is_empty() {
                    let delta = value["delta"].as_bool().unwrap_or(false);
                    let id = value["id"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| "agy-assistant".to_string());
                    events.push(AgentEvent::Text {
                        delta,
                        id,
                        text: text.to_string(),
                    });
                }
            }
            "assistant" => {
                let msg_id = value["message"]["id"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(new_id);
                if let Some(blocks) = value["message"]["content"].as_array() {
                    for (idx, block) in blocks.iter().enumerate() {
                        match block["type"].as_str().unwrap_or_default() {
                            "text" => {
                                let text = block["text"].as_str().unwrap_or_default();
                                if !text.is_empty() {
                                    events.push(AgentEvent::Text {
                                        delta: false,
                                        id: format!("{msg_id}:{idx}"),
                                        text: text.to_string(),
                                    });
                                }
                            }
                            "tool_use" => {
                                let name = block["name"].as_str().unwrap_or("tool");
                                let id = block["id"].as_str().map(str::to_owned).unwrap_or_else(new_id);
                                let details = serde_json::to_string_pretty(&block["input"]).unwrap_or_default();
                                events.push(AgentEvent::Tool {
                                    details,
                                    failed: false,
                                    id,
                                    name: name.to_string(),
                                });
                            }
                            _ => {}
                        }
                    }
                }
            }
            "tool_use" => {
                let name = value["tool_name"]
                    .as_str()
                    .or_else(|| value["name"].as_str())
                    .unwrap_or("tool");
                let id = value["tool_id"]
                    .as_str()
                    .or_else(|| value["id"].as_str())
                    .map(str::to_owned)
                    .unwrap_or_else(new_id);
                let details = serde_json::to_string_pretty(&value["parameters"]).unwrap_or_default();
                events.push(AgentEvent::Tool {
                    details,
                    failed: false,
                    id,
                    name: name.to_string(),
                });
            }
            "tool_result" => {
                let id = value["tool_id"]
                    .as_str()
                    .or_else(|| value["id"].as_str())
                    .map(str::to_owned)
                    .unwrap_or_else(new_id);
                let name = value["tool_name"].as_str().unwrap_or("tool");
                let output = value["output"].as_str().unwrap_or_default();
                let failed = value["status"].as_str() == Some("error") || value["is_error"].as_bool() == Some(true);
                events.push(AgentEvent::Tool {
                    details: output.to_string(),
                    failed,
                    id,
                    name: name.to_string(),
                });
            }
            "error" => {
                let message = value["message"]
                    .as_str()
                    .or_else(|| value["error"]["message"].as_str())
                    .unwrap_or("Antigravity 执行失败")
                    .to_string();
                if value["severity"].as_str() == Some("warning") {
                    events.push(AgentEvent::Notice { message });
                } else {
                    events.push(AgentEvent::Error { message });
                }
            }
            "result" if value["is_error"].as_bool() == Some(true) => {
                let message = value["result"].as_str().unwrap_or("Antigravity 执行失败").to_string();
                events.push(AgentEvent::Error { message });
            }
            _ => {}
        }

        Ok(events)
    }

    fn input(&self, _: &RunRequest) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }
}

/// Cleans a persisted Antigravity CLI conversation by ID via `agy conversations clean <id> --yes`.
pub fn clean_remote_conversation(executable: &str, conversation_id: &str) -> Result<()> {
    let trimmed = conversation_id.trim();
    ensure!(!trimmed.is_empty(), "缺少远端会话 ID");
    let status = Command::new(resolve_executable(executable))
        .args(["conversations", "clean", trimmed, "--yes"])
        .status()
        .with_context(|| format!("无法调用 {executable} conversations clean"))?;
    ensure!(status.success(), "{executable} conversations clean 退出码 {status}");
    Ok(())
}
