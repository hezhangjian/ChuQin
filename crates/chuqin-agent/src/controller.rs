use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;

use anyhow::{Context, Result, anyhow, bail, ensure};
use chuqin_core::atomic::{try_lock_file, write_atomic};
use chuqin_core::paths::sanitize_filename;
use serde::Serialize;

use crate::adapters::{AgentConfig, AgentEvent, RunRequest};
use crate::model::{ChatEntry, ChatSession, ChatStoreState, EntryKind, SessionStatus, new_id, now_secs};
use crate::process::{AgentRun, launch};

const MAX_EVENTS_PER_POLL: usize = 64;

struct ActiveRun {
    run: AgentRun,
    stopping: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ControllerSnapshot {
    pub blocked: bool,
    pub running: Vec<String>,
    pub state: ChatStoreState,
    pub stopping: Vec<String>,
    pub storage_error: Option<String>,
}

pub struct AgentController {
    active: HashMap<String, ActiveRun>,
    blocked: bool,
    data_dir: PathBuf,
    dirty: bool,
    _lock_guard: Option<File>,
    state: ChatStoreState,
    storage_error: Option<String>,
}

impl AgentController {
    pub fn open(data_dir: PathBuf, default_directory: PathBuf) -> Self {
        let default_dir_str = default_directory.to_string_lossy().into_owned();
        let lock_path = data_dir.join("workspace.lock");
        let (lock_guard, blocked, mut storage_error) = match try_lock_file(&lock_path) {
            Ok(file) => (Some(file), false, None),
            Err(err) => (None, true, Some(format!("无法独占工作区，当前为只读状态：{err}"))),
        };

        let chats_path = data_dir.join("chats.json");
        let mut state = match load_chats(&chats_path, &default_dir_str) {
            Ok(loaded) => loaded,
            Err(err) => {
                storage_error = Some(format!("{err:#}"));
                ChatStoreState::with_default_dir(default_dir_str)
            }
        };

        let recovered = state.recover_after_restart();
        let mut controller = Self {
            active: HashMap::new(),
            blocked,
            data_dir,
            dirty: recovered,
            _lock_guard: lock_guard,
            state,
            storage_error,
        };
        if recovered && !controller.blocked {
            let _ = controller.flush();
        }
        controller
    }

    pub fn snapshot(&self) -> ControllerSnapshot {
        let mut running: Vec<String> = self.active.keys().cloned().collect();
        running.sort();
        let mut stopping: Vec<String> = self
            .active
            .iter()
            .filter_map(|(id, run)| run.stopping.then_some(id.clone()))
            .collect();
        stopping.sort();

        ControllerSnapshot {
            blocked: self.blocked,
            running,
            state: self.state.clone(),
            stopping,
            storage_error: self.storage_error.clone(),
        }
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        let ids: Vec<String> = self.active.keys().cloned().collect();

        for session_id in ids {
            let mut finished = None;
            let mut batch = Vec::new();
            if let Some(active) = self.active.get(&session_id) {
                for _ in 0..MAX_EVENTS_PER_POLL {
                    match active.run.events.try_recv() {
                        Ok(AgentEvent::Finished { cancelled, success }) => {
                            finished = Some((cancelled, success));
                            break;
                        }
                        Ok(event) => batch.push(event),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            finished = Some((active.stopping, false));
                            break;
                        }
                    }
                }
            }

            if !batch.is_empty()
                && let Some(session) = self.state.sessions.iter_mut().find(|s| s.id == session_id)
            {
                for event in batch {
                    apply_event(session, event);
                }
                session.updated_at = now_secs();
                self.dirty = true;
                changed = true;
            }

            if let Some((cancelled, success)) = finished {
                self.active.remove(&session_id);
                if let Some(session) = self.state.sessions.iter_mut().find(|s| s.id == session_id) {
                    session.status = if cancelled {
                        SessionStatus::Interrupted
                    } else if success {
                        SessionStatus::Idle
                    } else {
                        SessionStatus::Failed
                    };
                    session.updated_at = now_secs();
                    self.dirty = true;
                    changed = true;
                }
            }
        }

        if self.dirty && self.active.is_empty() && !self.blocked {
            let _ = self.flush();
        }

        changed
    }

    pub fn select_session(&mut self, session_id: Option<String>) -> Result<()> {
        self.ensure_writable()?;
        if let Some(ref id) = session_id {
            ensure!(self.state.sessions.iter().any(|s| &s.id == id), "对话不存在");
        }
        self.state.selected_session_id = session_id;
        self.dirty = true;
        self.flush()
    }

    pub fn set_new_directory(&mut self, directory: String) -> Result<()> {
        self.ensure_writable()?;
        let canonical = canonicalize_dir(&directory)?;
        self.state.new_directory = Some(canonical.clone());
        self.state.record_recent_directory(&canonical);
        self.dirty = true;
        self.flush()
    }

    pub fn update_draft(&mut self, value: String) {
        if self.blocked {
            return;
        }
        if let Some(ref id) = self.state.selected_session_id
            && let Some(session) = self.state.sessions.iter_mut().find(|s| &s.id == id)
        {
            session.draft = value;
        } else {
            self.state.new_draft = value;
            if self.state.new_draft.trim().is_empty() {
                self.state.pending_todo_id = None;
            }
        }
        self.dirty = true;
    }

    /// Prepares a new or existing conversation for a Todo item without auto-sending.
    pub fn prepare_from_todo(
        &mut self,
        todo_id: &str,
        title: &str,
        notes: &str,
        directory: Option<&str>,
        existing_session_id: Option<&str>,
    ) -> Result<Option<String>> {
        self.ensure_writable()?;
        if let Some(session_id) = existing_session_id
            && self.state.sessions.iter().any(|s| s.id == session_id)
        {
            self.state.selected_session_id = Some(session_id.to_string());
            self.dirty = true;
            self.flush()?;
            return Ok(Some(session_id.to_string()));
        }

        if let Some(existing) = self
            .state
            .sessions
            .iter()
            .find(|s| s.linked_todo_id.as_deref() == Some(todo_id))
        {
            let id = existing.id.clone();
            self.state.selected_session_id = Some(id.clone());
            self.dirty = true;
            self.flush()?;
            return Ok(Some(id));
        }

        self.state.selected_session_id = None;
        if let Some(dir) = directory.filter(|d| !d.trim().is_empty())
            && Path::new(dir).is_dir()
        {
            let canonical = canonicalize_dir(dir)?;
            self.state.new_directory = Some(canonical.clone());
            self.state.record_recent_directory(&canonical);
        } else if self.state.new_directory.is_none() {
            self.state.new_directory = Some(self.state.default_directory.clone());
        }

        let prompt = if notes.trim().is_empty() {
            format!(
                "请协助推进这项待办：{}\n\n先结合当前目录情况给出步骤与执行建议。",
                title.trim()
            )
        } else {
            format!(
                "请协助推进这项待办：{}\n\n补充说明：\n{}\n\n先结合当前目录情况给出步骤与执行建议。",
                title.trim(),
                notes.trim()
            )
        };
        self.state.new_draft = prompt;
        self.state.pending_todo_id = Some(todo_id.to_string());
        self.dirty = true;
        self.flush()?;
        Ok(None)
    }

    /// Sends prompt in the active or newly created session. Returns `(session_id, linked_todo_id)`.
    pub fn send(&mut self, explicit_prompt: Option<String>) -> Result<(String, Option<String>)> {
        self.ensure_writable()?;
        self.state.agent.validate()?;

        if let Some(session_id) = self.state.selected_session_id.clone() {
            ensure!(!self.active.contains_key(&session_id), "当前对话正在执行中");
            let session = self
                .state
                .sessions
                .iter_mut()
                .find(|s| s.id == session_id)
                .ok_or_else(|| anyhow!("对话不存在"))?;
            ensure!(!session.archived, "此对话已归档，请先恢复");

            let raw_prompt = explicit_prompt.unwrap_or_else(|| session.draft.clone());
            let prompt = raw_prompt.trim().to_string();
            ensure!(!prompt.is_empty(), "请输入消息内容");

            let dir_path = PathBuf::from(&session.directory);
            ensure!(dir_path.is_dir(), "对话工作目录不存在：{}", session.directory);

            session.draft.clear();
            session.status = SessionStatus::Running;
            session.updated_at = now_secs();
            session.entries.push(ChatEntry {
                details: String::new(),
                failed: false,
                id: new_id(),
                kind: EntryKind::User,
                text: prompt.clone(),
            });

            let config = session.agent.clone();
            let request = RunRequest {
                directory: dir_path,
                model: config.model.clone(),
                prompt,
                session_id: session.remote_session_id.clone(),
            };
            let linked = session.linked_todo_id.clone();
            self.dirty = true;
            self.flush()?;

            let run = launch(config, request);
            self.active
                .insert(session_id.clone(), ActiveRun { run, stopping: false });
            return Ok((session_id, linked));
        }

        let raw_prompt = explicit_prompt.unwrap_or_else(|| self.state.new_draft.clone());
        let prompt = raw_prompt.trim().to_string();
        ensure!(!prompt.is_empty(), "请输入消息内容");

        let dir_str = self
            .state
            .new_directory
            .clone()
            .unwrap_or_else(|| self.state.default_directory.clone());
        let dir_path = PathBuf::from(&dir_str);
        ensure!(dir_path.is_dir(), "工作目录不存在：{dir_str}");

        let session_id = new_id();
        let now = now_secs();
        let linked_todo_id = self.state.pending_todo_id.take();
        let config = self.state.agent.clone();
        let title = derive_session_title(&prompt);

        let session = ChatSession {
            agent: config.clone(),
            archived: false,
            created_at: now,
            directory: dir_str.clone(),
            draft: String::new(),
            entries: vec![ChatEntry {
                details: String::new(),
                failed: false,
                id: new_id(),
                kind: EntryKind::User,
                text: prompt.clone(),
            }],
            id: session_id.clone(),
            linked_todo_id: linked_todo_id.clone(),
            pinned: false,
            remote_session_id: None,
            status: SessionStatus::Running,
            title,
            updated_at: now,
        };

        self.state.new_draft.clear();
        self.state.record_recent_directory(&dir_str);
        self.state.sessions.insert(0, session);
        self.state.selected_session_id = Some(session_id.clone());
        self.dirty = true;
        self.flush()?;

        let run = launch(
            config.clone(),
            RunRequest {
                directory: dir_path,
                model: config.model,
                prompt,
                session_id: None,
            },
        );
        self.active
            .insert(session_id.clone(), ActiveRun { run, stopping: false });
        Ok((session_id, linked_todo_id))
    }

    pub fn stop(&mut self, session_id: &str) {
        if let Some(active) = self.active.get_mut(session_id) {
            active.stopping = true;
            active.run.cancel();
        }
    }

    pub fn retry(&mut self) -> Result<()> {
        self.ensure_writable()?;
        let session_id = self
            .state
            .selected_session_id
            .clone()
            .ok_or_else(|| anyhow!("未选择对话"))?;
        ensure!(!self.active.contains_key(&session_id), "当前对话正在执行中");
        let session = self
            .state
            .sessions
            .iter_mut()
            .find(|s| s.id == session_id)
            .ok_or_else(|| anyhow!("对话不存在"))?;
        ensure!(session.draft.trim().is_empty(), "草稿框已有内容，请先处理当前草稿");
        let last_user = session
            .entries
            .iter()
            .rev()
            .find(|e| e.kind == EntryKind::User)
            .map(|e| e.text.clone())
            .ok_or_else(|| anyhow!("没有可重试的消息"))?;
        session.draft = last_user;
        self.dirty = true;
        self.flush()
    }

    pub fn set_pinned(&mut self, session_id: &str, pinned: bool) -> Result<()> {
        self.ensure_writable()?;
        let session = self
            .state
            .sessions
            .iter_mut()
            .find(|s| s.id == session_id)
            .ok_or_else(|| anyhow!("对话不存在"))?;
        session.pinned = pinned;
        session.updated_at = now_secs();
        self.dirty = true;
        self.flush()
    }

    pub fn set_archived(&mut self, session_id: &str, archived: bool) -> Result<()> {
        self.ensure_writable()?;
        ensure!(!self.active.contains_key(session_id), "执行中的对话无法归档");
        let session = self
            .state
            .sessions
            .iter_mut()
            .find(|s| s.id == session_id)
            .ok_or_else(|| anyhow!("对话不存在"))?;
        session.archived = archived;
        session.updated_at = now_secs();
        self.dirty = true;
        self.flush()
    }

    pub fn rename_session(&mut self, session_id: &str, title: &str) -> Result<()> {
        self.ensure_writable()?;
        let trimmed = title.trim();
        ensure!(!trimmed.is_empty(), "请输入对话标题");
        ensure!(trimmed.chars().count() <= 120, "对话标题最多 120 个字符");
        let session = self
            .state
            .sessions
            .iter_mut()
            .find(|s| s.id == session_id)
            .ok_or_else(|| anyhow!("对话不存在"))?;
        session.title = trimmed.to_string();
        session.updated_at = now_secs();
        self.dirty = true;
        self.flush()
    }

    pub fn delete_session(&mut self, session_id: &str) -> Result<()> {
        self.ensure_writable()?;
        ensure!(!self.active.contains_key(session_id), "请先停止正在执行的对话");
        let before = self.state.sessions.len();
        self.state.sessions.retain(|s| s.id != session_id);
        ensure!(self.state.sessions.len() < before, "对话不存在");
        if self.state.selected_session_id.as_deref() == Some(session_id) {
            self.state.selected_session_id = None;
        }
        self.dirty = true;
        self.flush()
    }

    pub fn update_settings(&mut self, agent: AgentConfig, default_directory: String) -> Result<()> {
        self.ensure_writable()?;
        agent.validate()?;
        let canonical = canonicalize_dir(&default_directory)?;
        self.state.agent = agent;
        self.state.default_directory = canonical.clone();
        if self.state.new_directory.is_none() {
            self.state.new_directory = Some(canonical.clone());
        }
        self.state.record_recent_directory(&canonical);
        self.dirty = true;
        self.flush()
    }

    pub fn export_markdown(&self, session_id: &str) -> Result<(String, String)> {
        let session = self
            .state
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .ok_or_else(|| anyhow!("对话不存在"))?;
        let filename = format!("{}.md", sanitize_filename(&session.title));
        let mut md = format!("# {}\n\n- 工作目录：`{}`\n\n", session.title, session.directory);
        for entry in &session.entries {
            match entry.kind {
                EntryKind::User => {
                    md.push_str("## 你\n\n");
                    md.push_str(&entry.text);
                    md.push_str("\n\n");
                }
                EntryKind::Assistant => {
                    md.push_str("## Agent\n\n");
                    md.push_str(&entry.text);
                    md.push_str("\n\n");
                }
                EntryKind::Tool => {
                    md.push_str(&format!(
                        "### 工具：{}\n\n```text\n{}\n```\n\n",
                        entry.text, entry.details
                    ));
                }
                EntryKind::Error => {
                    md.push_str(&format!("> 错误：{}\n\n", entry.text));
                }
                EntryKind::Notice => {
                    md.push_str(&format!("> 提示：{}\n\n", entry.text));
                }
            }
        }
        Ok((filename, md))
    }

    pub fn flush(&mut self) -> Result<()> {
        self.ensure_writable()?;
        fs::create_dir_all(&self.data_dir)?;
        let path = self.data_dir.join("chats.json");
        let bytes = serde_json::to_vec_pretty(&self.state)?;
        match write_atomic(&path, &bytes) {
            Ok(()) => {
                self.dirty = false;
                self.storage_error = None;
                Ok(())
            }
            Err(err) => {
                let msg = format!("无法保存对话状态：{err}");
                self.storage_error = Some(msg.clone());
                bail!("{msg}")
            }
        }
    }

    fn ensure_writable(&self) -> Result<()> {
        if self.blocked {
            bail!("{}", self.storage_error.as_deref().unwrap_or("当前工作区为只读状态"));
        }
        Ok(())
    }
}

impl Drop for AgentController {
    fn drop(&mut self) {
        let active = std::mem::take(&mut self.active);
        for (_, mut run) in active {
            run.stopping = true;
            run.run.cancel();
            drop(run);
        }
        if self.dirty && !self.blocked {
            let _ = self.flush();
        }
    }
}

fn load_chats(path: &Path, default_directory: &str) -> Result<ChatStoreState> {
    let data = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ChatStoreState::with_default_dir(default_directory.to_string()));
        }
        Err(err) => return Err(err).with_context(|| format!("无法读取 {}", path.display())),
    };
    let mut state: ChatStoreState =
        serde_json::from_slice(&data).with_context(|| format!("对话数据文件损坏：{}", path.display()))?;
    if state.default_directory.trim().is_empty() {
        state.default_directory = default_directory.to_string();
    }
    if state.new_directory.is_none() {
        state.new_directory = Some(state.default_directory.clone());
    }
    state.record_recent_directory(&state.default_directory.clone());
    Ok(state)
}

fn apply_event(session: &mut ChatSession, event: AgentEvent) {
    match event {
        AgentEvent::Session { id } => {
            session.remote_session_id = Some(id);
        }
        AgentEvent::Text { delta, id, text } => {
            if let Some(existing) = session
                .entries
                .iter_mut()
                .find(|e| e.kind == EntryKind::Assistant && e.id == id)
            {
                if delta {
                    existing.text.push_str(&text);
                } else {
                    existing.text = text;
                }
            } else {
                session.entries.push(ChatEntry {
                    details: String::new(),
                    failed: false,
                    id,
                    kind: EntryKind::Assistant,
                    text,
                });
            }
        }
        AgentEvent::Tool {
            details,
            failed,
            id,
            name,
        } => {
            if let Some(existing) = session
                .entries
                .iter_mut()
                .find(|e| e.kind == EntryKind::Tool && e.id == id)
            {
                existing.text = name;
                existing.details = details;
                existing.failed = failed;
            } else {
                session.entries.push(ChatEntry {
                    details,
                    failed,
                    id,
                    kind: EntryKind::Tool,
                    text: name,
                });
            }
        }
        AgentEvent::Notice { message } => {
            session.entries.push(ChatEntry {
                details: String::new(),
                failed: false,
                id: new_id(),
                kind: EntryKind::Notice,
                text: message,
            });
        }
        AgentEvent::Error { message } => {
            session.entries.push(ChatEntry {
                details: String::new(),
                failed: true,
                id: new_id(),
                kind: EntryKind::Error,
                text: message,
            });
        }
        AgentEvent::Finished { .. } => {}
    }
}

fn canonicalize_dir(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    ensure!(!trimmed.is_empty(), "请选择有效的工作文件夹");
    let path = PathBuf::from(trimmed);
    ensure!(path.is_dir(), "工作文件夹不存在：{trimmed}");
    let canonical = fs::canonicalize(&path).unwrap_or(path);
    Ok(canonical.to_string_lossy().into_owned())
}

fn derive_session_title(prompt: &str) -> String {
    let first_line = prompt
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("新对话");
    let shortened: String = first_line.chars().take(42).collect();
    if first_line.chars().count() > 42 {
        format!("{shortened}…")
    } else {
        shortened
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::AgentKind;
    use std::thread;
    use std::time::Duration;
    use uuid::Uuid;

    #[test]
    fn custom_agent_roundtrip_and_todo_handoff() {
        let root = std::env::temp_dir().join(format!("chuqin-agent-test-{}", Uuid::new_v4()));
        let work_dir = root.join("work");
        let data_dir = root.join("data");
        fs::create_dir_all(&work_dir).unwrap();

        let script = root.join("mock-agent.sh");
        fs::write(
            &script,
            "#!/bin/sh\ncat >/dev/null\nprintf '{\"type\":\"session\",\"id\":\"remote-1\"}\\n'\nprintf '{\"type\":\"text\",\"id\":\"m1\",\"text\":\"收到，开始推进任务。\"}\\n'\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let mut controller = AgentController::open(data_dir.clone(), work_dir.clone());
        controller
            .update_settings(
                AgentConfig {
                    arguments: vec![],
                    executable: script.to_string_lossy().into_owned(),
                    kind: AgentKind::Custom,
                    model: String::new(),
                },
                work_dir.to_string_lossy().into_owned(),
            )
            .unwrap();

        let existing = controller
            .prepare_from_todo("todo-1", "整理周报", "重点汇总评测进展", None, None)
            .unwrap();
        assert!(existing.is_none());
        assert!(controller.snapshot().state.new_draft.contains("整理周报"));

        let (session_id, linked_todo) = controller.send(None).unwrap();
        assert_eq!(linked_todo.as_deref(), Some("todo-1"));

        for _ in 0..50 {
            controller.poll();
            if controller.snapshot().running.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        let snap = controller.snapshot();
        assert!(snap.running.is_empty());
        let session = snap.state.sessions.iter().find(|s| s.id == session_id).unwrap();
        assert_eq!(session.status, SessionStatus::Idle);
        assert_eq!(session.remote_session_id.as_deref(), Some("remote-1"));
        assert!(session.entries.iter().any(|e| e.text.contains("收到，开始推进任务")));

        let _ = fs::remove_dir_all(&root);
    }
}
