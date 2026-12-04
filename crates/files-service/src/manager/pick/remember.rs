//! Where pickers open (158): the folder you last picked in, per app (its
//! portal app id, else the window class the picker window reports) and
//! for all apps (""). Files' state, `<state>/picks.json`; never the config.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use spectra_files_core::config::PickRemember;

/// The key every pick also updates: the last folder of any app.
pub const ANY: &str = "";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PickDirs {
    pub dirs: BTreeMap<String, String>,
}

impl PickDirs {
    /// Where a pick of `app` opens, as `how` says (a folder that is gone
    /// does not count).
    pub fn recall(&self, how: PickRemember, app: &str) -> Option<PathBuf> {
        let get = |k: &str| self.dirs.get(k).map(PathBuf::from).filter(|p| p.is_dir());
        match how {
            PickRemember::Off => None,
            PickRemember::Shared => get(ANY),
            // An app seen first opens where any app last picked.
            PickRemember::App => get(app).or_else(|| get(ANY)),
        }
    }

    /// A pick of `app` ended in `dir`; true when anything changed.
    pub fn keep(&mut self, how: PickRemember, app: &str, dir: &Path) -> bool {
        if how == PickRemember::Off {
            return false;
        }
        let d = dir.to_string_lossy().into_owned();
        let mut changed = self.dirs.insert(ANY.into(), d.clone()).as_ref() != Some(&d);
        if how == PickRemember::App && !app.is_empty() {
            changed |= self.dirs.insert(app.into(), d.clone()).as_ref() != Some(&d);
        }
        changed
    }
}

pub fn load(state: &Path) -> PickDirs {
    std::fs::read_to_string(state.join("picks.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(state: &Path, p: &PickDirs) -> std::io::Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = state.join("picks.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(p).unwrap_or_default())?;
    std::fs::rename(tmp, state.join("picks.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_app_then_any_and_kept_across_a_save() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut p = PickDirs::default();
        assert!(p.keep(PickRemember::App, "firefox", &a));
        assert!(p.keep(PickRemember::App, "gimp", &b));
        assert!(!p.keep(PickRemember::App, "gimp", &b), "nothing new");
        assert_eq!(p.recall(PickRemember::App, "firefox"), Some(a.clone()));
        assert_eq!(
            p.recall(PickRemember::App, "other"),
            Some(b.clone()),
            "new app: any app's"
        );
        assert_eq!(
            p.recall(PickRemember::App, ""),
            Some(b.clone()),
            "no id: any app's"
        );
        assert_eq!(p.recall(PickRemember::Shared, "firefox"), Some(b.clone()));
        assert!(!p.keep(PickRemember::Off, "firefox", &b));
        assert_eq!(p.recall(PickRemember::Off, "firefox"), None);
        save(t.path(), &p).unwrap();
        assert_eq!(load(t.path()), p);
        std::fs::remove_dir(&a).unwrap();
        assert_eq!(
            p.recall(PickRemember::App, "firefox"),
            Some(b),
            "gone: any app's"
        );
    }
}
