//! The trash view (`g t`; yazi 26's `plugin trash`, Places' Trash): every
//! trash there is (home and each mounted drive's) as one folder, a row per
//! trashed file with where it came from and when. Every key moves and
//! selects as anywhere; `o` opens a file where the trash keeps it, `O`
//! offers yazi's "Restore selected files" and "Empty trash bin"; `d` and
//! `D` delete for good ("Permanently delete…?"); `trash_restore` and
//! `trash_empty` are Files' own (the menus and the header). `h` goes to
//! Places.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_files_core::model::Ask;

use super::act::plural;
use super::{Manager, Then};
use crate::fs::Entry;
use crate::tasks::Job;
use crate::trash::list::{self, Trashed};

/// The trash view's path in a tab (relative: nothing on disk is it).
pub const TRASH: &str = "trash:";

pub fn is_trash(p: &Path) -> bool {
    p.as_os_str() == TRASH
}

/// "~/docs · 2026-12-03 14:05".
fn caption(t: &Trashed, home: &Path) -> String {
    let from = match t.original.as_ref().and_then(|p| p.parent()) {
        Some(d) => match d.strip_prefix(home) {
            Ok(r) if r.as_os_str().is_empty() => "~".to_string(),
            Ok(r) => format!("~/{}", r.display()),
            Err(_) => d.display().to_string(),
        },
        None => "no record of where it was".into(),
    };
    let when: String = t.deleted.replacen('T', " ", 1).chars().take(16).collect();
    if when.is_empty() {
        from
    } else {
        format!("{from} · {when}")
    }
}

impl Manager {
    /// Every trash dir: the home one and each mounted drive's.
    pub fn trash_dirs(&self) -> Vec<PathBuf> {
        let mounts: Vec<PathBuf> = self
            .devices
            .iter()
            .filter(|d| !d.network)
            .filter_map(|d| d.path.clone())
            .collect();
        list::dirs(
            &self.env.data_home.join("Trash"),
            crate::trash::rustix_uid(),
            &mounts,
            &self.roots,
        )
    }

    /// The rows of the trash view, names made unique (" (2)").
    pub fn trash_entries(&self) -> Vec<Arc<Entry>> {
        let mut out: Vec<Arc<Entry>> = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        let home = self.env.data_home.join("Trash");
        for dir in self.trash_dirs() {
            for t in list::list(&dir, dir == home) {
                let Ok(mut e) = crate::fs::stat(&t.file) else {
                    continue;
                };
                let shown = t.shown();
                let mut name = shown.clone();
                let mut n = 2;
                while taken.contains(&name) {
                    name = format!("{shown} ({n})");
                    n += 1;
                }
                taken.push(name.clone());
                e.name = name;
                e.sub = caption(&t, &self.home);
                e.trashed = Some(Arc::new(t));
                out.push(Arc::new(e));
            }
        }
        out
    }

    pub(super) fn trash_open(&mut self, sid: &str) {
        self.go(sid, Path::new(TRASH), None);
    }

    /// The trashed files the command is about (the selection, else the
    /// hovered row).
    fn trashed_targets(&mut self, sid: &str) -> Vec<Arc<Trashed>> {
        let Some(t) = self.tab_mut(sid) else {
            return Vec::new();
        };
        let paths = t.targets();
        t.items
            .iter()
            .filter_map(|e| e.trashed.clone())
            .filter(|x| paths.contains(&x.file))
            .collect()
    }

    /// `trash_restore`: back where they were, never over a file there now.
    pub(super) fn trash_restore(&mut self, sid: &str) {
        let todo = self.trashed_targets(sid);
        let mut failed: Vec<String> = Vec::new();
        let mut back: Vec<PathBuf> = Vec::new();
        for t in &todo {
            match list::restore(t, &self.roots) {
                Ok(p) => back.push(p),
                Err(e) => failed.push(format!("{}: {e}", t.shown())),
            }
            if let Some(tab) = self.tab_mut(sid) {
                tab.selected.remove(&t.file);
            }
        }
        let recs = back
            .iter()
            .filter_map(|p| crate::undo::Rec::made(p).ok())
            .collect();
        self.journal_push(crate::undo::Entry::new(
            format!("restore of {}", super::undo::what(&back)),
            recs,
        ));
        self.refresh_session(sid);
        if let Some(first) = failed.first() {
            let more = match failed.len() {
                1 => String::new(),
                n => format!(" (and {} more)", n - 1),
            };
            self.notice(sid, "error", format!("Not restored: {first}{more}"));
        } else if let [one] = back.as_slice() {
            let to = one.parent().unwrap_or(Path::new("/")).display().to_string();
            self.notice(sid, "info", format!("Restored to {to}"));
        } else if !back.is_empty() {
            self.notice(sid, "info", format!("Restored {} files", back.len()));
        }
    }

    /// `trash_empty`: yazi's "Empty trash?".
    pub(super) fn trash_empty(&mut self, sid: &str) {
        let id = self.ask_id();
        self.ask(sid, id, Then::TrashEmpty, |id| Ask::Confirm {
            id,
            title: "Empty trash?".into(),
            body: "All items in the trash will be permanently deleted.".into(),
            lines: Vec::new(),
            danger: true,
            icon: "delete_forever".into(),
            accept: "Empty trash".into(),
            cancel: String::new(),
        });
    }

    pub(super) fn trash_emptied(&mut self) {
        let mut paths: Vec<PathBuf> = Vec::new();
        for dir in self.trash_dirs() {
            for sub in ["files", "info"] {
                if let Ok(rd) = std::fs::read_dir(dir.join(sub)) {
                    paths.extend(rd.flatten().map(|e| e.path()));
                }
            }
        }
        if !paths.is_empty() {
            self.out.jobs.push(Job::Delete { paths });
        }
    }

    /// `d` / `D` in the trash view: gone for good, after yazi's question.
    pub(super) fn trash_remove(&mut self, sid: &str) {
        let todo = self.trashed_targets(sid);
        if todo.is_empty() {
            return;
        }
        let n = todo.len();
        let lines = todo.iter().map(|t| t.shown()).collect();
        let paths = todo
            .iter()
            .flat_map(|t| [t.file.clone(), t.info.clone()])
            .filter(|p| p.symlink_metadata().is_ok())
            .collect();
        let id = self.ask_id();
        self.ask(
            sid,
            id,
            Then::Remove {
                paths,
                permanently: true,
            },
            |id| Ask::Confirm {
                id,
                title: format!("Permanently delete {n} selected file{}?", plural(n)),
                body: "Deleted for good: u can't undo it.".into(),
                lines,
                danger: true,
                icon: String::new(),
                accept: "Delete".into(),
                cancel: String::new(),
            },
        );
    }

    /// The trash view's own sense of a command; true when it took it
    /// (`d` deletes for good, nothing is pasted or made here).
    pub(super) fn in_trash(&mut self, sid: &str, name: &str, c: &super::cmd::Cmd) -> bool {
        match name {
            "remove" => self.trash_remove(sid),
            "yank" if c.flag("cut") => self.notice(sid, "warn", "Restore it, or copy it out (y)"),
            "paste" | "link" | "hardlink" | "create" | "rename" | "bulk_create" | "follow" => self
                .notice(
                    sid,
                    "warn",
                    "Nothing is made in the trash: restore it first",
                ),
            _ => return false,
        }
        true
    }

    /// A trash dir changed (a task deleted from it, a file was trashed).
    pub(super) fn is_trash_dir(&self, dir: &Path) -> bool {
        let up = dir.parent().unwrap_or(dir);
        self.trash_dirs().iter().any(|d| d == up || d == dir)
    }
}

#[cfg(test)]
mod tests;
