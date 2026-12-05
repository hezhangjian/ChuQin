pub mod adapters;
pub mod controller;
pub mod model;
pub mod process;

pub use adapters::{AgentConfig, AgentEvent, AgentKind, DetectedAgent, RunRequest, detect_available_agents};
pub use controller::{AgentController, ControllerSnapshot, PruneReport, StorageStats};
pub use model::{ChatEntry, ChatSession, ChatStoreState, EntryKind, RetentionPolicy, SessionStatus};
