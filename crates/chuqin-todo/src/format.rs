use uuid::Uuid;

use crate::model::{TodoItem, TodoStatus, is_valid_date};

#[derive(Clone, Debug)]
pub struct ParsedListFile {
    pub blocks: Vec<Block>,
    pub title: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Block {
    Raw(String),
    Task(TaskRecord),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedQuickInput {
    pub due_date: Option<String>,
    pub important: bool,
    pub my_day: bool,
    pub status: TodoStatus,
    pub title: String,
}

/// Parses inline shorthand tokens (`!`, `@today`, `@waiting`, `@paused`, `due:YYYY-MM-DD`) from quick-add input.
pub fn parse_quick_input(raw: &str) -> ParsedQuickInput {
    let mut parsed = ParsedQuickInput::default();
    let mut title_tokens = Vec::new();

    for token in raw.split_whitespace() {
        match token {
            "!" | "★" | "⭐" => parsed.important = true,
            "@today" | "@myday" => parsed.my_day = true,
            "@waiting" => parsed.status = TodoStatus::Waiting,
            "@paused" => parsed.status = TodoStatus::Paused,
            "@cancelled" => parsed.status = TodoStatus::Cancelled,
            _ => {
                if let Some(date) = token
                    .strip_prefix("due:")
                    .or_else(|| token.strip_prefix('📅'))
                    .or_else(|| token.strip_prefix("@due(").and_then(|s| s.strip_suffix(')')))
                    && is_valid_date(date)
                {
                    parsed.due_date = Some(date.to_string());
                    continue;
                }
                title_tokens.push(token);
            }
        }
    }

    parsed.title = title_tokens.join(" ");
    parsed
}

#[derive(Clone, Debug)]
pub struct TaskRecord {
    pub chat_session_id: Option<String>,
    pub completed: bool,
    pub completed_date: Option<String>,
    pub directory: Option<String>,
    pub due_date: Option<String>,
    pub explicit_id: bool,
    pub id: String,
    pub important: bool,
    pub my_day: bool,
    pub notes: String,
    pub status: TodoStatus,
    pub title: String,
}

impl TaskRecord {
    pub fn into_item(self, list_id: &str, list_title: &str) -> TodoItem {
        TodoItem {
            chat_session_id: self.chat_session_id,
            completed: self.status.is_done(),
            completed_date: self.completed_date,
            directory: self.directory,
            due_date: self.due_date,
            id: self.id,
            important: self.important,
            list_id: list_id.to_string(),
            list_title: list_title.to_string(),
            my_day: self.my_day,
            notes: self.notes,
            status: self.status,
            title: self.title,
        }
    }
}

pub fn generate_short_id() -> String {
    let raw = Uuid::new_v4().simple().to_string();
    raw[..6].to_string()
}

pub fn parse_markdown_list(list_id: &str, content: &str) -> ParsedListFile {
    let lines: Vec<&str> = content.lines().collect();
    let mut index = 0;
    let mut title = None;
    let mut blocks = Vec::new();

    // Extract top-level H1 heading if present before tasks.
    while index < lines.len() {
        let trimmed = lines[index].trim();
        if trimmed.is_empty() {
            blocks.push(Block::Raw(lines[index].to_string()));
            index += 1;
            continue;
        }
        if title.is_none()
            && let Some(rest) = trimmed.strip_prefix("# ")
        {
            let heading = rest.trim();
            if !heading.is_empty() {
                title = Some(heading.to_string());
                index += 1;
                // Consume a single trailing blank line after the H1 heading so serialize stays tidy.
                if index < lines.len() && lines[index].trim().is_empty() {
                    index += 1;
                }
                continue;
            }
        }
        break;
    }

    let mut ordinal = 0usize;
    while index < lines.len() {
        let line = lines[index];
        if let Some(mut task) = parse_task_line(list_id, ordinal, line) {
            ordinal += 1;
            index += 1;
            let mut note_lines = Vec::new();
            while index < lines.len() {
                let next = lines[index];
                if let Some(note_body) = parse_indented_note_line(next) {
                    if let Some(dir) = note_body.strip_prefix("[dir:").and_then(|s| s.strip_suffix(']')) {
                        let trimmed_dir = dir.trim();
                        if !trimmed_dir.is_empty() {
                            task.directory = Some(trimmed_dir.to_string());
                        }
                    } else if let Some(chat) = note_body.strip_prefix("[chat:").and_then(|s| s.strip_suffix(']')) {
                        let trimmed_chat = chat.trim();
                        if !trimmed_chat.is_empty() {
                            task.chat_session_id = Some(trimmed_chat.to_string());
                        }
                    } else {
                        note_lines.push(note_body.to_string());
                    }
                    index += 1;
                } else {
                    break;
                }
            }
            task.notes = note_lines.join("\n");
            blocks.push(Block::Task(task));
        } else {
            blocks.push(Block::Raw(line.to_string()));
            index += 1;
        }
    }

    ParsedListFile { blocks, title }
}

pub fn serialize_markdown_list(default_title: &str, file: &ParsedListFile) -> String {
    let heading = file.title.as_deref().unwrap_or(default_title);
    let mut out = format!("# {heading}\n\n");

    // Skip leading blank Raw lines so we do not accumulate extra newlines on repeated saves.
    let start = file
        .blocks
        .iter()
        .position(|b| !matches!(b, Block::Raw(line) if line.trim().is_empty()))
        .unwrap_or(file.blocks.len());

    for block in &file.blocks[start..] {
        match block {
            Block::Raw(line) => {
                out.push_str(line);
                out.push('\n');
            }
            Block::Task(task) => {
                out.push_str(&format_task_block(task));
            }
        }
    }

    while out.ends_with("\n\n\n") {
        out.pop();
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn format_task_block(task: &TaskRecord) -> String {
    let check = match task.status {
        TodoStatus::Cancelled => "-",
        TodoStatus::Done => "x",
        TodoStatus::Active | TodoStatus::Paused | TodoStatus::Waiting => " ",
    };
    let mut line = format!("- [{check}] {}", task.title.trim());

    if task.important {
        line.push_str(" ★");
    }
    if task.my_day {
        line.push_str(" @today");
    }
    match task.status {
        TodoStatus::Waiting => line.push_str(" @waiting"),
        TodoStatus::Paused => line.push_str(" @paused"),
        TodoStatus::Active | TodoStatus::Cancelled | TodoStatus::Done => {}
    }
    if let Some(due) = &task.due_date {
        line.push_str(&format!(" 📅{due}"));
    }
    if task.status.is_closed()
        && let Some(done_date) = &task.completed_date
    {
        line.push_str(&format!(" ✅{done_date}"));
    }
    if task.explicit_id {
        line.push_str(&format!(" ^{}", task.id));
    }
    line.push('\n');

    if !task.notes.trim().is_empty() {
        for note_line in task.notes.lines() {
            if note_line.is_empty() {
                line.push_str("  >\n");
            } else {
                line.push_str(&format!("  > {note_line}\n"));
            }
        }
    }
    if let Some(dir) = &task.directory
        && !dir.trim().is_empty()
    {
        line.push_str(&format!("  > [dir:{}]\n", dir.trim()));
    }
    if let Some(chat) = &task.chat_session_id
        && !chat.trim().is_empty()
    {
        line.push_str(&format!("  > [chat:{}]\n", chat.trim()));
    }

    line
}

fn parse_indented_note_line(line: &str) -> Option<&str> {
    if !line.starts_with("  ") && !line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix('>') {
        Some(rest.strip_prefix(' ').unwrap_or(rest))
    } else {
        None
    }
}

fn parse_task_line(list_id: &str, ordinal: usize, line: &str) -> Option<TaskRecord> {
    let trimmed = line.trim_start();
    // Only top-level tasks (0 or 1 leading space) are treated as list items.
    if line.len() - trimmed.len() >= 2 {
        return None;
    }

    let (mut status, rest) = if let Some(r) = trimmed.strip_prefix("- [ ] ") {
        (TodoStatus::Active, r)
    } else if let Some(r) = trimmed
        .strip_prefix("- [x] ")
        .or_else(|| trimmed.strip_prefix("- [X] "))
    {
        (TodoStatus::Done, r)
    } else if let Some(r) = trimmed.strip_prefix("- [-] ") {
        (TodoStatus::Cancelled, r)
    } else if let Some(r) = trimmed.strip_prefix("* [ ] ") {
        (TodoStatus::Active, r)
    } else if let Some(r) = trimmed.strip_prefix("* [-] ") {
        (TodoStatus::Cancelled, r)
    } else {
        let r = trimmed
            .strip_prefix("* [x] ")
            .or_else(|| trimmed.strip_prefix("* [X] "))?;
        (TodoStatus::Done, r)
    };

    let mut important = false;
    let mut my_day = false;
    let mut due_date = None;
    let mut completed_date = None;
    let mut explicit_id = None;
    let mut title_tokens = Vec::new();

    let tokens: Vec<&str> = rest.split_whitespace().collect();
    for (idx, &token) in tokens.iter().enumerate() {
        if idx + 1 == tokens.len()
            && let Some(raw_id) = token.strip_prefix('^')
            && (4..=16).contains(&raw_id.len())
            && raw_id.chars().all(|c| c.is_ascii_alphanumeric())
        {
            explicit_id = Some(raw_id.to_string());
            continue;
        }
        if token == "★" || token == "⭐" {
            important = true;
            continue;
        }
        if token == "@today" || token == "@myday" {
            my_day = true;
            continue;
        }
        if token == "@waiting" {
            if status == TodoStatus::Active {
                status = TodoStatus::Waiting;
            }
            continue;
        }
        if token == "@paused" {
            if status == TodoStatus::Active {
                status = TodoStatus::Paused;
            }
            continue;
        }
        if token == "@cancelled" {
            if !status.is_done() {
                status = TodoStatus::Cancelled;
            }
            continue;
        }
        if let Some(date) = token.strip_prefix('📅')
            && is_valid_date(date)
        {
            due_date = Some(date.to_string());
            continue;
        }
        if let Some(date) = token.strip_prefix("@due(").and_then(|s| s.strip_suffix(')'))
            && is_valid_date(date)
        {
            due_date = Some(date.to_string());
            continue;
        }
        if let Some(date) = token.strip_prefix('✅')
            && is_valid_date(date)
        {
            completed_date = Some(date.to_string());
            continue;
        }
        title_tokens.push(token);
    }

    let title = title_tokens.join(" ");
    if title.is_empty() {
        return None;
    }

    let (id, has_explicit_id) = match explicit_id {
        Some(id) => (id, true),
        None => (fallback_id(list_id, ordinal, &title), false),
    };

    Some(TaskRecord {
        chat_session_id: None,
        completed: status.is_done(),
        completed_date,
        directory: None,
        due_date,
        explicit_id: has_explicit_id,
        id,
        important,
        my_day,
        notes: String::new(),
        status,
        title,
    })
}

fn fallback_id(list_id: &str, ordinal: usize, title: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in format!("{list_id}:{ordinal}:{title}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("f{:05x}", hash & 0xfffff)
}

#[cfg(test)]
mod tests {
    use super::{Block, parse_markdown_list, serialize_markdown_list};

    #[test]
    fn roundtrips_metadata_notes_and_custom_sections() {
        let source = "\
# 工作

## 本周重点
- [ ] 梳理 Ontology 评估基线方案 ★ @today 📅2026-12-05 ^a1b2c3
  > 先对齐评测集指标
  > 周四前出初稿
  > [dir:/tmp/ontology]
  > [chat:sess-42]
- [x] 备份邮件归档 ✅2026-12-03 ^d4e5f6
";
        let parsed = parse_markdown_list("Work", source);
        assert_eq!(parsed.title.as_deref(), Some("工作"));
        let tasks: Vec<_> = parsed
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Task(t) => Some(t),
                Block::Raw(_) => None,
            })
            .collect();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "梳理 Ontology 评估基线方案");
        assert!(tasks[0].important);
        assert!(tasks[0].my_day);
        assert_eq!(tasks[0].due_date.as_deref(), Some("2026-12-05"));
        assert_eq!(tasks[0].notes, "先对齐评测集指标\n周四前出初稿");
        assert_eq!(tasks[0].directory.as_deref(), Some("/tmp/ontology"));
        assert_eq!(tasks[0].chat_session_id.as_deref(), Some("sess-42"));
        assert_eq!(tasks[0].id, "a1b2c3");

        let serialized = serialize_markdown_list("Work", &parsed);
        assert_eq!(serialized, source);
    }

    #[test]
    fn parses_handwritten_obsidian_tasks_without_block_ids() {
        let source = "# 收集箱\n\n- [ ] 随手记一件事 @today\n";
        let parsed = parse_markdown_list("Inbox", source);
        let Block::Task(task) = &parsed.blocks[0] else {
            panic!("expected task");
        };
        assert_eq!(task.title, "随手记一件事");
        assert!(task.my_day);
        assert!(!task.explicit_id);
        assert_eq!(task.id.len(), 6);
    }

    #[test]
    fn roundtrips_workflow_statuses_and_obsidian_cancelled_checkbox() {
        let source = "\
# 事项

- [ ] 等开源社区回复 @waiting ^w12345
- [ ] Daybreak 方案 @paused ^p12345
- [-] 机票降价监控 ✅2026-12-03 ^c12345
";
        let parsed = parse_markdown_list("Inbox", source);
        let tasks: Vec<_> = parsed
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Task(t) => Some(t),
                Block::Raw(_) => None,
            })
            .collect();
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].status, crate::model::TodoStatus::Waiting);
        assert_eq!(tasks[1].status, crate::model::TodoStatus::Paused);
        assert_eq!(tasks[2].status, crate::model::TodoStatus::Cancelled);
        assert!(!tasks[2].completed);

        let serialized = serialize_markdown_list("Inbox", &parsed);
        assert_eq!(serialized, source);
    }

    #[test]
    fn parses_quick_add_shorthand_tokens() {
        let parsed = super::parse_quick_input("整理 Ontology 评审 ! @today @waiting due:2026-12-10");
        assert_eq!(parsed.title, "整理 Ontology 评审");
        assert!(parsed.important);
        assert!(parsed.my_day);
        assert_eq!(parsed.status, crate::model::TodoStatus::Waiting);
        assert_eq!(parsed.due_date.as_deref(), Some("2026-12-10"));
    }
}
