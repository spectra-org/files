//! `undo` and `redo` (vim's `u` and Ctrl+r): the journal's newest entry
//! runs backwards as a task (the task list shows it, `[notify]` applies),
//! the status line says how it went. Finished tasks and the operations the
//! manager does itself (rename, create, bulk rename and create, restore)
//! are written to the journal here.

use std::path::{Path, PathBuf};

use super::Manager;
use crate::tasks::{Ended, Job};
use crate::undo::{Entry, Rec, apply};

pub(super) fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// "a.txt" or "3 files".
pub(super) fn what(paths: &[PathBuf]) -> String {
    match paths {
        [one] => name(one),
        _ => format!("{} files", paths.len()),
    }
}

/// The topmost part of `p` that does not exist yet (what making `p` with
/// its folders makes).
pub(super) fn first_new(p: &Path) -> PathBuf {
    let mut top = p.to_path_buf();
    while let Some(up) = top.parent() {
        if up.symlink_metadata().is_ok() || up.as_os_str().is_empty() {
            break;
        }
        top = up.to_path_buf();
    }
    top
}

/// An existing file about to be replaced (rename or create over it): in
/// the trash first when it can go there, else lost.
pub(super) struct Way {
    pub rec: Option<Rec>,
    pub lost: Option<String>,
}

impl Manager {
    pub(super) fn undo_cmd(&mut self, sid: &str, redo: bool) {
        if self.journal.busy.is_some() {
            self.notice(sid, "warn", "An undo is still running");
            return;
        }
        let Some(entry) = self.journal.take(redo) else {
            let edge = if redo { "newest" } else { "oldest" };
            self.notice(sid, "info", format!("Already at the {edge} change"));
            return;
        };
        self.out.dirty.extend(self.sessions.keys().cloned());
        if let Some(why) = &entry.lost {
            self.notice(sid, "warn", format!("Can't undo {}: {why}", entry.what));
            return;
        }
        let token = self.journal.start(redo, entry.clone(), sid);
        self.out.jobs.push(Job::Undo { entry, redo, token });
    }

    /// Every finished task: an undo's or redo's end, or an operation for
    /// the journal.
    pub fn task_ended(&mut self, token: Option<u64>, end: Ended, error: Option<String>) {
        if let Some(t) = token {
            self.clip_ended(t, &end, error.as_deref());
            self.extract_ended(t, &end.recs, error.is_none());
        }
        if let Some(t) = token
            && let Some(b) = self.journal.end(t, end.recs.clone())
        {
            let verb = if b.redo { "redo" } else { "undo" };
            let reached = end.recs.len();
            match error {
                None => {
                    let done = if b.redo { "Redone" } else { "Undone" };
                    self.notice(&b.sid, "info", format!("{done}: {}", b.entry.what));
                }
                Some(e) if reached == 0 => self.notice(
                    &b.sid,
                    "error",
                    format!("Can't {verb} {}: {e}", b.entry.what),
                ),
                Some(e) => self.notice(
                    &b.sid,
                    "error",
                    format!("The {verb} of {} stopped halfway: {e}", b.entry.what),
                ),
            }
            self.out.dirty.extend(self.sessions.keys().cloned());
            return;
        }
        if let Some(label) = end.label {
            self.journal_push(Entry {
                what: label,
                recs: end.recs,
                lost: end.lost,
            });
        }
    }

    /// An operation done: undoable now (the windows' labels change).
    pub(super) fn journal_push(&mut self, e: Entry) {
        self.journal.push(e);
        self.out.dirty.extend(self.sessions.keys().cloned());
    }

    /// Before replacing `to`: a file goes to the trash (its undo brings it
    /// back), on a server or without a trash it is lost. A folder is left
    /// to the rename (which replaces only an empty one).
    pub(super) fn clear_way(&self, to: &Path) -> std::io::Result<Way> {
        let mut w = Way {
            rec: None,
            lost: None,
        };
        let Ok(m) = to.symlink_metadata() else {
            return Ok(w);
        };
        if m.is_dir() {
            return Ok(w);
        }
        self.roots.guard("replace", to)?;
        let put = match &self.trash {
            Some(t) if !crate::trash::on_fuse(to) => t.put(to, &self.roots).ok(),
            _ => None,
        };
        match put {
            Some(file) => w.rec = Rec::trashed(to, &file).ok(),
            None => w.lost = Some(format!("it replaced {} for good", name(to))),
        }
        Ok(w)
    }

    /// The replaced file back where it was (the operation failed after all).
    pub(super) fn put_back(&self, w: Way) {
        if let Some(r) = w.rec {
            let _ = apply::inverse(&r, &Default::default(), None, &self.roots);
        }
    }
}
