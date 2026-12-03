//! Undo and redo of file operations (153 undo): a journal of what each
//! finished operation did, as steps that each have an exact inverse. A
//! move's inverse moves it back; something made (a copy, a link's file, a
//! new file or folder, a file restored) goes to the trash, never away for
//! good; something trashed comes back out; a symlink is removed and made
//! again. Undoing runs an entry's inverses last step first, and what that
//! did is the entry redo runs (so redo restores a trashed copy instead of
//! copying again). Every step checks first that its file is still what
//! the operation left (`Fp`); anything else refuses the whole entry.

pub mod apply;
mod fp;

use std::path::{Path, PathBuf};

pub use fp::Fp;

/// How many operations stay undoable.
pub const KEEP: usize = 100;

/// One thing an operation did to the disk, with what it left there.
#[derive(Clone, Debug, PartialEq)]
pub enum Rec {
    /// `from` was moved or renamed to `to`.
    Moved { from: PathBuf, to: PathBuf, fp: Fp },
    /// `path` was made (copied, hardlinked, created, restored).
    Made { path: PathBuf, fp: Fp },
    /// `orig` went to the trash as `file` (its record `info`).
    Trashed {
        orig: PathBuf,
        file: PathBuf,
        info: PathBuf,
        fp: Fp,
    },
    /// A symlink to `target` was made at `at`.
    Linked { at: PathBuf, target: PathBuf },
    /// That symlink was removed.
    Unlinked { at: PathBuf, target: PathBuf },
}

impl Rec {
    pub fn moved(from: &Path, to: &Path) -> std::io::Result<Rec> {
        Ok(Rec::Moved {
            from: from.into(),
            to: to.into(),
            fp: Fp::shallow(to)?,
        })
    }

    pub fn made(path: &Path) -> std::io::Result<Rec> {
        Ok(Rec::Made {
            path: path.into(),
            fp: Fp::deep(path)?,
        })
    }

    /// `orig` now in the trash at `file` (`Trash::put`'s answer).
    pub fn trashed(orig: &Path, file: &Path) -> std::io::Result<Rec> {
        Ok(Rec::Trashed {
            orig: orig.into(),
            file: file.into(),
            info: info_of(file),
            fp: Fp::shallow(file)?,
        })
    }

    pub fn linked(at: &Path) -> std::io::Result<Rec> {
        Ok(Rec::Linked {
            at: at.into(),
            target: std::fs::read_link(at)?,
        })
    }

    /// The paths its inverse would make again (a server has no trash for
    /// them to go to).
    pub fn made_path(&self) -> Option<&Path> {
        match self {
            Rec::Made { path, .. } => Some(path),
            _ => None,
        }
    }
}

/// A trashed file's `.trashinfo` (`<trash>/files/x` → `<trash>/info/x.trashinfo`).
pub fn info_of(file: &Path) -> PathBuf {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let trash = file
        .parent()
        .and_then(Path::parent)
        .unwrap_or(Path::new("/"));
    trash.join("info").join(format!("{name}.trashinfo"))
}

/// One operation: what it was ("rename of a.txt → b.txt") and its steps
/// in the order they happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub what: String,
    pub recs: Vec<Rec>,
    /// Why it can't be undone (it replaced a file for good).
    pub lost: Option<String>,
}

impl Entry {
    pub fn new(what: impl Into<String>, recs: Vec<Rec>) -> Entry {
        Entry {
            what: what.into(),
            recs,
            lost: None,
        }
    }
}

/// An undo or redo running as a task.
#[derive(Clone, Debug)]
pub struct Busy {
    pub token: u64,
    pub redo: bool,
    pub entry: Entry,
    /// Where it was in its stack (the rest goes back there).
    pub at: usize,
    /// The session that asked (its status line says how it went).
    pub sid: String,
    /// A new operation came meanwhile: the redo list is gone.
    pub stale: bool,
}

/// What can be undone and redone, newest last; for the service's life (one
/// login: the window keeps it running), not kept on disk.
#[derive(Debug, Default)]
pub struct Journal {
    pub undo: Vec<Entry>,
    pub redo: Vec<Entry>,
    pub busy: Option<Busy>,
    next: u64,
}

impl Journal {
    /// A finished operation: undoable, and nothing to redo any more.
    pub fn push(&mut self, e: Entry) {
        if e.recs.is_empty() && e.lost.is_none() {
            return;
        }
        self.undo.push(e);
        if self.undo.len() > KEEP {
            let cut = self.undo.len() - KEEP;
            self.undo.drain(..cut);
            if let Some(b) = self.busy.as_mut().filter(|b| !b.redo) {
                b.at = b.at.saturating_sub(cut);
            }
        }
        self.redo.clear();
        if let Some(b) = &mut self.busy {
            b.stale = true;
        }
    }

    /// The newest entry of the undo (or redo) list, taken off it.
    pub fn take(&mut self, redo: bool) -> Option<Entry> {
        if redo { &mut self.redo } else { &mut self.undo }.pop()
    }

    pub fn start(&mut self, redo: bool, entry: Entry, sid: &str) -> u64 {
        // Apart from bulk edits' tokens (both wait in the same map).
        self.next += 1;
        let token = (1 << 40) + self.next;
        let at = if redo {
            self.redo.len()
        } else {
            self.undo.len()
        };
        self.busy = Some(Busy {
            token,
            redo,
            entry,
            at,
            sid: sid.into(),
            stale: false,
        });
        token
    }

    /// The running undo or redo ended having done `done` (its inverse
    /// steps, in order): those go on the other list, steps not reached go
    /// back where they were. A new operation meanwhile cleared redo, so
    /// nothing goes there then.
    pub fn end(&mut self, token: u64, done: Vec<Rec>) -> Option<Busy> {
        if self.busy.as_ref().is_none_or(|b| b.token != token) {
            return None;
        }
        let b = self.busy.take()?;
        let n = b.entry.recs.len();
        let k = done.len().min(n);
        let left = Entry {
            recs: b.entry.recs[..n - k].to_vec(),
            ..b.entry.clone()
        };
        let did = Entry::new(b.entry.what.clone(), done);
        let (back, other) = if b.redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        // Nothing done: refused (it changed); the entry is dropped so the
        // older ones stay reachable.
        if k > 0 && !left.recs.is_empty() && !(b.redo && b.stale) {
            back.insert(b.at.min(back.len()), left);
        }
        if !did.recs.is_empty() {
            // Done again it is undoable (newest: it ended last); undone, it
            // is redoable unless a new operation came meanwhile.
            if b.redo || !b.stale {
                other.push(did);
            }
        }
        Some(b)
    }

    pub fn is_busy(&self, token: u64) -> bool {
        self.busy.as_ref().is_some_and(|b| b.token == token)
    }

    /// The labels the window shows ("" when there is nothing).
    pub fn labels(&self) -> (String, String) {
        let l = |s: &Vec<Entry>| s.last().map(|e| e.what.clone()).unwrap_or_default();
        (l(&self.undo), l(&self.redo))
    }
}

#[cfg(test)]
mod tests;
