//! What a command asks of the service: drained after every call.

use std::collections::BTreeSet;

use spectra_files_core::model::{Ask, Notice, PickResult, Spot};

use crate::open::Spawn;
use crate::tasks::Job;

#[derive(Default, Debug)]
pub struct Out {
    /// Sessions whose view may have changed.
    pub dirty: BTreeSet<String>,
    pub asks: Vec<(String, Ask)>,
    pub ask_done: Vec<(String, u64)>,
    pub notices: Vec<(String, Notice)>,
    pub clipboard: Vec<(String, String)>,
    /// Files to put on the system clipboard (Ctrl+C, Ctrl+X): the session, the files, cut or copy.
    pub clip_set: Option<(String, Vec<std::path::PathBuf>, bool)>,
    /// Sessions that asked for the Places popup's rows (`places --list`).
    pub places: Vec<String>,
    /// Sessions that asked for the settings page (`settings`).
    pub settings: Vec<String>,
    /// Sessions whose window closes.
    pub close: Vec<String>,
    pub jobs: Vec<Job>,
    /// Programs started for the user (openers, a terminal, orphan shell
    /// commands): each in its own scope (`Spawner::open`).
    pub spawns: Vec<Spawn>,
    /// Picks that ended (the session is gone).
    pub picked: Vec<(String, PickResult)>,
    pub cancel_tasks: Vec<u64>,
    /// For the `Mounts` port.
    pub mounts: Vec<crate::places::MountCmd>,
    /// Passwords to keep once their mount worked.
    pub remember: Vec<super::mounts::Remember>,
    /// The recent servers changed (saved).
    pub recent: bool,
    /// Pins or hidden places changed (saved).
    pub marks: bool,
    /// Desktop notifications to send (`[notify]` decides).
    pub notes: Vec<crate::notify::Note>,
    /// Spot tables for the windows of these sessions (`spot`).
    pub spots: Vec<(String, Spot)>,
    /// The shell prompt's history changed (saved).
    pub history: bool,
    /// Searches and fuzzy lists to start, and those to stop.
    pub runs: Vec<crate::search::Run>,
    pub stop_runs: Vec<u64>,
    /// A fuzzy list's next items: session, ask, items, done.
    pub ask_more: Vec<(String, u64, Vec<String>, bool)>,
    /// Folders entered, for `zoxide add`.
    pub zoxide: Vec<std::path::PathBuf>,
    /// The kept sorts changed (saved with `[sort] remember = "state"`).
    pub sorts: bool,
    /// The pickers' remembered folders changed (`picks.json`, 158).
    pub picks: bool,
    /// Answers to running tasks' questions (task id; None: Esc).
    pub replies: Vec<(u64, Option<crate::places::Secret>)>,
    /// Nextcloud overlays to send.
    pub nc_panels: Vec<(String, spectra_files_core::model::NcPanel)>,
    /// Addresses the window opens in the browser (the user pressed for it).
    pub urls: Vec<(String, String)>,
}

impl Out {
    pub fn take(&mut self) -> Out {
        std::mem::take(self)
    }
}
