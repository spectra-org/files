//! yazi's spot (`Tab`): the hovered file's facts as a table the window
//! shows over the view (yazi's spot layer: `j` `k` move, `h` `l` swipe to
//! the previous or next file, `c c` copies a value, Tab or Esc close).
//! yazi's "Base" (created, modified, mime type) with what Files knows
//! besides: size, permissions, owner, a link's target; a trashed file's
//! origin; a device's or server's details in Places. The preview's facts
//! (duration, resolution, EXIF) the window adds itself.

use std::path::Path;

use spectra_files_core::model::{Place, Spot, SpotSection};

use super::Manager;
use crate::fs::{self, Entry};

fn when(secs: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(secs, 0).single() {
        Some(t) if secs > 0 => t.format("%Y-%m-%d %H:%M:%S").to_string(),
        _ => "-".into(),
    }
}

/// `drwxr-xr-x`.
fn perms(mode: u32, dir: bool, link: bool) -> String {
    let mut s = String::from(if link {
        'l'
    } else if dir {
        'd'
    } else {
        '-'
    });
    for shift in [6, 3, 0] {
        let m = (mode >> shift) & 7;
        s.push(if m & 4 != 0 { 'r' } else { '-' });
        s.push(if m & 2 != 0 { 'w' } else { '-' });
        s.push(if m & 1 != 0 { 'x' } else { '-' });
    }
    s
}

fn row(k: &str, v: impl Into<String>) -> (String, String) {
    (k.into(), v.into())
}

fn place_rows(p: &Place) -> Vec<(String, String)> {
    let mut r = vec![row("Kind", p.kind.clone())];
    for (k, v) in [
        ("Detail", &p.detail),
        ("Opens", &p.path),
        ("Location", &p.uri),
        ("Device", &p.device),
        ("File system", &p.fs),
    ] {
        if !v.is_empty() {
            r.push(row(k, v.clone()));
        }
    }
    if p.size > 0 {
        r.push(row("Size", crate::preview::size(p.size)));
        r.push(row("Free", crate::preview::size(p.free)));
    }
    if p.section == "devices" {
        r.push(row("Mounted", if p.mounted { "yes" } else { "no" }));
    }
    r
}

impl Manager {
    /// `spot`: the hovered row's table, to the window.
    pub(super) fn spot(&mut self, sid: &str) {
        let Some(t) = self.tab(sid) else { return };
        let Some(e) = t.hovered().cloned() else {
            return;
        };
        let path = t.path_of(&e);
        let mut sections = Vec::new();
        if let Some(p) = &e.place {
            sections.push(SpotSection {
                title: "Place".into(),
                rows: place_rows(p),
            });
        } else {
            sections.push(SpotSection {
                title: "Base".into(),
                rows: self.base_rows(&path, &e),
            });
        }
        if let Some(x) = &e.trashed {
            sections.push(SpotSection {
                title: "Trash".into(),
                rows: vec![
                    row(
                        "Original",
                        x.original
                            .as_ref()
                            .map_or("-".into(), |p| p.display().to_string()),
                    ),
                    row("Deleted", x.deleted.replacen('T', " ", 1)),
                    row("Kept at", x.file.display().to_string()),
                ],
            });
        }
        let spot = Spot {
            path: path.to_string_lossy().into_owned(),
            name: e.name.clone(),
            kind: e.row_bare().kind,
            sections,
        };
        self.out.spots.push((sid.to_string(), spot));
    }

    fn base_rows(&mut self, path: &Path, e: &Entry) -> Vec<(String, String)> {
        let mut r = vec![row(
            "Folder",
            match path.parent().map(|p| (p, p.strip_prefix(&self.home))) {
                Some((_, Ok(r))) if r.as_os_str().is_empty() => "~".into(),
                Some((_, Ok(r))) => format!("~/{}", r.display()),
                Some((p, Err(_))) => p.display().to_string(),
                None => "/".into(),
            },
        )];
        let size = if e.dir {
            let n = self.folders.get(path).entries.len();
            format!("{n} item{}", if n == 1 { "" } else { "s" })
        } else {
            format!("{} ({} bytes)", crate::preview::size(e.size), e.size)
        };
        r.push(row("Size", size));
        r.push(row("Created", when(e.btime)));
        r.push(row("Modified", when(e.mtime)));
        let mime = if e.dir {
            "inode/directory".into()
        } else {
            fs::mime_of(path, e)
        };
        r.push(row("Mimetype", mime));
        r.push(row("Permissions", perms(e.mode, e.dir, e.link)));
        let ov = self.owner_view(path.parent().unwrap_or(Path::new("/")));
        let rw = ov.row(e);
        if !rw.owner.is_empty() {
            r.push(row("Owner", format!("{}:{}", rw.owner, rw.group)));
        }
        if let Some(t) = &e.target {
            r.push(row("Link to", t.clone()));
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_spots_the_hovered_file_and_a_place() {
        use crate::manager::tests::{mgr, run, tree};
        use spectra_files_core::protocol::MAIN;
        let (_t, h) = tree();
        let mut m = mgr(&h);
        run(&mut m, MAIN, &["cd docs", "arrow top", "spot"]);
        let (sid, s) = m.out.take().spots.pop().unwrap();
        assert_eq!((sid.as_str(), s.name.as_str()), (MAIN, "a.txt"));
        assert_eq!(s.sections[0].title, "Base");
        let get = |k: &str| {
            s.sections[0]
                .rows
                .iter()
                .find(|r| r.0 == k)
                .map(|r| r.1.clone())
        };
        assert_eq!(get("Size").as_deref(), Some("1 B (1 bytes)"));
        assert_eq!(get("Mimetype").as_deref(), Some("text/plain"));
        assert!(get("Permissions").unwrap().starts_with("-rw"));
        assert!(get("Modified").unwrap().starts_with("20"));
        run(&mut m, MAIN, &["leave", "spot"]);
        let s = m.out.take().spots.pop().unwrap().1;
        assert!(
            s.sections[0]
                .rows
                .iter()
                .any(|r| r.0 == "Size" && r.1 == "2 items")
        );
        run(&mut m, MAIN, &["places", "arrow top", "spot"]);
        let s = m.out.take().spots.pop().unwrap().1;
        assert_eq!(
            (s.name.as_str(), s.sections[0].title.as_str()),
            ("Home", "Place")
        );
    }

    #[test]
    fn permissions_read_like_ls() {
        assert_eq!(perms(0o755, true, false), "drwxr-xr-x");
        assert_eq!(perms(0o640, false, false), "-rw-r-----");
        assert_eq!(perms(0o777, false, true), "lrwxrwxrwx");
    }
}
