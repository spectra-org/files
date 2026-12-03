//! What you pinned (`b`) and hid (`d`) in Places: Files' own state
//! (`<state>/places.json`), never the config file. A key is a place's
//! identity: a device's id, a server's location (however written,
//! `uri::same`), a folder's path.

use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_files_core::uri::same;

use super::recent::unique;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marks {
    /// Pinned servers (locations) and folders (paths), in pin order.
    pub pins: Vec<String>,
    /// Hidden places, devices, servers and `g n` suggestions.
    pub hidden: Vec<String>,
}

impl Marks {
    pub fn pinned(&self, key: &str) -> bool {
        self.pins.iter().any(|k| same(k, key))
    }

    pub fn is_hidden(&self, key: &str) -> bool {
        self.hidden.iter().any(|k| same(k, key))
    }

    /// Pins or unpins `key`; true when it is pinned now.
    pub fn toggle_pin(&mut self, key: &str) -> bool {
        toggle(&mut self.pins, key)
    }

    /// Hides or shows `key` again; true when it is hidden now.
    pub fn toggle_hidden(&mut self, key: &str) -> bool {
        toggle(&mut self.hidden, key)
    }

    /// Shows `key` again, however it was written (a forgotten server).
    pub fn unhide(&mut self, key: &str) -> bool {
        let n = self.hidden.len();
        self.hidden.retain(|k| !same(k, key));
        self.hidden.len() != n
    }
}

fn toggle(list: &mut Vec<String>, key: &str) -> bool {
    if list.iter().any(|k| same(k, key)) {
        list.retain(|k| !same(k, key));
        false
    } else {
        list.push(key.to_string());
        true
    }
}

/// The marks, each place once (older files could repeat one).
pub fn load(state: &Path) -> Marks {
    std::fs::read_to_string(state.join("places.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Marks>(&t).ok())
        .map(|m| Marks {
            pins: unique(&m.pins),
            hidden: unique(&m.hidden),
        })
        .unwrap_or_default()
}

pub fn save(state: &Path, m: &Marks) -> std::io::Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = state.join("places.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(m).unwrap_or_default())?;
    std::fs::rename(tmp, state.join("places.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_and_hidden_kept_on_disk() {
        let t = tempfile::tempdir().unwrap();
        let mut m = load(t.path());
        assert!(m.toggle_pin("sftp://a/"));
        assert!(m.toggle_hidden("sftp://b/"));
        assert!(m.toggle_hidden("vol:1"));
        assert!(!m.toggle_hidden("vol:1"));
        save(t.path(), &m).unwrap();
        let back = load(t.path());
        assert!(back.pinned("sftp://a/") && back.is_hidden("sftp://b/"));
        assert!(!back.is_hidden("vol:1"));
    }
}
