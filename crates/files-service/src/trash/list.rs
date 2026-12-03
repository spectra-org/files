//! Reading the trash back (the trash view, `g t`): every trash this user
//! has (the home trash and each mounted drive's `.Trash/$uid` or
//! `.Trash-$uid`), each trashed file with where it came from and when;
//! restoring one (never over a file that is there now) and removing one
//! for good. A file without its `.trashinfo` (another program's leftover)
//! is listed with no origin and can only be deleted.

use std::path::{Path, PathBuf};

use crate::roots::Roots;

/// One trashed file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trashed {
    /// Its name in the trash (`files/<name>`), unique in that trash.
    pub name: String,
    /// The trashed file itself and its info file.
    pub file: PathBuf,
    pub info: PathBuf,
    /// Where it was (absolute); None without an info file.
    pub original: Option<PathBuf>,
    /// `DeletionDate` as written (local time, `2026-12-03T14:05:00`).
    pub deleted: String,
}

impl Trashed {
    /// The name it had.
    pub fn shown(&self) -> String {
        self.original
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.name.clone())
    }
}

/// Every trash dir there is: the home trash, then each mount's; only
/// those within `roots`.
pub fn dirs(home: &Path, uid: u32, mounts: &[PathBuf], roots: &Roots) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if roots.allows(home) {
        out.push(home.to_path_buf());
    }
    for m in mounts {
        for d in [
            m.join(".Trash").join(uid.to_string()),
            m.join(format!(".Trash-{uid}")),
        ] {
            if roots.allows(&d) && d.join("files").is_dir() && !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

pub(crate) fn decode(s: &str) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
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
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

/// The top a mount trash's relative paths start at (`<top>/.Trash/uid`
/// or `<top>/.Trash-uid`).
fn top_of(dir: &Path) -> Option<&Path> {
    let name = dir.file_name()?.to_string_lossy();
    if name.starts_with(".Trash-") {
        dir.parent()
    } else {
        dir.parent()?.parent()
    }
}

/// What one trash holds.
pub fn list(dir: &Path, home_trash: bool) -> Vec<Trashed> {
    let Ok(rd) = std::fs::read_dir(dir.join("files")) else {
        return Vec::new();
    };
    let mut out: Vec<Trashed> = rd
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let info = dir.join("info").join(format!("{name}.trashinfo"));
            let text = std::fs::read_to_string(&info).unwrap_or_default();
            let field = |k: &str| {
                text.lines()
                    .find_map(|l| l.strip_prefix(k))
                    .map(|v| v.trim().to_string())
            };
            let original = field("Path=").map(|p| {
                let p = decode(&p);
                match (p.is_absolute(), home_trash, top_of(dir)) {
                    (false, false, Some(top)) => top.join(p),
                    _ => p,
                }
            });
            Trashed {
                file: e.path(),
                info,
                original,
                deleted: field("DeletionDate=").unwrap_or_default(),
                name,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Puts it back where it was (its folder made again when gone); never over
/// a file there now (`AlreadyExists`).
/// Both the trashed file and where it goes must be within `roots`.
pub fn restore(t: &Trashed, roots: &Roots) -> std::io::Result<PathBuf> {
    let to = t
        .original
        .clone()
        .ok_or_else(|| std::io::Error::other("no record of where it was"))?;
    roots.guard("restore from", &t.file)?;
    roots.guard("restore to", &to)?;
    if to.symlink_metadata().is_ok() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} is there already", to.display()),
        ));
    }
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::rename(&t.file, &to)?;
    let _ = std::fs::remove_file(&t.info);
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roots::Roots;
    use crate::trash::Trash;

    #[test]
    fn lists_restores_and_refuses_to_overwrite() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("data/Trash");
        let trash = Trash {
            home: home.clone(),
            uid: 1000,
        };
        let docs = t.path().join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        for n in ["a b.txt", "c.txt"] {
            std::fs::write(docs.join(n), n).unwrap();
            trash.put(&docs.join(n), &Roots::all()).unwrap();
        }
        std::fs::write(home.join("files/stray"), "").unwrap();
        let all = list(&home, true);
        assert_eq!(
            all.iter().map(|x| x.shown()).collect::<Vec<_>>(),
            ["a b.txt", "c.txt", "stray"]
        );
        assert_eq!(
            all[0].original.as_deref(),
            Some(docs.join("a b.txt").as_path())
        );
        assert!(all[0].deleted.starts_with("20"));
        assert!(all[2].original.is_none());
        std::fs::write(docs.join("c.txt"), "new").unwrap();
        let e = restore(&all[1], &Roots::all()).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        std::fs::remove_dir_all(&docs).unwrap();
        assert_eq!(
            restore(&all[0], &Roots::all()).unwrap(),
            docs.join("a b.txt")
        );
        assert_eq!(
            std::fs::read_to_string(docs.join("a b.txt")).unwrap(),
            "a b.txt"
        );
        assert!(!all[0].info.exists());
        assert!(restore(&all[2], &Roots::all()).is_err());
    }

    #[test]
    fn a_drives_trash_is_relative_to_its_top() {
        let t = tempfile::tempdir().unwrap();
        let top = t.path().join("media/STICK");
        let d = top.join(".Trash-1000");
        std::fs::create_dir_all(d.join("files")).unwrap();
        std::fs::create_dir_all(d.join("info")).unwrap();
        std::fs::write(d.join("files/x.png"), "").unwrap();
        std::fs::write(
            d.join("info/x.png.trashinfo"),
            "[Trash Info]\nPath=pics/x%20y.png\nDeletionDate=2026-12-01T10:00:00\n",
        )
        .unwrap();
        let home = t.path().join("home-trash");
        let found = dirs(
            &home,
            1000,
            &[top.clone(), t.path().join("nothing")],
            &Roots::all(),
        );
        assert_eq!(found, [home, d.clone()]);
        let l = list(&d, false);
        assert_eq!(
            l[0].original.as_deref(),
            Some(top.join("pics/x y.png").as_path())
        );
    }
}
