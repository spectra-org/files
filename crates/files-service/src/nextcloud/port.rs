//! The sync port (179): what a row and a synced folder's own row show,
//! whichever provider answers. Adapters: Spectra's sync service (`Nc`,
//! 174) and the official desktop client (`client::Client`). The manager
//! picks one at a time (`Manager::sync`): Spectra's service if it answers,
//! else the client, else none.

use std::path::Path;

pub trait SyncStates {
    /// The state of `name` in `dir` as a row shows it (`Row::nc`) and
    /// whether it is shared; `None` outside every synced folder.
    fn state_of(&self, dir: &Path, name: &str) -> Option<(String, bool)>;
    /// A synced folder's own state (its row in the parent, a place).
    fn root_state(&self, path: &Path) -> Option<&'static str>;
}

impl SyncStates for super::Nc {
    fn state_of(&self, dir: &Path, name: &str) -> Option<(String, bool)> {
        super::Nc::state_of(self, dir, name)
    }
    fn root_state(&self, path: &Path) -> Option<&'static str> {
        super::Nc::root_state(self, path)
    }
}

impl SyncStates for super::client::Client {
    fn state_of(&self, dir: &Path, name: &str) -> Option<(String, bool)> {
        super::client::Client::state_of(self, dir, name)
    }
    fn root_state(&self, path: &Path) -> Option<&'static str> {
        super::client::Client::root_state(self, path)
    }
}
