//! The folder cache: every folder a tab shows (its own, the parent, the
//! hovered one's preview) read once and again when the watcher says it
//! changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::fs::{self, Entry};

#[derive(Clone, Debug, Default)]
pub struct Folder {
    pub entries: Vec<Arc<Entry>>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Folders {
    map: HashMap<PathBuf, Folder>,
    /// Folders read new, or read again with another listing, since `take_fresh`.
    fresh: Vec<PathBuf>,
}

impl Folders {
    pub fn get(&mut self, dir: &Path) -> &Folder {
        if !self.map.contains_key(dir) {
            self.fresh.push(dir.to_path_buf());
        }
        self.map
            .entry(dir.to_path_buf())
            .or_insert_with(|| match fs::list(dir) {
                Ok(entries) => Folder {
                    entries,
                    error: None,
                },
                Err(e) => Folder {
                    entries: Vec::new(),
                    error: Some(e.to_string()),
                },
            })
    }

    /// Reads a folder again, keeping the last listing when that fails.
    pub fn reread(&mut self, dir: &Path) {
        match fs::list(dir) {
            Ok(entries) => {
                if self.map.get(dir).is_none_or(|f| f.entries != entries) {
                    self.fresh.push(dir.to_path_buf());
                }
                self.map.insert(
                    dir.to_path_buf(),
                    Folder {
                        entries,
                        error: None,
                    },
                );
            }
            Err(e) if !self.map.contains_key(dir) => {
                self.map.insert(
                    dir.to_path_buf(),
                    Folder {
                        entries: Vec::new(),
                        error: Some(e.to_string()),
                    },
                );
            }
            Err(_) => {}
        }
    }

    /// Forget a folder (read again on the next `get`).
    pub fn invalidate(&mut self, dir: &Path) {
        self.map.remove(dir);
    }

    /// Keep only these folders.
    pub fn retain(&mut self, keep: &[PathBuf]) {
        self.map.retain(|k, _| keep.contains(k));
    }

    pub fn cached(&self) -> Vec<PathBuf> {
        self.map.keys().cloned().collect()
    }

    /// What was read new since the last call (each once).
    pub fn take_fresh(&mut self) -> Vec<PathBuf> {
        let mut f = std::mem::take(&mut self.fresh);
        f.sort();
        f.dedup();
        f
    }
}
