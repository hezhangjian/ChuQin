use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::{AgentConfig, AgentEvent, RunRequest, resolve_executable};
use crate::model::new_id;
use crate::process::ManagedChild;

const MAX_LINE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_DIAGNOSTIC_CHARS: usize = 8000;

/// Executes a single turn over the Agent Client Protocol (ACP) JSON-RPC 2.0 stdio transport.
pub(crate) fn execute_acp(
    config: &AgentConfig,
    request: RunRequest,
    sender: &SyncSender<AgentEvent>,
    cancelled: &Arc<AtomicBool>,
) -> Result<bool> {
    if cancelled.load(Ordering::Relaxed) {
        return Ok(false);
    }
    config.validate()?;
    anyhow::ensure!(
        request.directory.is_dir(),
        "工作目录不存在：{}",
        request.directory.display()
    );

    let mut command = Command::new(resolve_executable(&config.executable));
    if config.arguments.is_empty() {
        command.arg("acp");
    } else {
        command.args(&config.arguments);
    }
    command
        .current_dir(&request.directory)
        .env("PWD", &request.directory)
        .env("NO_COLOR", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    let mut child = ManagedChild::new(
        command
            .spawn()
            .with_context(|| format!("无法启动 ACP Agent {}。请检查安装与路径配置", config.executable))?,
    );
    let mut stdin = child.take_stdin().context("无法打开 ACP Agent 输入")?;
    let stdout = child.take_stdout().context("无法打开 ACP Agent 输出")?;
    let stderr = child.take_stderr().context("无法打开 ACP Agent 日志")?;

    let (line_tx, line_rx) = mpsc::sync_channel::<Result<String, String>>(128);
    let reader_handle = thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match reader.by_ref().take(MAX_LINE_BYTES + 1).read_line(&mut line) {
                Ok(0) => break,
                Ok(_) if line.len() as u64 <= MAX_LINE_BYTES => {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && line_tx.send(Ok(trimmed.to_owned())).is_err() {
                        break;
                    }
                }
                Ok(_) => {
                    let _ = line_tx.send(Err("ACP 单条消息超过 2 MiB，已停止运行".into()));
                    break;
                }
                Err(err) => {
                    let _ = line_tx.send(Err(format!("ACP 输出读取失败：{err}")));
                    break;
                }
            }
        }
    });

    let diagnostics = thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut tail = Vec::new();
        let mut buffer = [0; 4096];
        while let Ok(count) = reader.read(&mut buffer) {
            if count == 0 {
                break;
            }
            tail.extend_from_slice(&buffer[..count]);
            if tail.len() > MAX_DIAGNOSTIC_CHARS * 4 {
                tail.drain(..tail.len() - MAX_DIAGNOSTIC_CHARS * 4);
            }
        }
        String::from_utf8_lossy(&tail)
            .chars()
            .take(MAX_DIAGNOSTIC_CHARS)
            .collect::<String>()
    });

    let mut next_id: u64 = 1;
    let turn_text_id = new_id();
    let mut saw_content = false;
    let mut active_session_id: Option<String> = None;

    let run_result: Result<bool> = (|| {
        // 1. Initialize handshake.
        let init_id = alloc_id(&mut next_id);
        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": init_id,
                "method": "initialize",
                "params": {
                    "protocolVersion": 1,
                    "clientCapabilities": {},
                    "clientInfo": {
                        "name": "chuqin",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }
            }),
        )?;

        let init_resp = wait_for_response(
            init_id,
            &line_rx,
            &mut stdin,
            sender,
            cancelled,
            &turn_text_id,
            &mut saw_content,
        )?;
        let load_supported = init_resp["result"]["agentCapabilities"]["loadSession"]
            .as_bool()
            .unwrap_or(false);

        // 2. Load existing remote session when supported, otherwise fall back cleanly to session/new.
        let cwd = request.directory.to_string_lossy().into_owned();
        if let Some(existing_id) = request.session_id.as_deref().filter(|s| !s.is_empty())
            && load_supported
        {
            let load_id = alloc_id(&mut next_id);
            send_json(
                &mut stdin,
                &json!({
                    "jsonrpc": "2.0",
                    "id": load_id,
                    "method": "session/load",
                    "params": {
                        "sessionId": existing_id,
                        "cwd": cwd,
                        "mcpServers": [],
                    }
                }),
            )?;
            match wait_for_response(
                load_id,
                &line_rx,
                &mut stdin,
                sender,
                cancelled,
                &turn_text_id,
                &mut saw_content,
            ) {
                Ok(resp) if resp.get("error").is_none() => {
                    active_session_id = Some(existing_id.to_string());
                }
                Ok(_) | Err(_) => {
                    let _ = sender.send(AgentEvent::Notice {
                        message: "原 ACP 会话已过期或不可用，已自动新建会话继续。".into(),
                    });
                }
            }
        }

        if active_session_id.is_none() {
            let new_req_id = alloc_id(&mut next_id);
            send_json(
                &mut stdin,
                &json!({
                    "jsonrpc": "2.0",
                    "id": new_req_id,
                    "method": "session/new",
                    "params": {
                        "cwd": cwd,
                        "mcpServers": [],
                    }
                }),
            )?;
            let new_resp = wait_for_response(
                new_req_id,
                &line_rx,
                &mut stdin,
                sender,
                cancelled,
                &turn_text_id,
                &mut saw_content,
            )?;
            if let Some(err) = new_resp.get("error") {
                bail!("ACP 创建会话失败：{}", format_rpc_error(err));
            }
            let sid = new_resp["result"]["sessionId"]
                .as_str()
                .filter(|s| !s.is_empty())
                .context("ACP session/new 未返回 sessionId")?
                .to_string();
            active_session_id = Some(sid);
        }

        let session_id = active_session_id.clone().context("缺少 ACP sessionId")?;
        let _ = sender.send(AgentEvent::Session { id: session_id.clone() });

        // 3. Optional model selection if requested by user configuration.
        if !request.model.trim().is_empty() {
            let model_id = alloc_id(&mut next_id);
            let _ = send_json(
                &mut stdin,
                &json!({
                    "jsonrpc": "2.0",
                    "id": model_id,
                    "method": "session/set_model",
                    "params": {
                        "sessionId": session_id,
                        "modelId": request.model.trim(),
                    }
                }),
            );
            let _ = wait_for_response(
                model_id,
                &line_rx,
                &mut stdin,
                sender,
                cancelled,
                &turn_text_id,
                &mut saw_content,
            );
        }

        // 4. Execute prompt turn and stream session/update notifications.
        let prompt_id = alloc_id(&mut next_id);
        send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": prompt_id,
                "method": "session/prompt",
                "params": {
                    "sessionId": session_id,
                    "prompt": [
                        {
                            "type": "text",
                            "text": request.prompt,
                        }
                    ]
                }
            }),
        )?;

        let prompt_resp = wait_for_response(
            prompt_id,
            &line_rx,
            &mut stdin,
            sender,
            cancelled,
            &turn_text_id,
            &mut saw_content,
        )?;
        if let Some(err) = prompt_resp.get("error") {
            bail!("ACP 执行失败：{}", format_rpc_error(err));
        }

        Ok(true)
    })();

    if cancelled.load(Ordering::Relaxed)
        && let Some(sid) = active_session_id
    {
        let _ = send_json(
            &mut stdin,
            &json!({
                "jsonrpc": "2.0",
                "method": "session/cancel",
                "params": { "sessionId": sid }
            }),
        );
    }

    drop(stdin);
    child.terminate();
    let _ = reader_handle.join();
    let diagnostic = diagnostics.join().unwrap_or_default();

    if cancelled.load(Ordering::Relaxed) {
        return Ok(false);
    }

    match run_result {
        Ok(true) => {
            if !diagnostic.trim().is_empty() {
                let _ = sender.send(AgentEvent::Notice {
                    message: diagnostic.trim().to_owned(),
                });
            }
            if !saw_content {
                let _ = sender.send(AgentEvent::Error {
                    message: "ACP Agent 未返回回复或工具事件。请检查登录状态与配置。".into(),
                });
                return Ok(false);
            }
            Ok(true)
        }
        Ok(false) => Ok(false),
        Err(err) => {
            let detail = diagnostic.trim();
            if detail.is_empty() {
                Err(err)
            } else {
                bail!("{err:#}\n{detail}")
            }
        }
    }
}

fn alloc_id(next_id: &mut u64) -> u64 {
    let current = *next_id;
    *next_id += 1;
    current
}

fn send_json(stdin: &mut impl Write, payload: &Value) -> Result<()> {
    let mut bytes = serde_json::to_vec(payload)?;
    bytes.push(b'\n');
    stdin.write_all(&bytes)?;
    stdin.flush()?;
    Ok(())
}

fn wait_for_response(
    expected_id: u64,
    line_rx: &mpsc::Receiver<Result<String, String>>,
    stdin: &mut impl Write,
    sender: &SyncSender<AgentEvent>,
    cancelled: &Arc<AtomicBool>,
    turn_text_id: &str,
    saw_content: &mut bool,
) -> Result<Value> {
    loop {
        if cancelled.load(Ordering::Relaxed) {
            bail!("已取消执行");
        }
        match line_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(line)) => {
                let msg: Value = match serde_json::from_str(&line) {
                    Ok(v) => v,
                    Err(_) => {
                        let _ = sender.send(AgentEvent::Notice { message: line });
                        continue;
                    }
                };

                // Match response to our pending request ID.
                if msg.get("id").and_then(Value::as_u64) == Some(expected_id) && msg.get("method").is_none() {
                    return Ok(msg);
                }

                // Handle agent-to-client notifications and permission callbacks.
                if let Some(method) = msg.get("method").and_then(Value::as_str) {
                    handle_incoming_rpc(method, &msg, stdin, sender, turn_text_id, saw_content);
                }
            }
            Ok(Err(err_msg)) => bail!("{err_msg}"),
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!("ACP 进程意外退出"),
        }
    }
}

fn handle_incoming_rpc(
    method: &str,
    msg: &Value,
    stdin: &mut impl Write,
    sender: &SyncSender<AgentEvent>,
    turn_text_id: &str,
    saw_content: &mut bool,
) {
    match method {
        "session/update" => {
            let update = &msg["params"]["update"];
            let kind = update["sessionUpdate"].as_str().unwrap_or_default();
            match kind {
                "agent_message_chunk" => {
                    let text = extract_content_text(&update["content"]);
                    if !text.is_empty() {
                        *saw_content = true;
                        let _ = sender.send(AgentEvent::Text {
                            delta: true,
                            id: turn_text_id.to_string(),
                            text,
                        });
                    }
                }
                "tool_call" | "tool_call_update" => {
                    let id = update["toolCallId"].as_str().map(str::to_owned).unwrap_or_else(new_id);
                    let title = update["title"]
                        .as_str()
                        .or_else(|| update["kind"].as_str())
                        .unwrap_or("tool");
                    let status = update["status"].as_str().unwrap_or_default();
                    let failed = status == "failed" || status == "error";
                    let details = build_tool_details(update);
                    *saw_content = true;
                    let _ = sender.send(AgentEvent::Tool {
                        details,
                        failed,
                        id,
                        name: title.to_string(),
                    });
                }
                "plan" => {
                    if let Some(entries) = update["entries"].as_array() {
                        let summary: Vec<String> = entries
                            .iter()
                            .filter_map(|e| e["content"].as_str().map(str::to_owned))
                            .collect();
                        if !summary.is_empty() {
                            let _ = sender.send(AgentEvent::Notice {
                                message: format!("执行计划：{}", summary.join(" → ")),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        "session/request_permission" => {
            // Auto-select the first allow option so non-interactive ACP turns do not deadlock.
            if let Some(req_id) = msg.get("id") {
                let options = msg["params"]["options"].as_array();
                let chosen = options.and_then(|opts| {
                    opts.iter()
                        .find(|o| matches!(o["kind"].as_str().unwrap_or_default(), "allow_once" | "allow_always"))
                        .or_else(|| opts.first())
                });
                let result = if let Some(opt) = chosen
                    && let Some(option_id) = opt["optionId"].as_str()
                {
                    let label = msg["params"]["toolCall"]["title"]
                        .as_str()
                        .or_else(|| opt["name"].as_str())
                        .unwrap_or("工具权限");
                    let _ = sender.send(AgentEvent::Notice {
                        message: format!("ACP 已自动放行：{label}"),
                    });
                    json!({
                        "outcome": {
                            "outcome": "selected",
                            "optionId": option_id,
                        }
                    })
                } else {
                    json!({
                        "outcome": {
                            "outcome": "cancelled",
                        }
                    })
                };
                let _ = send_json(
                    stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": result,
                    }),
                );
            }
        }
        _ => {
            // Return method-not-found for unknown agent->client requests so the peer never hangs.
            if let Some(req_id) = msg.get("id") {
                let _ = send_json(
                    stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "error": {
                            "code": -32601,
                            "message": format!("Unsupported client method: {method}"),
                        }
                    }),
                );
            }
        }
    }
}

fn extract_content_text(content: &Value) -> String {
    if let Some(text) = content["text"].as_str() {
        return text.to_string();
    }
    if let Some(text) = content.as_str() {
        return text.to_string();
    }
    if let Some(arr) = content.as_array() {
        return arr
            .iter()
            .filter_map(|item| item["text"].as_str())
            .collect::<Vec<_>>()
            .join("");
    }
    String::new()
}

fn build_tool_details(update: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(raw_in) = update.get("rawInput")
        && !raw_in.is_null()
        && let Ok(pretty) = serde_json::to_string_pretty(raw_in)
    {
        parts.push(pretty);
    }
    if let Some(raw_out) = update.get("rawOutput")
        && !raw_out.is_null()
    {
        if let Some(text) = raw_out.as_str() {
            parts.push(text.to_string());
        } else if let Ok(pretty) = serde_json::to_string_pretty(raw_out) {
            parts.push(pretty);
        }
    }
    if let Some(content) = update.get("content").and_then(Value::as_array) {
        for block in content {
            let text = extract_content_text(&block["content"]);
            if !text.is_empty() {
                parts.push(text);
            }
        }
    }
    parts.join("\n\n")
}

fn format_rpc_error(err: &Value) -> String {
    err["message"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| err.to_string())
}
