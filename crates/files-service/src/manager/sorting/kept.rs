//! Sorts changed with `,` per folder (157): Files' own state
//! (`<state>/sort.json` with `[sort] remember = "state"`), never the
//! config file.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use spectra_files_core::config::{Groups, Linemode, SortBy};

/// A folder's sort as you left it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub by: SortBy,
    pub reverse: bool,
    pub dir_first: bool,
    pub linemode: Linemode,
    pub groups: Groups,
}

/// The kept sorts by folder path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptSorts {
    pub folders: BTreeMap<String, Kept>,
}

impl KeptSorts {
    pub fn get(&self, dir: &Path) -> Option<&Kept> {
        self.folders.get(&*dir.to_string_lossy())
    }

    pub fn keep(&mut self, dir: &Path, k: Kept) {
        self.folders.insert(dir.to_string_lossy().into_owned(), k);
    }

    /// True when there was one.
    pub fn forget(&mut self, dir: &Path) -> bool {
        self.folders.remove(&*dir.to_string_lossy()).is_some()
    }
}

pub fn load(state: &Path) -> KeptSorts {
    std::fs::read_to_string(state.join("sort.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(state: &Path, k: &KeptSorts) -> std::io::Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = state.join("sort.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(k).unwrap_or_default())?;
    std::fs::rename(tmp, state.join("sort.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_across_a_save_and_load() {
        let t = tempfile::tempdir().unwrap();
        let mut k = KeptSorts::default();
        let dir = Path::new("/home/u/Downloads");
        k.keep(
            dir,
            Kept {
                by: SortBy::Size,
                reverse: true,
                dir_first: false,
                linemode: Linemode::Size,
                groups: Groups::Off,
            },
        );
        save(t.path(), &k).unwrap();
        let back = load(t.path());
        assert_eq!(back, k);
        assert_eq!(back.get(dir).unwrap().by, SortBy::Size);
        let mut back = back;
        assert!(back.forget(dir));
        assert!(!back.forget(dir));
        assert_eq!(load(&t.path().join("none")), KeptSorts::default());
    }
}
