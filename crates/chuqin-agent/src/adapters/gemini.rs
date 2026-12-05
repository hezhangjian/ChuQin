use std::process::Command;

use anyhow::Result;
use serde_json::Value;

use super::{AgentAdapter, AgentConfig, AgentEvent, RunRequest, resolve_executable};
use crate::model::new_id;

pub(super) struct GeminiCliAdapter;

impl AgentAdapter for GeminiCliAdapter {
    fn command(&self, config: &AgentConfig, request: &RunRequest) -> Command {
        let mut command = Command::new(resolve_executable(&config.executable));
        command.args(["-p", &request.prompt, "--output-format", "stream-json"]);
        if let Some(id) = &request.session_id {
            command.args(["--resume", id]);
        }
        if !request.model.is_empty() {
            command.args(["-m", &request.model]);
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
            "message" if value["role"].as_str() == Some("assistant") => {
                let content = value["content"].as_str().unwrap_or_default();
                if !content.is_empty() {
                    let delta = value["delta"].as_bool().unwrap_or(false);
                    let id = value["id"]
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| "gemini-assistant".to_string());
                    events.push(AgentEvent::Text {
                        delta,
                        id,
                        text: content.to_string(),
                    });
                }
            }
            "tool_use" => {
                let name = value["tool_name"].as_str().unwrap_or("tool");
                let id = value["tool_id"].as_str().map(str::to_owned).unwrap_or_else(new_id);
                let details = serde_json::to_string_pretty(&value["parameters"]).unwrap_or_default();
                events.push(AgentEvent::Tool {
                    details,
                    failed: false,
                    id,
                    name: name.to_string(),
                });
            }
            "tool_result" => {
                let id = value["tool_id"].as_str().map(str::to_owned).unwrap_or_else(new_id);
                let name = value["tool_name"].as_str().unwrap_or("tool");
                let output = value["output"].as_str().unwrap_or_default();
                let failed = value["status"].as_str() == Some("error");
                events.push(AgentEvent::Tool {
                    details: output.to_string(),
                    failed,
                    id,
                    name: name.to_string(),
                });
            }
            "error" => {
                let message = value["message"].as_str().unwrap_or("Gemini CLI 执行失败").to_string();
                if value["severity"].as_str() == Some("warning") {
                    events.push(AgentEvent::Notice { message });
                } else {
                    events.push(AgentEvent::Error { message });
                }
            }
            "result" if value["payload"]["status"].as_str() == Some("error") => {
                let message = value["payload"]["error"]
                    .as_str()
                    .unwrap_or("Gemini CLI 执行失败")
                    .to_string();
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
