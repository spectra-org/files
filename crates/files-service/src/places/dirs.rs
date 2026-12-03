//! The Places section from files: the XDG user dirs (`user-dirs.dirs`),
//! GTK's bookmarks (`gtk-3.0/bookmarks`, read only) and the trash's count.

use std::path::{Path, PathBuf};

/// One user dir: its XDG name (`DOWNLOAD`) and path.
#[derive(Clone, Debug, PartialEq)]
pub struct UserDir {
    pub key: String,
    pub path: PathBuf,
}

/// `XDG_<KEY>_DIR="$HOME/…"` lines, in the order Nautilus shows them; dirs
/// that are home itself or missing are left out.
pub fn user_dirs(config_home: &Path, home: &Path) -> Vec<UserDir> {
    const ORDER: [&str; 8] = [
        "DESKTOP",
        "DOCUMENTS",
        "DOWNLOAD",
        "MUSIC",
        "PICTURES",
        "VIDEOS",
        "PUBLICSHARE",
        "TEMPLATES",
    ];
    let text = std::fs::read_to_string(config_home.join("user-dirs.dirs")).unwrap_or_default();
    let mut found: Vec<UserDir> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let Some(key) = k.strip_prefix("XDG_").and_then(|k| k.strip_suffix("_DIR")) else {
            continue;
        };
        let v = v.trim().trim_matches('"');
        let path = match v.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None if v.starts_with('/') => PathBuf::from(v),
            None => continue,
        };
        found.push(UserDir {
            key: key.to_string(),
            path,
        });
    }
    if found.is_empty() {
        for (k, n) in [
            ("DESKTOP", "Desktop"),
            ("DOCUMENTS", "Documents"),
            ("DOWNLOAD", "Downloads"),
            ("MUSIC", "Music"),
            ("PICTURES", "Pictures"),
            ("VIDEOS", "Videos"),
            ("TEMPLATES", "Templates"),
            ("PUBLICSHARE", "Public"),
        ] {
            found.push(UserDir {
                key: k.into(),
                path: home.join(n),
            });
        }
    }
    let mut out: Vec<UserDir> = ORDER
        .iter()
        .filter_map(|k| found.iter().find(|d| d.key == *k).cloned())
        .collect();
    out.retain(|d| d.path != home && d.path.is_dir());
    out
}

/// GTK bookmarks: `file:///path [name]` lines become (path, name); others
/// (`sftp://…`) are servers: (uri, name).
/// Local bookmarks (path, name) and servers (uri, name).
pub type Bookmarks = (Vec<(PathBuf, String)>, Vec<(String, String)>);

pub fn gtk_bookmarks(config_home: &Path) -> Bookmarks {
    let text = std::fs::read_to_string(config_home.join("gtk-3.0/bookmarks")).unwrap_or_default();
    let mut local = Vec::new();
    let mut remote = Vec::new();
    for line in text.lines() {
        let (uri, name) = line.split_once(' ').unwrap_or((line, ""));
        if let Some(p) = uri.strip_prefix("file://") {
            local.push((PathBuf::from(decode(p)), name.trim().to_string()));
        } else if uri.contains("://") {
            remote.push((uri.to_string(), name.trim().to_string()));
        }
    }
    (local, remote)
}

/// `%20` and the like in a file:// URI.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// How many items the trash holds (`<data_home>/Trash/files`).
pub fn trash_count(data_home: &Path) -> u64 {
    std::fs::read_dir(data_home.join("Trash/files")).map_or(0, |d| d.count() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_and_bookmarks() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("h");
        let cfg = t.path().join("c");
        for d in ["Downloads", "Bilder", "My Stuff"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        std::fs::create_dir_all(cfg.join("gtk-3.0")).unwrap();
        std::fs::write(
            cfg.join("user-dirs.dirs"),
            "# x\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\nXDG_DESKTOP_DIR=\"$HOME/\"\nXDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\nXDG_MUSIC_DIR=\"$HOME/Music\"\n",
        )
        .unwrap();
        let d = user_dirs(&cfg, &home);
        let keys: Vec<_> = d.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(
            keys,
            ["DOWNLOAD", "PICTURES"],
            "home itself and missing dirs left out"
        );
        std::fs::write(
            cfg.join("gtk-3.0/bookmarks"),
            format!(
                "file://{}/My%20Stuff Stuff\nsftp://nas/srv NAS\nfile:///nowhere\n",
                home.display()
            ),
        )
        .unwrap();
        // Without user-dirs.dirs: the English names where they exist.
        std::fs::create_dir_all(home.join("Desktop")).unwrap();
        let none = user_dirs(&t.path().join("no-config"), &home);
        let keys: Vec<_> = none.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, ["DESKTOP", "DOWNLOAD"]);
        let (l, r) = gtk_bookmarks(&cfg);
        assert_eq!(l[0], (home.join("My Stuff"), "Stuff".to_string()));
        assert_eq!(r, [("sftp://nas/srv".to_string(), "NAS".to_string())]);
    }
}
