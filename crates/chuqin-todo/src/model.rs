use serde::{Deserialize, Serialize};

pub const INBOX_LIST_ID: &str = "Inbox";
pub const DEFAULT_INBOX_TITLE: &str = "收集箱";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    All,
    Completed,
    Important,
    Inbox,
    #[default]
    MyDay,
    Planned,
    Waiting,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    #[default]
    Active,
    Cancelled,
    Done,
    Paused,
    Waiting,
}

impl TodoStatus {
    pub fn is_closed(self) -> bool {
        matches!(self, Self::Cancelled | Self::Done)
    }

    pub fn is_deferred(self) -> bool {
        matches!(self, Self::Paused | Self::Waiting)
    }

    pub fn is_done(self) -> bool {
        self == Self::Done
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct TodoItem {
    pub chat_session_id: Option<String>,
    pub completed: bool,
    pub completed_date: Option<String>,
    pub directory: Option<String>,
    pub due_date: Option<String>,
    pub id: String,
    pub important: bool,
    pub list_id: String,
    pub list_title: String,
    pub my_day: bool,
    pub notes: String,
    #[serde(default)]
    pub status: TodoStatus,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TodoListSummary {
    pub active_count: usize,
    pub completed_count: usize,
    pub id: String,
    pub is_inbox: bool,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TodoSnapshot {
    pub items: Vec<TodoItem>,
    pub lists: Vec<TodoListSummary>,
    pub today: String,
    pub todo_dir: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CreateTaskInput {
    pub chat_session_id: Option<String>,
    pub directory: Option<String>,
    pub due_date: Option<String>,
    #[serde(default)]
    pub important: bool,
    pub list_id: Option<String>,
    #[serde(default)]
    pub my_day: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub status: TodoStatus,
    pub title: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct UpdateTaskInput {
    pub chat_session_id: Option<Option<String>>,
    pub completed: Option<bool>,
    pub directory: Option<Option<String>>,
    pub due_date: Option<Option<String>>,
    pub important: Option<bool>,
    pub list_id: Option<String>,
    pub my_day: Option<bool>,
    pub notes: Option<String>,
    pub status: Option<TodoStatus>,
    pub title: Option<String>,
}

pub fn is_valid_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes
            .iter()
            .enumerate()
            .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = date[..4].parse().unwrap_or(0);
    let month: usize = date[5..7].parse().unwrap_or(0);
    let day: u32 = date[8..].parse().unwrap_or(0);
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let max_day = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
    (1..=max_day).contains(&day)
}
