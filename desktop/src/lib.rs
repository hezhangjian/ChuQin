//! Native NSH bridge connecting ToDo Markdown storage and CLI Agent conversations.

use std::path::PathBuf;

use chuqin_agent::{AgentConfig, AgentController, RetentionPolicy};
use chuqin_core::atomic::write_atomic;
use chuqin_core::{AppContext, load_context};
use chuqin_todo::{CreateTaskInput, TodoStatus, TodoStore, UpdateTaskInput, parse_quick_input};
use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::json;

#[native_module("chuqin/native")]
fn native(registry: &mut Registry) {
    registry.class::<AppBackend>().module::<SystemDialogs>();
}

#[derive(Deserialize)]
struct SettingsPayload {
    agent: AgentConfig,
    default_directory: String,
    #[serde(default)]
    retention: Option<RetentionPolicy>,
}

#[derive(Deserialize)]
struct AppendNotePayload {
    #[serde(default)]
    chat_session_id: Option<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    status: Option<TodoStatus>,
}

#[derive(Deserialize)]
struct PrunePayload {
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    policy: Option<RetentionPolicy>,
}

/// Owns ChuQin's Markdown ToDo store and CLI Agent session controller.
#[class]
pub struct AppBackend {
    chats: AgentController,
    context: AppContext,
    todos: TodoStore,
}

#[class]
impl AppBackend {
    /// Opens ChuQin's context, Markdown ToDo directory, and local chat state.
    pub fn new() -> Self {
        let context = load_context().unwrap_or_else(|_| {
            let fallback = std::env::temp_dir().join("ChuQinFallback");
            AppContext {
                config: None,
                data_dir: fallback.join("data"),
                resources_dir: fallback.join("Resources"),
                root_dir: fallback.clone(),
                templates_dir: fallback.join("Resources/Templates"),
                todo_dir: fallback.join("Todo"),
            }
        });
        let todos = TodoStore::new(context.todo_dir.clone());
        let chats = AgentController::open(context.data_dir.clone(), context.root_dir.clone());
        Self { chats, context, todos }
    }

    /// Returns a serialized JSON snapshot of ToDo items, lists, and chat sessions.
    pub fn snapshot(&mut self) -> String {
        let todo_snap = self.todos.snapshot().unwrap_or_else(|_| chuqin_todo::TodoSnapshot {
            items: Vec::new(),
            lists: Vec::new(),
            today: String::new(),
            todo_dir: self.context.todo_dir.to_string_lossy().into_owned(),
        });
        let chat_snap = self.chats.snapshot();
        json!({
            "root_dir": self.context.root_dir.to_string_lossy(),
            "todos": todo_snap,
            "chat": chat_snap,
        })
        .to_string()
    }

    /// Polls active CLI Agent streams and checks for external Markdown file updates.
    pub fn poll(&mut self) -> Option<String> {
        let chat_changed = self.chats.poll();
        let todo_changed = self.todos.check_external_changes();
        if chat_changed || todo_changed {
            Some(self.snapshot())
        } else {
            None
        }
    }

    /// Creates a new ToDo item inside `$CHUQIN_DIR/Todo/`.
    pub fn todo_create(&mut self, payload_json: String) -> Result<String, String> {
        let input: CreateTaskInput = serde_json::from_str(&payload_json).map_err(err_str)?;
        self.todos.create_task(input).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Creates a ToDo item by parsing inline shorthand tokens (`!`, `@today`, `@waiting`, `@paused`, `due:YYYY-MM-DD`).
    pub fn todo_create_quick(
        &mut self,
        raw: String,
        list_id: Option<String>,
        scope_my_day: bool,
        scope_important: bool,
        scope_planned: bool,
    ) -> Result<String, String> {
        let parsed = parse_quick_input(&raw);
        let today = chuqin_todo::store::today_string();
        let input = CreateTaskInput {
            chat_session_id: None,
            directory: None,
            due_date: parsed.due_date.or_else(|| scope_planned.then_some(today)),
            important: parsed.important || scope_important,
            list_id,
            my_day: parsed.my_day || scope_my_day,
            notes: String::new(),
            status: parsed.status,
            title: parsed.title,
        };
        self.todos.create_task(input).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Appends a conclusion note to an existing ToDo item and optionally updates its status.
    pub fn todo_append_note(&mut self, id: String, payload_json: String) -> Result<String, String> {
        let payload: AppendNotePayload = serde_json::from_str(&payload_json).map_err(err_str)?;
        self.todos
            .append_note(&id, &payload.note, payload.status, payload.chat_session_id)
            .map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Toggles the completion state of a ToDo item.
    pub fn todo_toggle(&mut self, id: String) -> Result<String, String> {
        self.todos.toggle_task(&id).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Updates fields or list membership of an existing ToDo item.
    pub fn todo_update(&mut self, id: String, payload_json: String) -> Result<String, String> {
        let patch: UpdateTaskInput = serde_json::from_str(&payload_json).map_err(err_str)?;
        self.todos.update_task(&id, patch).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Deletes a ToDo item from its Markdown list file.
    pub fn todo_delete(&mut self, id: String) -> Result<String, String> {
        self.todos.delete_task(&id).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Moves all completed tasks across lists into `Todo/Archive/YYYY-MM.md`.
    pub fn todo_archive_completed(&mut self) -> Result<String, String> {
        self.todos.archive_completed().map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Creates a new custom Markdown ToDo list file.
    pub fn todo_create_list(&mut self, title: String) -> Result<String, String> {
        self.todos.create_list(&title).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Renames an existing Markdown ToDo list heading while preserving its filename ID.
    pub fn todo_rename_list(&mut self, list_id: String, title: String) -> Result<String, String> {
        self.todos.rename_list(&list_id, &title).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Deletes a custom Markdown ToDo list file.
    pub fn todo_delete_list(&mut self, list_id: String) -> Result<String, String> {
        self.todos.delete_list(&list_id).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Selects an existing chat session or switches to a new conversation (`None`).
    pub fn chat_select(&mut self, session_id: Option<String>) -> Result<String, String> {
        self.chats.select_session(session_id).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Sets the working directory for a new chat session.
    pub fn chat_set_directory(&mut self, directory: String) -> Result<String, String> {
        self.chats.set_new_directory(directory).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Overrides the CLI Agent preset for the next new conversation (`None` resets to global default).
    pub fn chat_set_agent(&mut self, payload_json: Option<String>) -> Result<String, String> {
        let agent = match payload_json {
            Some(raw) => Some(serde_json::from_str::<AgentConfig>(&raw).map_err(err_str)?),
            None => None,
        };
        self.chats.set_new_agent(agent).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Resets an expired remote session ID and seeds a fresh continuation draft from linked ToDo context.
    pub fn chat_reset_remote(&mut self, session_id: String) -> Result<String, String> {
        let linked_todo_id = self
            .chats
            .snapshot()
            .state
            .sessions
            .into_iter()
            .find(|s| s.id == session_id)
            .and_then(|s| s.linked_todo_id);
        let todo_context = linked_todo_id.and_then(|tid| {
            self.todos.snapshot().ok().and_then(|snap| {
                snap.items.into_iter().find(|t| t.id == tid).map(|t| {
                    if t.notes.trim().is_empty() {
                        t.title
                    } else {
                        format!("{}\n{}", t.title, t.notes)
                    }
                })
            })
        });
        self.chats
            .reset_remote_session(&session_id, todo_context.as_deref())
            .map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Previews or executes aged chat session cleanup according to the retention policy.
    pub fn chat_prune(&mut self, payload_json: String) -> Result<String, String> {
        let payload: PrunePayload = serde_json::from_str(&payload_json).map_err(err_str)?;
        let report = self
            .chats
            .prune_sessions(payload.policy, payload.dry_run)
            .map_err(err_str)?;
        let snapshot_val: serde_json::Value = serde_json::from_str(&self.snapshot()).map_err(err_str)?;
        Ok(json!({
            "report": report,
            "snapshot": snapshot_val,
        })
        .to_string())
    }

    /// Updates the unsent draft of the selected or new conversation.
    pub fn chat_draft(&mut self, text: String) {
        self.chats.update_draft(text);
    }

    /// Sends the current draft or explicit prompt to the configured CLI Agent.
    pub fn chat_send(&mut self, prompt: Option<String>) -> Result<String, String> {
        let (session_id, linked_todo) = self.chats.send(prompt).map_err(err_str)?;
        if let Some(todo_id) = linked_todo {
            let _ = self.todos.update_task(
                &todo_id,
                UpdateTaskInput {
                    chat_session_id: Some(Some(session_id)),
                    ..Default::default()
                },
            );
        }
        Ok(self.snapshot())
    }

    /// Requests cancellation of a running CLI Agent process group.
    pub fn chat_stop(&mut self, session_id: String) -> String {
        self.chats.stop(&session_id);
        self.snapshot()
    }

    /// Restores the last user prompt into the draft after a failed or interrupted run.
    pub fn chat_retry(&mut self) -> Result<String, String> {
        self.chats.retry().map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Pins or unpins a chat session in the navigator.
    pub fn chat_pin(&mut self, session_id: String, pinned: bool) -> Result<String, String> {
        self.chats.set_pinned(&session_id, pinned).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Archives or restores a chat session.
    pub fn chat_archive(&mut self, session_id: String, archived: bool) -> Result<String, String> {
        self.chats.set_archived(&session_id, archived).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Renames a chat session.
    pub fn chat_rename(&mut self, session_id: String, title: String) -> Result<String, String> {
        self.chats.rename_session(&session_id, &title).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Permanently deletes an inactive chat session.
    pub fn chat_delete(&mut self, session_id: String) -> Result<String, String> {
        self.chats.delete_session(&session_id).map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Prepares or opens a chat conversation linked to the specified ToDo item.
    pub fn chat_from_todo(&mut self, todo_id: String) -> Result<String, String> {
        let todo_snap = self.todos.snapshot().map_err(err_str)?;
        let item = todo_snap
            .items
            .iter()
            .find(|t| t.id == todo_id)
            .ok_or_else(|| "找不到该待办项".to_string())?;
        self.chats
            .prepare_from_todo(
                &item.id,
                &item.title,
                &item.notes,
                item.directory.as_deref(),
                item.chat_session_id.as_deref(),
            )
            .map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Exports a chat session as portable Markdown text.
    pub fn chat_export(&self, session_id: String) -> Result<String, String> {
        let (filename, markdown) = self.chats.export_markdown(&session_id).map_err(err_str)?;
        Ok(json!({ "filename": filename, "markdown": markdown }).to_string())
    }

    /// Updates CLI Agent configuration, default working directory, and retention policy.
    pub fn save_settings(&mut self, payload_json: String) -> Result<String, String> {
        let payload: SettingsPayload = serde_json::from_str(&payload_json).map_err(err_str)?;
        self.chats
            .update_settings(payload.agent, payload.default_directory, payload.retention)
            .map_err(err_str)?;
        Ok(self.snapshot())
    }

    /// Flushes pending chat state to disk immediately.
    pub fn flush(&mut self) -> Result<String, String> {
        self.chats.flush().map_err(err_str)?;
        Ok(self.snapshot())
    }
}

impl Default for AppBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Native OS folder chooser, path launcher, and save dialogs.
#[module]
pub struct SystemDialogs;

#[module]
impl SystemDialogs {
    /// Opens the OS folder picker dialog.
    pub async fn choose_folder() -> Option<String> {
        rfd::AsyncFileDialog::new()
            .set_title("选择工作文件夹")
            .pick_folder()
            .await
            .map(|p| p.path().to_string_lossy().into_owned())
    }

    /// Opens a file or folder in Finder / Explorer / default application.
    pub async fn open_path(path: String) -> Result<(), String> {
        blocking(move || open::that(PathBuf::from(path)).map_err(err_str))
            .await
            .map_err(err_str)?
    }

    /// Saves exported Markdown content via the OS save dialog.
    pub async fn save_markdown(filename: String, markdown: String) -> Result<Option<String>, String> {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(filename)
            .add_filter("Markdown", &["md"])
            .save_file()
            .await
        else {
            return Ok(None);
        };
        let path = file.path().to_path_buf();
        blocking(move || {
            write_atomic(&path, markdown.as_bytes()).map_err(err_str)?;
            Ok(Some(path.to_string_lossy().into_owned()))
        })
        .await
        .map_err(err_str)?
    }
}

fn err_str(error: impl std::fmt::Display) -> String {
    format!("{error:#}")
}
