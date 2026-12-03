//! The settings page (156): every setting's value and whether the config
//! file sets it or it is the default. Read only: the owner's file is often
//! Nix's (home-manager), so nothing here writes or opens an editor on it.

use std::path::Path;

use spectra_files_core::Config;
use spectra_files_core::config::Source;
use spectra_files_core::model::{Setting, Settings};

/// Tables shown as one row each (their entries are many and nested).
const SUMMED: &[&str] = &[
    "keymap",
    "opener",
    "open",
    "icons",
    "places.bookmarks",
    "places.servers",
    "sort.folder",
];

/// The page for `cfg`, read from `src`.
pub fn page(cfg: &Config, src: &Source) -> Settings {
    let (kind, file) = match src {
        Source::App(p) => ("files.toml", Some(p.as_path())),
        Source::Spectra(p) => ("config.toml", Some(p.as_path())),
        Source::Default => ("none", None),
    };
    let text = file.and_then(|p| std::fs::read_to_string(p).ok());
    let mut set = text
        .as_deref()
        .and_then(|t| toml::from_str::<toml::Table>(t).ok())
        .unwrap_or_default();
    if kind == "config.toml" {
        set = match set.remove("files") {
            Some(toml::Value::Table(t)) => t,
            _ => toml::Table::new(),
        };
    }
    let all = serde_json::to_value(cfg).unwrap_or_default();
    let mut rows = Vec::new();
    flatten("", &all, &mut rows);
    for r in &mut rows {
        r.set = is_set(&set, &r.key);
    }
    Settings {
        file: file.map(|p| p.display().to_string()).unwrap_or_default(),
        kind: kind.into(),
        nix: file.is_some_and(in_nix_store),
        writable: file.is_some_and(writable),
        rows,
    }
}

fn flatten(prefix: &str, v: &serde_json::Value, out: &mut Vec<Setting>) {
    let row = |key: &str, value: String| Setting {
        key: key.to_string(),
        value,
        set: false,
    };
    match v {
        serde_json::Value::Object(m) if !SUMMED.contains(&prefix) => {
            for (k, v) in m {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&key, v, out);
            }
        }
        serde_json::Value::Object(_) | serde_json::Value::Array(_) if SUMMED.contains(&prefix) => {
            out.push(row(prefix, count(v)));
        }
        serde_json::Value::String(s) => out.push(row(prefix, format!("\"{s}\""))),
        other => out.push(row(prefix, other.to_string())),
    }
}

/// A summed table: how many entries it holds (bindings, openers, rules).
fn count(v: &serde_json::Value) -> String {
    match entries(v) {
        0 => "none".into(),
        1 => "1 entry".into(),
        n => format!("{n} entries"),
    }
}

fn entries(v: &serde_json::Value) -> usize {
    match v {
        serde_json::Value::Array(a) => a.len(),
        serde_json::Value::Object(m) => m.values().map(entries).sum(),
        serde_json::Value::Null => 0,
        _ => 1,
    }
}

/// Whether the file's table has `key` (dotted).
fn is_set(t: &toml::Table, key: &str) -> bool {
    let mut cur = t;
    let parts: Vec<&str> = key.split('.').collect();
    for (i, p) in parts.iter().enumerate() {
        match cur.get(*p) {
            Some(toml::Value::Table(next)) if i + 1 < parts.len() => cur = next,
            Some(_) => return true,
            None => return false,
        }
    }
    true
}

fn in_nix_store(p: &Path) -> bool {
    std::fs::canonicalize(p).is_ok_and(|r| r.starts_with("/nix/store"))
}

fn writable(p: &Path) -> bool {
    !in_nix_store(p) && std::fs::metadata(p).is_ok_and(|m| !m.permissions().readonly())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_of(text: &str, spectra: bool) -> Settings {
        let d = tempfile::tempdir().unwrap();
        let p = d
            .path()
            .join(if spectra { "config.toml" } else { "files.toml" });
        std::fs::write(&p, text).unwrap();
        let cfg = if spectra {
            spectra_files_core::config::file::parse_spectra_toml(text).unwrap()
        } else {
            spectra_files_core::config::file::parse_files_toml(text).unwrap()
        };
        let src = if spectra {
            Source::Spectra(p)
        } else {
            Source::App(p)
        };
        page(&cfg, &src)
    }

    fn row<'a>(s: &'a Settings, key: &str) -> &'a Setting {
        s.rows.iter().find(|r| r.key == key).expect(key)
    }

    #[test]
    fn says_what_the_file_sets_and_what_is_default() {
        let s = page_of(
            "[mgr]\nshow_hidden = true\n\n[[keymap.mgr.prepend_keymap]]\non = \"z\"\nrun = \"noop\"\n",
            false,
        );
        assert_eq!(s.kind, "files.toml");
        assert!(s.writable && !s.nix);
        let h = row(&s, "mgr.show_hidden");
        assert!(h.set);
        assert_eq!(h.value, "true");
        let sort = row(&s, "mgr.sort_by");
        assert!(!sort.set);
        assert_eq!(sort.value, "\"alphabetical\"");
        let k = row(&s, "keymap");
        assert!(k.set);
        assert_eq!(k.value, "1 entry");
        assert!(!row(&s, "terminal").set);
    }

    #[test]
    fn spectra_config_counts_only_its_files_table() {
        let s = page_of(
            "[mgr]\nshow_hidden = true\n[files.mgr]\nlinemode = \"size\"\n",
            true,
        );
        assert_eq!(s.kind, "config.toml");
        assert!(row(&s, "mgr.linemode").set);
        assert!(!row(&s, "mgr.show_hidden").set);
    }

    #[test]
    fn no_file_is_all_defaults() {
        let s = page(&Config::default(), &Source::Default);
        assert_eq!((s.kind.as_str(), s.file.as_str()), ("none", ""));
        assert!(!s.writable);
        assert!(s.rows.iter().all(|r| !r.set));
        assert!(s.rows.iter().any(|r| r.key == "window.close"));
    }
}
