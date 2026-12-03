//! Which `[[sort.folder]]` rule a folder takes: the first whose folder it
//! is (or is under, with `subfolders`).

use std::path::{Path, PathBuf};

use spectra_files_core::config::FolderSort;

use crate::places::dirs::user_dirs;

/// A rule's folder: `/abs`, `~` or `~/…`, else an XDG user dir's name
/// (`download` or `downloads`, any case).
pub fn target(path: &str, home: &Path, config_home: &Path) -> Option<PathBuf> {
    if path.starts_with('/') {
        return Some(PathBuf::from(path));
    }
    if path == "~" {
        return Some(home.to_path_buf());
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return Some(home.join(rest));
    }
    let want = path.to_uppercase();
    user_dirs(config_home, home)
        .into_iter()
        .find(|d| d.key == want || format!("{}S", d.key) == want)
        .map(|d| d.path)
}

pub fn find<'a>(
    rules: &'a [FolderSort],
    dir: &Path,
    home: &Path,
    config_home: &Path,
) -> Option<&'a FolderSort> {
    rules.iter().find(|r| {
        target(&r.path, home, config_home)
            .is_some_and(|t| dir == t || (r.subfolders && dir.starts_with(&t)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_names_home_and_absolute_paths() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let cfg = home.join(".config");
        std::fs::create_dir_all(home.join("Herunterladen/sub")).unwrap();
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::write(
            cfg.join("user-dirs.dirs"),
            "XDG_DOWNLOAD_DIR=\"$HOME/Herunterladen\"\n",
        )
        .unwrap();
        let dl = home.join("Herunterladen");
        assert_eq!(target("download", &home, &cfg), Some(dl.clone()));
        assert_eq!(target("Downloads", &home, &cfg), Some(dl.clone()));
        assert_eq!(target("~/x", &home, &cfg), Some(home.join("x")));
        assert_eq!(target("/srv", &home, &cfg), Some(PathBuf::from("/srv")));
        assert_eq!(target("music", &home, &cfg), None, "not there");

        let mut rules = vec![FolderSort::downloads()];
        assert!(find(&rules, &dl, &home, &cfg).is_some());
        assert!(find(&rules, &dl.join("sub"), &home, &cfg).is_none());
        rules[0].subfolders = true;
        assert!(find(&rules, &dl.join("sub"), &home, &cfg).is_some());
        assert!(find(&rules, &home, &home, &cfg).is_none());
    }
}
