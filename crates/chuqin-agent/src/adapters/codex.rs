use std::process::Command;

use anyhow::Result;
use serde_json::Value;

use super::{AgentAdapter, AgentConfig, AgentEvent, RunRequest, resolve_executable};
use crate::model::new_id;

pub(super) struct CodexAdapter;

impl AgentAdapter for CodexAdapter {
    fn command(&self, config: &AgentConfig, request: &RunRequest) -> Command {
        let mut command = Command::new(resolve_executable(&config.executable));
        if let Some(thread_id) = &request.session_id {
            command.args(["exec", "resume", thread_id, "--json"]);
        } else {
            command.args(["exec", "--json"]);
        }
        if !request.model.is_empty() {
            command.args(["-m", &request.model]);
        }
        command.args(&config.arguments);
        command.arg(&request.prompt);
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
        if let Some(thread_id) = value["thread_id"].as_str().filter(|s| !s.is_empty()) {
            events.push(AgentEvent::Session {
                id: thread_id.to_string(),
            });
        }

        match value["type"].as_str().unwrap_or_default() {
            "item.started" | "item.updated" | "item.completed" => {
                let item = &value["item"];
                let item_id = item["id"].as_str().map(str::to_owned).unwrap_or_else(new_id);
                match item["type"].as_str().unwrap_or_default() {
                    "agent_message" => {
                        let text = item["text"].as_str().unwrap_or_default();
                        if !text.is_empty() {
                            events.push(AgentEvent::Text {
                                delta: false,
                                id: item_id,
                                text: text.to_string(),
                            });
                        }
                    }
                    "command_execution" => {
                        let cmd = item["command"].as_str().unwrap_or("shell");
                        let output = item["aggregated_output"].as_str().unwrap_or_default();
                        let exit_code = item["exit_code"].as_i64();
                        let failed =
                            item["status"].as_str() == Some("failed") || exit_code.is_some_and(|code| code != 0);
                        let details = if let Some(code) = exit_code {
                            format!("$ {cmd}\n(exit {code})\n\n{output}")
                        } else {
                            format!("$ {cmd}\n\n{output}")
                        };
                        events.push(AgentEvent::Tool {
                            details,
                            failed,
                            id: item_id,
                            name: format!("shell · {cmd}"),
                        });
                    }
                    "file_change" => {
                        let details = serde_json::to_string_pretty(&item["changes"]).unwrap_or_default();
                        let failed = item["status"].as_str() == Some("failed");
                        events.push(AgentEvent::Tool {
                            details,
                            failed,
                            id: item_id,
                            name: "文件变更".to_string(),
                        });
                    }
                    "mcp_tool_call" => {
                        let server = item["server"].as_str().unwrap_or("mcp");
                        let tool = item["tool"].as_str().unwrap_or("call");
                        let failed = item["status"].as_str() == Some("failed");
                        let details = serde_json::to_string_pretty(item).unwrap_or_default();
                        events.push(AgentEvent::Tool {
                            details,
                            failed,
                            id: item_id,
                            name: format!("{server} · {tool}"),
                        });
                    }
                    _ => {}
                }
            }
            "turn.failed" | "error" => {
                let message = value["error"]["message"]
                    .as_str()
                    .or_else(|| value["message"].as_str())
                    .unwrap_or("Codex 执行失败")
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
