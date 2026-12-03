//! Running an entry's inverse (an undo, or a redo of an undo): first every
//! step's file is checked against what the operation left, so a change
//! refuses the whole entry before anything moves; then the inverses run
//! last step first, each refusing to put anything over a file that is
//! there now. Every write goes through the roots guard.

use std::path::Path;

use super::{Entry, Fp, Rec};
use crate::ops::{self, Ctl};
use crate::roots::Roots;
use crate::trash::Trash;

fn show(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

fn refuse(msg: String) -> std::io::Error {
    std::io::Error::other(msg)
}

/// `p` is still the object `fp` describes.
fn same(p: &Path, fp: &Fp, deep: bool) -> std::io::Result<()> {
    let now = if deep { Fp::deep(p) } else { Fp::shallow(p) };
    match now {
        Ok(n) if n == *fp => Ok(()),
        Ok(_) => Err(refuse(format!("{} changed since", show(p)))),
        Err(_) => Err(refuse(format!("{} is gone", show(p)))),
    }
}

fn free(p: &Path) -> std::io::Result<()> {
    if p.symlink_metadata().is_ok() {
        return Err(refuse(format!("{} is there now", p.display())));
    }
    match p.parent() {
        Some(d) if d.is_dir() => Ok(()),
        _ => Err(refuse(format!(
            "{} is gone",
            p.parent().unwrap_or(p).display()
        ))),
    }
}

/// The check before anything runs.
fn check(r: &Rec) -> std::io::Result<()> {
    match r {
        Rec::Moved { to, fp, .. } => same(to, fp, false),
        Rec::Made { path, fp } => same(path, fp, true),
        Rec::Trashed { file, fp, .. } => same(file, fp, false),
        Rec::Linked { at, target } => match std::fs::read_link(at) {
            Ok(t) if t == *target => Ok(()),
            Ok(_) => Err(refuse(format!("{} changed since", show(at)))),
            Err(_) => Err(refuse(format!("{} is gone", show(at)))),
        },
        Rec::Unlinked { .. } => Ok(()),
    }
}

/// Every check of the entry (nothing runs when one fails).
pub fn verify(e: &Entry) -> std::io::Result<()> {
    e.recs.iter().try_for_each(check)
}

/// Runs one step's inverse; what it did.
pub fn inverse(r: &Rec, ctl: &Ctl, trash: Option<&Trash>, roots: &Roots) -> std::io::Result<Rec> {
    ctl.cancelled()?;
    check(r)?;
    match r {
        Rec::Moved { from, to, .. } => {
            roots.guard("move back", to)?;
            roots.guard("move back to", from)?;
            free(from)?;
            ops::move_to(to, from, ctl)?;
            Rec::moved(to, from)
        }
        Rec::Made { path, .. } => {
            if crate::trash::on_fuse(path) {
                return Err(refuse(format!(
                    "{} is on a server, which has no trash",
                    show(path)
                )));
            }
            let t = trash.ok_or_else(|| refuse("no trash to put it in".into()))?;
            let file = t.put(path, roots)?;
            Rec::trashed(path, &file)
        }
        Rec::Trashed {
            orig, file, info, ..
        } => {
            roots.guard("restore", file)?;
            roots.guard("restore to", orig)?;
            roots.guard("remove the record", info)?;
            free(orig)?;
            std::fs::rename(file, orig)?;
            if std::fs::symlink_metadata(info).is_ok_and(|m| m.is_file()) {
                let _ = std::fs::remove_file(info);
            }
            Rec::made(orig)
        }
        Rec::Linked { at, target } => {
            roots.guard("remove link", at)?;
            std::fs::remove_file(at)?;
            Ok(Rec::Unlinked {
                at: at.clone(),
                target: target.clone(),
            })
        }
        Rec::Unlinked { at, target } => {
            roots.guard("link at", at)?;
            free(at)?;
            std::os::unix::fs::symlink(target, at)?;
            Ok(Rec::Linked {
                at: at.clone(),
                target: target.clone(),
            })
        }
    }
}

/// Undoes `e` (its inverses, last step first); `done` gets what each did,
/// in order, so a failure halfway still says what happened.
pub fn run(
    e: &Entry,
    ctl: &Ctl,
    trash: Option<&Trash>,
    roots: &Roots,
    done: &mut Vec<Rec>,
) -> Result<(), String> {
    verify(e).map_err(|err| err.to_string())?;
    for r in e.recs.iter().rev() {
        let did = inverse(r, ctl, trash, roots).map_err(|err| err.to_string())?;
        done.push(did);
        ctl.files.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}
