//! `[notify]`: desktop notifications (org.freedesktop.Notifications) for
//! what happens while you look elsewhere. File, folder and server names
//! are left out while a screen is shared, as previews blur.

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Notify {
    /// A drive or phone was mounted.
    pub mounted: bool,
    /// A drive was ejected or unmounted: safe to remove.
    pub safe_to_remove: bool,
    /// A copy, move or delete finished that took `task_secs` or longer,
    /// while the window was hidden or not focused.
    pub tasks: bool,
    /// How long a task must have run to be told (seconds).
    #[schemars(range(max = 3600))]
    pub task_secs: u32,
    /// Also when the window is focused.
    pub tasks_focused: bool,
    /// A task, mount or connection failed.
    pub failed: bool,
    /// A server went away, and came back.
    pub servers: bool,
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            mounted: true,
            safe_to_remove: true,
            tasks: true,
            task_secs: 5,
            tasks_focused: false,
            failed: true,
            servers: true,
        }
    }
}
