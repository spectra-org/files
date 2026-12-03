//! Create and rename (`a`, `r`), journaled: a file they replace (after
//! yazi's "Overwrite file?") goes to the trash first, so `u` brings it
//! back; where it can't (a server) it is lost and the confirm says so.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::Manager;
use super::undo::{first_new, name};
use crate::undo::{Entry, Rec};

/// Both name the same file (a rename that only changes case on a file
/// system that ignores it).
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.symlink_metadata(), b.symlink_metadata()) {
        (Ok(x), Ok(y)) => (x.dev(), x.ino()) == (y.dev(), y.ino()),
        _ => false,
    }
}

impl Manager {
    pub(super) fn create(&mut self, sid: &str, path: &Path, dir: bool) {
        let top = first_new(path);
        let r = self.roots.guard("create", path).and_then(|()| {
            let way = self.clear_way(path)?;
            let made = if dir {
                std::fs::create_dir_all(path)
            } else {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::File::create(path).map(drop))
            };
            match made {
                Ok(()) => Ok(way),
                Err(e) => {
                    self.put_back(way);
                    Err(e)
                }
            }
        });
        match r {
            Ok(way) => {
                let recs = way.rec.into_iter().chain(Rec::made(&top).ok()).collect();
                self.journal_push(Entry {
                    what: format!("creation of {}", name(path)),
                    recs,
                    lost: way.lost,
                });
                self.hover(sid, path)
            }
            Err(e) => self.notice(sid, "error", format!("{}: {e}", path.display())),
        }
    }

    pub(super) fn rename(&mut self, sid: &str, from: &Path, to: &Path) {
        let r = self
            .roots
            .guard("rename", from)
            .and_then(|()| self.roots.guard("rename to", to))
            .and_then(|()| {
                let way = if same_file(from, to) {
                    super::undo::Way {
                        rec: None,
                        lost: None,
                    }
                } else {
                    self.clear_way(to)?
                };
                match std::fs::rename(from, to) {
                    Ok(()) => Ok(way),
                    Err(e) => {
                        self.put_back(way);
                        Err(e)
                    }
                }
            });
        match r {
            Ok(way) => {
                let recs = way
                    .rec
                    .into_iter()
                    .chain(Rec::moved(from, to).ok())
                    .collect();
                self.journal_push(Entry {
                    what: format!("rename of {} → {}", name(from), name(to)),
                    recs,
                    lost: way.lost,
                });
                if let Some(t) = self.tab_mut(sid) {
                    t.selected.remove(from);
                }
                self.hover(sid, to);
            }
            Err(e) => self.notice(sid, "error", format!("{}: {e}", from.display())),
        }
    }
}

impl Manager {
    /// yazi's "Overwrite file?", saying where the old file goes.
    pub(super) fn replace_ask(&self, id: u64, path: &Path) -> spectra_files_core::model::Ask {
        let mut ask = super::answer::overwrite(id, path);
        let to_trash = self.trash.is_some() && !path.is_dir() && !crate::trash::on_fuse(path);
        if let spectra_files_core::model::Ask::Confirm { body, .. } = &mut ask {
            *body = if path.is_dir() {
                "Will overwrite the following folder (only an empty one can be):".into()
            } else if to_trash {
                "Will overwrite the following file (the old one goes to the trash; u brings it back):"
                    .into()
            } else {
                "Will overwrite the following file for good (no trash here: can't be undone):"
                    .into()
            };
        }
        ask
    }
}
