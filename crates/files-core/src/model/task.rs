use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    #[default]
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

/// One task in the task manager (`w`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TaskInfo {
    pub id: u64,
    /// copy | move | link | hardlink | trash | delete | shell (a command) |
    /// edit (a bulk rename's or create's editor) | extract (an archive) | undo | redo
    pub kind: String,
    /// "Copy clips.zip → ~/Backup" (names: the window only).
    pub title: String,
    pub state: TaskState,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub done_files: u64,
    pub total_files: u64,
    /// What went wrong, for `inspect`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<String>,
}

impl TaskInfo {
    pub fn running(&self) -> bool {
        matches!(self.state, TaskState::Waiting | TaskState::Running)
    }

    /// 0-1 by bytes, else by files.
    pub fn progress(&self) -> f64 {
        if self.total_bytes > 0 {
            self.done_bytes as f64 / self.total_bytes as f64
        } else if self.total_files > 0 {
            self.done_files as f64 / self.total_files as f64
        } else {
            0.0
        }
    }
}
