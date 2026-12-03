use std::process::Command;

use anyhow::Result;
use serde_json::Value;

use super::{AgentAdapter, AgentConfig, AgentEvent, RunRequest, resolve_executable};
use crate::model::new_id;

pub(super) struct ClaudeCodeAdapter;

impl AgentAdapter for ClaudeCodeAdapter {
    fn command(&self, config: &AgentConfig, request: &RunRequest) -> Command {
        let mut command = Command::new(resolve_executable(&config.executable));
        command.args(["-p", "--verbose", "--output-format", "stream-json"]);
        if let Some(id) = &request.session_id {
            command.args(["--resume", id]);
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
        if let Some(session_id) = value["session_id"].as_str().filter(|s| !s.is_empty()) {
            events.push(AgentEvent::Session {
                id: session_id.to_string(),
            });
        }

        match value["type"].as_str().unwrap_or_default() {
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
            "result" if value["is_error"].as_bool() == Some(true) => {
                let message = value["result"]
                    .as_str()
                    .unwrap_or("Claude Code execution failed")
                    .to_string();
                events.push(AgentEvent::Error { message });
            }
            _ => {}
        }

        Ok(events)
    }

    fn input(&self, request: &RunRequest) -> Result<Vec<u8>> {
        Ok(request.prompt.as_bytes().to_vec())
    }
}
