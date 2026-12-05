use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapters::AgentConfig;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Failed,
    #[default]
    Idle,
    Interrupted,
    Running,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Assistant,
    Error,
    Notice,
    Tool,
    User,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ChatEntry {
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub failed: bool,
    pub id: String,
    pub kind: EntryKind,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatSession {
    pub agent: AgentConfig,
    #[serde(default)]
    pub archived: bool,
    pub created_at: u64,
    pub directory: String,
    #[serde(default)]
    pub draft: String,
    pub entries: Vec<ChatEntry>,
    pub id: String,
    #[serde(default)]
    pub linked_todo_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub remote_session_id: Option<String>,
    #[serde(default)]
    pub status: SessionStatus,
    pub title: String,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RetentionPolicy {
    #[serde(default)]
    pub auto_prune_on_startup: bool,
    #[serde(default = "default_true")]
    pub clean_remote_sessions: bool,
    #[serde(default = "default_keep_recent")]
    pub keep_recent: usize,
    #[serde(default = "default_max_age_days")]
    pub max_age_days: u64,
    #[serde(default = "default_true")]
    pub prune_archived_only: bool,
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            auto_prune_on_startup: false,
            clean_remote_sessions: true,
            keep_recent: default_keep_recent(),
            max_age_days: default_max_age_days(),
            prune_archived_only: true,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_keep_recent() -> usize {
    20
}

fn default_max_age_days() -> u64 {
    30
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ChatStoreState {
    pub agent: AgentConfig,
    pub default_directory: String,
    #[serde(default)]
    pub new_agent: Option<AgentConfig>,
    #[serde(default)]
    pub new_directory: Option<String>,
    #[serde(default)]
    pub new_draft: String,
    #[serde(default)]
    pub pending_todo_id: Option<String>,
    #[serde(default)]
    pub recent_directories: Vec<String>,
    #[serde(default)]
    pub retention: RetentionPolicy,
    #[serde(default)]
    pub selected_session_id: Option<String>,
    #[serde(default)]
    pub sessions: Vec<ChatSession>,
    pub version: u32,
}

impl ChatStoreState {
    pub fn with_default_dir(default_directory: String) -> Self {
        Self {
            agent: AgentConfig::default(),
            default_directory: default_directory.clone(),
            new_agent: None,
            new_directory: Some(default_directory.clone()),
            new_draft: String::new(),
            pending_todo_id: None,
            recent_directories: vec![default_directory],
            retention: RetentionPolicy::default(),
            selected_session_id: None,
            sessions: Vec::new(),
            version: 1,
        }
    }

    pub fn recover_after_restart(&mut self) -> bool {
        let mut changed = false;
        for session in &mut self.sessions {
            if session.status == SessionStatus::Running {
                session.status = SessionStatus::Interrupted;
                changed = true;
            }
        }
        changed
    }

    pub fn record_recent_directory(&mut self, dir: &str) {
        let trimmed = dir.trim();
        if trimmed.is_empty() {
            return;
        }
        self.recent_directories.retain(|existing| existing != trimmed);
        self.recent_directories.insert(0, trimmed.to_string());
        if self.recent_directories.len() > 8 {
            self.recent_directories.truncate(8);
        }
    }
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
