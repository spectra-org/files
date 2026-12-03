//! Folder icons (155, you: "common xdg dir names with more specialised
//! folder icons"): the XDG user dirs where `user-dirs.dirs` puts them
//! (localised names; English defaults without the file), home, a short
//! list of common dev and system folders by name, and `[icons]` from the
//! config (a name or a path → a Material Symbols name). Kinds, not colours:
//! the window draws every folder in the same accent.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use crate::places::dirs;

/// The icon kind of an XDG user dir key (`DOWNLOAD`).
pub fn user_dir_kind(key: &str) -> &'static str {
    match key {
        "DESKTOP" => "desktop",
        "DOCUMENTS" => "documents",
        "DOWNLOAD" => "downloads",
        "MUSIC" => "music",
        "PICTURES" => "pictures",
        "VIDEOS" => "videos",
        "TEMPLATES" => "templates",
        "PUBLICSHARE" => "public",
        _ => "folder",
    }
}

/// Common folders by name, kept short.
fn by_name(name: &str) -> Option<&'static str> {
    Some(match name {
        ".config" => "config",
        ".local" => "local",
        ".cache" => "cache",
        ".ssh" | ".gnupg" => "keys",
        "Projects" | "projects" | "src" | "code" | "dev" => "projects",
        ".git" => "git",
        "node_modules" => "packages",
        "target" | "build" | "dist" => "build",
        "Trash" | ".Trash" => "trash",
        n if n.starts_with(".Trash-") => "trash",
        _ => return None,
    })
}

/// Home and the user dirs: read once.
struct Known {
    home: PathBuf,
    dirs: Vec<(PathBuf, &'static str)>,
}

fn known() -> &'static Option<Known> {
    static K: OnceLock<Option<Known>> = OnceLock::new();
    K.get_or_init(|| {
        let home = PathBuf::from(std::env::var_os("HOME").filter(|h| !h.is_empty())?);
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        Some(Known {
            dirs: dirs::user_dirs(&config, &home)
                .into_iter()
                .map(|d| (d.path, user_dir_kind(&d.key)))
                .collect(),
            home,
        })
    })
}

/// `[icons]`, set by the service from the config: names, and paths with
/// `~` expanded.
type Overrides = (BTreeMap<String, String>, BTreeMap<PathBuf, String>);
static OVERRIDES: RwLock<Option<Overrides>> = RwLock::new(None);

pub fn set_overrides(map: &BTreeMap<String, String>, home: &Path) {
    let mut names = BTreeMap::new();
    let mut paths = BTreeMap::new();
    for (k, v) in map {
        if k.starts_with('/') || k.starts_with('~') {
            paths.insert(crate::fs::expand(k, home, home), v.clone());
        } else {
            names.insert(k.clone(), v.clone());
        }
    }
    *OVERRIDES.write().unwrap_or_else(|e| e.into_inner()) = Some((names, paths));
}

/// A folder's icon kind, `None`: the plain folder.
pub fn folder_kind(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    if let Some((names, paths)) = OVERRIDES.read().unwrap_or_else(|e| e.into_inner()).as_ref()
        && let Some(k) = paths.get(path).or_else(|| names.get(name.as_ref()))
    {
        return Some(k.clone());
    }
    if let Some(k) = known() {
        if path == k.home {
            return Some("home".into());
        }
        if let Some((_, kind)) = k.dirs.iter().find(|(p, _)| p == path) {
            return Some((*kind).into());
        }
    }
    by_name(&name).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_names_and_overrides() {
        assert_eq!(by_name(".git"), Some("git"));
        assert_eq!(by_name("node_modules"), Some("packages"));
        assert_eq!(by_name(".Trash-1000"), Some("trash"));
        assert_eq!(by_name("Holiday"), None);
        let t = tempfile::tempdir().unwrap();
        let notes = t.path().join("Notes");
        let mut m = BTreeMap::new();
        m.insert(
            notes.to_string_lossy().into_owned(),
            "edit_note".to_string(),
        );
        m.insert("vendor".to_string(), "inventory_2".to_string());
        set_overrides(&m, t.path());
        assert_eq!(folder_kind(&notes).as_deref(), Some("edit_note"));
        assert_eq!(
            folder_kind(&t.path().join("x/vendor")).as_deref(),
            Some("inventory_2")
        );
        assert_eq!(folder_kind(&t.path().join(".git")).as_deref(), Some("git"));
    }
}
