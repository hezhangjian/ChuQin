use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::Local;
use chuqin_core::atomic::write_atomic;
use chuqin_core::paths::sanitize_filename;

use crate::format::{
    Block, ParsedListFile, TaskRecord, format_task_block, generate_short_id, parse_markdown_list,
    serialize_markdown_list,
};
use crate::model::{
    CreateTaskInput, DEFAULT_INBOX_TITLE, INBOX_LIST_ID, Scope, TodoItem, TodoListSummary, TodoSnapshot, TodoStatus,
    UpdateTaskInput, is_valid_date,
};
use crate::{Error, Result};

const MAX_TITLE_CHARS: usize = 200;
const MAX_NOTES_BYTES: usize = 64 * 1024;

#[derive(Debug)]
pub struct TodoStore {
    disk_stamp: BTreeMap<String, Option<SystemTime>>,
    todo_dir: PathBuf,
}

impl TodoStore {
    pub fn new(todo_dir: PathBuf) -> Self {
        let mut store = Self {
            disk_stamp: BTreeMap::new(),
            todo_dir,
        };
        store.refresh_stamp();
        store
    }

    pub fn todo_dir(&self) -> &Path {
        &self.todo_dir
    }

    /// Checks if `.md` files in `todo_dir` changed on disk since last read/write.
    pub fn check_external_changes(&mut self) -> bool {
        let current = scan_disk_stamp(&self.todo_dir);
        if current != self.disk_stamp {
            self.disk_stamp = current;
            true
        } else {
            false
        }
    }

    pub fn snapshot(&mut self) -> Result<TodoSnapshot> {
        let today = today_string();
        let files = self.load_all_lists()?;
        let mut lists = Vec::new();
        let mut items = Vec::new();

        for (list_id, default_title, parsed) in files {
            let list_title = parsed.title.clone().unwrap_or(default_title);
            let mut active_count = 0;
            let mut completed_count = 0;

            for block in parsed.blocks {
                if let Block::Task(task) = block {
                    if task.status.is_closed() {
                        completed_count += 1;
                    } else {
                        active_count += 1;
                    }
                    items.push(task.into_item(&list_id, &list_title));
                }
            }

            lists.push(TodoListSummary {
                active_count,
                completed_count,
                is_inbox: list_id == INBOX_LIST_ID,
                id: list_id,
                title: list_title,
            });
        }

        self.refresh_stamp();
        Ok(TodoSnapshot {
            items,
            lists,
            today,
            todo_dir: self.todo_dir.to_string_lossy().into_owned(),
        })
    }

    pub fn query(&mut self, scope: Scope, list_id: Option<&str>) -> Result<Vec<TodoItem>> {
        let snap = self.snapshot()?;
        let mut filtered: Vec<TodoItem> = snap
            .items
            .into_iter()
            .filter(|item| {
                if let Some(target_list) = list_id {
                    return item.list_id.eq_ignore_ascii_case(target_list);
                }
                matches_scope(item, scope, &snap.today)
            })
            .collect();

        sort_items(&mut filtered, scope);
        Ok(filtered)
    }

    pub fn create_list(&mut self, title: &str) -> Result<TodoListSummary> {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err(Error::InvalidInput("请输入清单名称".into()));
        }
        if trimmed.chars().count() > 60 {
            return Err(Error::InvalidInput("清单名称最多 60 个字符".into()));
        }

        let base_id = sanitize_list_id(trimmed);
        fs::create_dir_all(&self.todo_dir)?;
        let mut candidate = base_id.clone();
        let mut suffix = 2usize;
        while self.list_path(&candidate).exists() || candidate.eq_ignore_ascii_case("Archive") {
            candidate = format!("{base_id}-{suffix}");
            suffix += 1;
        }

        let file = ParsedListFile {
            blocks: Vec::new(),
            title: Some(trimmed.to_string()),
        };
        let content = serialize_markdown_list(trimmed, &file);
        write_atomic(&self.list_path(&candidate), content.as_bytes())?;
        self.refresh_stamp();

        Ok(TodoListSummary {
            active_count: 0,
            completed_count: 0,
            id: candidate,
            is_inbox: false,
            title: trimmed.to_string(),
        })
    }

    pub fn rename_list(&mut self, list_id: &str, new_title: &str) -> Result<TodoListSummary> {
        let trimmed = new_title.trim();
        if trimmed.is_empty() {
            return Err(Error::InvalidInput("请输入清单名称".into()));
        }
        if trimmed.chars().count() > 60 {
            return Err(Error::InvalidInput("清单名称最多 60 个字符".into()));
        }

        let (actual_id, path, default_title, mut parsed) = self.load_or_init_list(list_id)?;
        parsed.title = Some(trimmed.to_string());
        let serialized = serialize_markdown_list(&default_title, &parsed);
        write_atomic(&path, serialized.as_bytes())?;
        self.refresh_stamp();

        let mut active_count = 0;
        let mut completed_count = 0;
        for block in &parsed.blocks {
            if let Block::Task(task) = block {
                if task.status.is_closed() {
                    completed_count += 1;
                } else {
                    active_count += 1;
                }
            }
        }

        Ok(TodoListSummary {
            active_count,
            completed_count,
            is_inbox: actual_id.eq_ignore_ascii_case(INBOX_LIST_ID),
            id: actual_id,
            title: trimmed.to_string(),
        })
    }

    pub fn delete_list(&mut self, list_id: &str) -> Result<()> {
        if list_id.eq_ignore_ascii_case(INBOX_LIST_ID) {
            return Err(Error::InvalidInput("默认收集箱不可删除".into()));
        }
        let path = self.resolve_existing_list_path(list_id)?;
        fs::remove_file(path)?;
        self.refresh_stamp();
        Ok(())
    }

    pub fn create_task(&mut self, input: CreateTaskInput) -> Result<TodoItem> {
        let title = normalize_title(&input.title)?;
        validate_notes(&input.notes)?;
        let due_date = normalize_optional_date(input.due_date)?;

        let target_list_id = input
            .list_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(INBOX_LIST_ID)
            .to_string();

        let (actual_list_id, list_path, default_title, mut parsed) = self.load_or_init_list(&target_list_id)?;
        let list_title = parsed.title.clone().unwrap_or_else(|| default_title.clone());

        let status = input.status;
        let record = TaskRecord {
            chat_session_id: clean_opt(input.chat_session_id),
            completed: status.is_done(),
            completed_date: if status.is_closed() { Some(today_string()) } else { None },
            directory: clean_opt(input.directory),
            due_date,
            explicit_id: true,
            id: generate_short_id(),
            important: input.important,
            my_day: input.my_day,
            notes: input.notes.trim().to_string(),
            status,
            title,
        };
        let item = record.clone().into_item(&actual_list_id, &list_title);

        // Insert new tasks at the top of the task list so recent captures appear first.
        let insert_pos = parsed
            .blocks
            .iter()
            .position(|b| matches!(b, Block::Task(_)))
            .unwrap_or(parsed.blocks.len());
        parsed.blocks.insert(insert_pos, Block::Task(record));

        let serialized = serialize_markdown_list(&default_title, &parsed);
        write_atomic(&list_path, serialized.as_bytes())?;
        self.refresh_stamp();
        Ok(item)
    }

    pub fn toggle_task(&mut self, task_id: &str) -> Result<TodoItem> {
        let snap = self.snapshot()?;
        let existing = snap
            .items
            .iter()
            .find(|t| t.id == task_id)
            .ok_or_else(|| Error::NotFound(task_id.to_string()))?;
        self.update_task(
            task_id,
            UpdateTaskInput {
                completed: Some(!existing.completed),
                ..Default::default()
            },
        )
    }

    pub fn update_task(&mut self, task_id: &str, patch: UpdateTaskInput) -> Result<TodoItem> {
        let today = today_string();
        let all_lists = self.load_all_lists()?;

        let mut found: Option<(String, String, ParsedListFile, usize)> = None;
        for (list_id, default_title, parsed) in all_lists {
            if let Some(pos) = parsed
                .blocks
                .iter()
                .position(|b| matches!(b, Block::Task(t) if t.id == task_id))
            {
                found = Some((list_id, default_title, parsed, pos));
                break;
            }
        }

        let (source_list_id, source_default_title, mut source_parsed, pos) =
            found.ok_or_else(|| Error::NotFound(task_id.to_string()))?;

        let Block::Task(mut task) = source_parsed.blocks[pos].clone() else {
            unreachable!();
        };

        if let Some(new_title) = patch.title {
            task.title = normalize_title(&new_title)?;
        }
        if let Some(new_notes) = patch.notes {
            validate_notes(&new_notes)?;
            task.notes = new_notes.trim().to_string();
        }
        if let Some(important) = patch.important {
            task.important = important;
        }
        if let Some(my_day) = patch.my_day {
            task.my_day = my_day;
        }
        if let Some(due_opt) = patch.due_date {
            task.due_date = normalize_optional_date(due_opt)?;
        }
        if let Some(dir_opt) = patch.directory {
            task.directory = clean_opt(dir_opt);
        }
        if let Some(chat_opt) = patch.chat_session_id {
            task.chat_session_id = clean_opt(chat_opt);
        }
        if let Some(status) = patch.status {
            task.status = status;
            task.completed = status.is_done();
            task.completed_date = if status.is_closed() { Some(today) } else { None };
        } else if let Some(completed) = patch.completed {
            task.status = if completed {
                TodoStatus::Done
            } else {
                TodoStatus::Active
            };
            task.completed = completed;
            task.completed_date = if completed { Some(today) } else { None };
        }
        if !task.explicit_id {
            task.id = generate_short_id();
            task.explicit_id = true;
        }

        let target_list_req = patch.list_id.as_deref().map(str::trim).filter(|s| !s.is_empty());

        if let Some(target_id) = target_list_req
            && !target_id.eq_ignore_ascii_case(&source_list_id)
        {
            source_parsed.blocks.remove(pos);
            let src_bytes = serialize_markdown_list(&source_default_title, &source_parsed);
            write_atomic(&self.list_path(&source_list_id), src_bytes.as_bytes())?;

            let (dest_id, dest_path, dest_default, mut dest_parsed) = self.load_or_init_list(target_id)?;
            let dest_title = dest_parsed.title.clone().unwrap_or_else(|| dest_default.clone());
            let item = task.clone().into_item(&dest_id, &dest_title);
            let insert_pos = dest_parsed
                .blocks
                .iter()
                .position(|b| matches!(b, Block::Task(_)))
                .unwrap_or(dest_parsed.blocks.len());
            dest_parsed.blocks.insert(insert_pos, Block::Task(task));
            let dest_bytes = serialize_markdown_list(&dest_default, &dest_parsed);
            write_atomic(&dest_path, dest_bytes.as_bytes())?;
            self.refresh_stamp();
            return Ok(item);
        }

        let list_title = source_parsed
            .title
            .clone()
            .unwrap_or_else(|| source_default_title.clone());
        let item = task.clone().into_item(&source_list_id, &list_title);
        source_parsed.blocks[pos] = Block::Task(task);
        let serialized = serialize_markdown_list(&source_default_title, &source_parsed);
        write_atomic(&self.list_path(&source_list_id), serialized.as_bytes())?;
        self.refresh_stamp();
        Ok(item)
    }

    /// Appends a note entry to an existing task and optionally updates its status and linked chat session.
    pub fn append_note(
        &mut self,
        task_id: &str,
        addition: &str,
        next_status: Option<TodoStatus>,
        chat_session_id: Option<String>,
    ) -> Result<TodoItem> {
        let trimmed = addition.trim();
        let snap = self.snapshot()?;
        let existing = snap
            .items
            .iter()
            .find(|t| t.id == task_id)
            .ok_or_else(|| Error::NotFound(task_id.to_string()))?;

        let merged_notes = if trimmed.is_empty() {
            existing.notes.clone()
        } else if existing.notes.trim().is_empty() {
            trimmed.to_string()
        } else {
            format!("{}\n\n{}", existing.notes.trim(), trimmed)
        };

        self.update_task(
            task_id,
            UpdateTaskInput {
                chat_session_id: chat_session_id.map(Some),
                notes: Some(merged_notes),
                status: next_status,
                ..Default::default()
            },
        )
    }

    pub fn delete_task(&mut self, task_id: &str) -> Result<()> {
        let all_lists = self.load_all_lists()?;
        for (list_id, default_title, mut parsed) in all_lists {
            if let Some(pos) = parsed
                .blocks
                .iter()
                .position(|b| matches!(b, Block::Task(t) if t.id == task_id))
            {
                parsed.blocks.remove(pos);
                let serialized = serialize_markdown_list(&default_title, &parsed);
                write_atomic(&self.list_path(&list_id), serialized.as_bytes())?;
                self.refresh_stamp();
                return Ok(());
            }
        }
        Err(Error::NotFound(task_id.to_string()))
    }

    /// Moves all completed tasks across lists into `Todo/Archive/YYYY-MM.md`.
    pub fn archive_completed(&mut self) -> Result<usize> {
        let month = Local::now().format("%Y-%m").to_string();
        let all_lists = self.load_all_lists()?;
        let mut archived_lines = String::new();
        let mut moved = 0usize;

        for (list_id, default_title, mut parsed) in all_lists {
            let mut changed = false;
            let mut retained = Vec::with_capacity(parsed.blocks.len());
            for block in parsed.blocks {
                match block {
                    Block::Task(task) if task.status.is_closed() => {
                        archived_lines.push_str(&format_task_block(&task));
                        moved += 1;
                        changed = true;
                    }
                    other => retained.push(other),
                }
            }
            if changed {
                parsed.blocks = retained;
                let serialized = serialize_markdown_list(&default_title, &parsed);
                write_atomic(&self.list_path(&list_id), serialized.as_bytes())?;
            }
        }

        if moved > 0 {
            let archive_dir = self.todo_dir.join("Archive");
            fs::create_dir_all(&archive_dir)?;
            let archive_path = archive_dir.join(format!("{month}.md"));
            let mut content = if archive_path.exists() {
                fs::read_to_string(&archive_path)?
            } else {
                format!("# 归档 {month}\n\n")
            };
            if !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&archived_lines);
            write_atomic(&archive_path, content.as_bytes())?;
            self.refresh_stamp();
        }

        Ok(moved)
    }

    fn refresh_stamp(&mut self) {
        self.disk_stamp = scan_disk_stamp(&self.todo_dir);
    }

    fn list_path(&self, list_id: &str) -> PathBuf {
        self.todo_dir.join(format!("{list_id}.md"))
    }

    fn resolve_existing_list_path(&self, list_id: &str) -> Result<PathBuf> {
        if self.todo_dir.exists() {
            for entry in fs::read_dir(&self.todo_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
                    && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                    && stem.eq_ignore_ascii_case(list_id)
                {
                    return Ok(path);
                }
            }
        }
        Err(Error::NotFound(list_id.to_string()))
    }

    fn load_or_init_list(&self, requested_id: &str) -> Result<(String, PathBuf, String, ParsedListFile)> {
        if requested_id.eq_ignore_ascii_case(INBOX_LIST_ID) {
            let path = self.list_path(INBOX_LIST_ID);
            let parsed = if path.exists() {
                parse_markdown_list(INBOX_LIST_ID, &fs::read_to_string(&path)?)
            } else {
                ParsedListFile {
                    blocks: Vec::new(),
                    title: Some(DEFAULT_INBOX_TITLE.to_string()),
                }
            };
            return Ok((INBOX_LIST_ID.to_string(), path, DEFAULT_INBOX_TITLE.to_string(), parsed));
        }

        if let Ok(existing_path) = self.resolve_existing_list_path(requested_id) {
            let actual_id = existing_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(requested_id)
                .to_string();
            let parsed = parse_markdown_list(&actual_id, &fs::read_to_string(&existing_path)?);
            return Ok((actual_id.clone(), existing_path, actual_id, parsed));
        }

        let clean_id = sanitize_list_id(requested_id);
        let path = self.list_path(&clean_id);
        let parsed = ParsedListFile {
            blocks: Vec::new(),
            title: Some(requested_id.trim().to_string()),
        };
        Ok((clean_id, path, requested_id.trim().to_string(), parsed))
    }

    fn load_all_lists(&self) -> Result<Vec<(String, String, ParsedListFile)>> {
        let mut result = Vec::new();
        let inbox_path = self.list_path(INBOX_LIST_ID);
        let inbox_parsed = if inbox_path.exists() {
            parse_markdown_list(INBOX_LIST_ID, &fs::read_to_string(&inbox_path)?)
        } else {
            ParsedListFile {
                blocks: Vec::new(),
                title: Some(DEFAULT_INBOX_TITLE.to_string()),
            }
        };
        result.push((INBOX_LIST_ID.to_string(), DEFAULT_INBOX_TITLE.to_string(), inbox_parsed));

        if !self.todo_dir.exists() {
            return Ok(result);
        }

        let mut custom_paths = Vec::new();
        for entry in fs::read_dir(&self.todo_dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if stem.eq_ignore_ascii_case(INBOX_LIST_ID) {
                continue;
            }
            custom_paths.push((stem.to_string(), path));
        }
        custom_paths.sort_by_key(|a| a.0.to_lowercase());

        for (stem, path) in custom_paths {
            let content = fs::read_to_string(&path)?;
            let parsed = parse_markdown_list(&stem, &content);
            result.push((stem.clone(), stem, parsed));
        }

        Ok(result)
    }
}

pub fn matches_scope(item: &TodoItem, scope: Scope, today: &str) -> bool {
    match scope {
        Scope::MyDay => {
            if item.status.is_closed() {
                item.completed_date.as_deref() == Some(today)
                    && (item.my_day || item.due_date.as_deref() == Some(today))
            } else {
                !item.status.is_deferred() && (item.my_day || item.due_date.as_deref().is_some_and(|d| d <= today))
            }
        }
        Scope::Inbox => item.list_id == INBOX_LIST_ID && !item.status.is_closed(),
        Scope::Important => item.important && !item.status.is_closed(),
        Scope::Planned => item.due_date.is_some() && !item.status.is_closed(),
        Scope::Waiting => item.status.is_deferred(),
        Scope::All => !item.status.is_closed(),
        Scope::Completed => item.status.is_closed(),
    }
}

fn sort_items(items: &mut [TodoItem], scope: Scope) {
    items.sort_by(|a, b| {
        a.status
            .is_closed()
            .cmp(&b.status.is_closed())
            .then_with(|| {
                if scope == Scope::Planned {
                    a.due_date.cmp(&b.due_date)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| b.important.cmp(&a.important))
            .then_with(|| match (&a.due_date, &b.due_date) {
                (Some(da), Some(db)) => da.cmp(db),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
    });
}

fn scan_disk_stamp(todo_dir: &Path) -> BTreeMap<String, Option<SystemTime>> {
    let mut map = BTreeMap::new();
    let Ok(entries) = fs::read_dir(todo_dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
        {
            let modified = entry.metadata().ok().and_then(|m| m.modified().ok());
            map.insert(name.to_string(), modified);
        }
    }
    map
}

fn sanitize_list_id(input: &str) -> String {
    let sanitized = sanitize_filename(input).replace(' ', "-");
    let trimmed = sanitized.trim_matches('.').trim_matches('-');
    if trimmed.is_empty() {
        "List".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_title(title: &str) -> Result<String> {
    let normalized = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return Err(Error::InvalidInput("请输入待办标题".into()));
    }
    if normalized.chars().count() > MAX_TITLE_CHARS {
        return Err(Error::InvalidInput(format!("待办标题最多 {MAX_TITLE_CHARS} 个字符")));
    }
    Ok(normalized)
}

fn validate_notes(notes: &str) -> Result<()> {
    if notes.len() > MAX_NOTES_BYTES {
        return Err(Error::InvalidInput("待办备注最多 64 KiB".into()));
    }
    Ok(())
}

fn normalize_optional_date(date: Option<String>) -> Result<Option<String>> {
    let Some(raw) = date else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !is_valid_date(trimmed) {
        return Err(Error::InvalidInput(format!(
            "截止日期需为有效 YYYY-MM-DD 格式，例如 2026-12-05（收到：{trimmed}）"
        )));
    }
    Ok(Some(trimmed.to_string()))
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn today_string() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn crud_move_and_archive_persist_as_clean_markdown() {
        let dir = std::env::temp_dir().join(format!("chuqin-todo-store-{}", Uuid::new_v4()));
        let mut store = TodoStore::new(dir.clone());

        // Empty store starts with virtual Inbox without touching disk.
        let initial = store.snapshot().unwrap();
        assert_eq!(initial.lists.len(), 1);
        assert_eq!(initial.lists[0].id, "Inbox");
        assert!(!dir.exists());

        // Create custom list and tasks.
        let work = store.create_list("工作").unwrap();
        let created = store
            .create_task(CreateTaskInput {
                chat_session_id: Some("chat-1".into()),
                directory: Some("/tmp/project".into()),
                due_date: Some("2026-12-05".into()),
                important: true,
                list_id: Some("Inbox".into()),
                my_day: true,
                notes: "准备评审材料".into(),
                status: TodoStatus::Active,
                title: "完成 Ontology 方案".into(),
            })
            .unwrap();
        assert_eq!(created.list_id, "Inbox");

        // Move task from Inbox to Work list.
        let moved = store
            .update_task(
                &created.id,
                UpdateTaskInput {
                    list_id: Some(work.id.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(moved.list_id, work.id);
        assert_eq!(moved.list_title, "工作");

        // Rename list and verify task reflects new title.
        let renamed = store.rename_list(&work.id, "高优工作").unwrap();
        assert_eq!(renamed.title, "高优工作");

        // Append note and transition to Waiting, then verify Waiting scope.
        let updated = store
            .append_note(&created.id, "已发评审邮件，等待结论", Some(TodoStatus::Waiting), None)
            .unwrap();
        assert_eq!(updated.status, TodoStatus::Waiting);
        assert!(updated.notes.contains("准备评审材料"));
        assert!(updated.notes.contains("已发评审邮件，等待结论"));
        let waiting = store.query(Scope::Waiting, None).unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].id, created.id);
        assert!(store.query(Scope::MyDay, None).unwrap().is_empty());

        // Complete and archive.
        let toggled = store.toggle_task(&created.id).unwrap();
        assert!(toggled.completed);
        assert_eq!(toggled.status, TodoStatus::Done);
        assert!(toggled.completed_date.is_some());

        let archived_count = store.archive_completed().unwrap();
        assert_eq!(archived_count, 1);

        let after = store.snapshot().unwrap();
        assert!(after.items.is_empty());
        assert!(dir.join("Archive").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
