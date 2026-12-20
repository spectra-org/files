//! yazi's bulk rename (`r` on several files) and bulk create (`A`): the
//! names go into a text file, the text opener yazi would use for
//! `bulk-rename.txt` / `bulk-create.txt` (the first `block` one of the
//! rules: `$EDITOR`) edits it in a terminal window as a task, and when it
//! ends the window confirms what changes ("Rename 3 files?", each old →
//! new) before anything is touched. A conflict (a name taken, two files
//! one name, names in a circle, a line missing) refuses the whole list.
//! An editor that quits with an error (vim's `:cq`) changes nothing.

mod plan;

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use spectra_files_core::model::Ask;

use super::act::plural;
use super::{Manager, Then};
use crate::tasks::Job;

/// A bulk edit whose editor runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Rename {
        root: PathBuf,
        old: Vec<String>,
        file: PathBuf,
    },
    Create {
        cwd: PathBuf,
        file: PathBuf,
    },
}

/// The deepest folder holding every path.
fn common_root(paths: &[PathBuf]) -> PathBuf {
    let mut root = paths
        .first()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .unwrap_or_default();
    while !paths.iter().all(|p| p.starts_with(&root)) {
        if !root.pop() {
            break;
        }
    }
    root
}

impl Manager {
    /// The text opener for a bulk edit's file, as yazi finds it.
    fn bulk_opener(&self, name: &str) -> Option<spectra_files_core::config::Opener> {
        let rules = self.cfg.open.effective();
        let names = crate::open::matching(&rules, name, "text/plain", false).to_vec();
        crate::open::openers(&self.cfg.openers(), &names)
            .into_iter()
            .find(|o| o.block)
    }

    /// Writes the list and starts the editor on it.
    fn bulk_start(
        &mut self,
        sid: &str,
        what: &str,
        text: &str,
        cwd: &Path,
        make: impl FnOnce(PathBuf) -> Edit,
    ) {
        let title = if what == "rename" {
            "Bulk rename"
        } else {
            "Bulk create"
        };
        let Some(o) = self.bulk_opener(&format!("bulk-{what}.txt")) else {
            self.notice(sid, "warn", format!("{title}: no text opener found"));
            return;
        };
        if self.cfg.terminal.is_empty() {
            self.notice(sid, "warn", "No terminal set ([files] terminal)");
            return;
        }
        let token = self.ask_id();
        let file = self.tmp.join(format!("bulk-{what}-{token}.txt"));
        let made = std::fs::create_dir_all(&self.tmp).and_then(|()| {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&file)?
                .write_all(text.as_bytes())
        });
        if let Err(e) = made {
            self.notice(sid, "error", format!("{title}: {e}"));
            return;
        }
        let spawn = crate::open::command(&o, std::slice::from_ref(&file), cwd, &self.cfg.terminal);
        self.edits.insert(token, (sid.to_string(), make(file)));
        self.out.jobs.push(Job::Process {
            spawn,
            capture: false,
            kind: "edit",
            title: title.into(),
            token: Some(token),
        });
    }

    /// `rename` on several files.
    pub(super) fn bulk_rename(&mut self, sid: &str, paths: Vec<PathBuf>) {
        let root = common_root(&paths);
        let old: Vec<String> = paths
            .iter()
            .map(|p| {
                p.strip_prefix(&root)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let cwd = self.tab(sid).map(|t| t.cwd.clone()).unwrap_or_default();
        let text = old.join("\n");
        self.bulk_start(sid, "rename", &text, &cwd, |file| Edit::Rename {
            root,
            old,
            file,
        });
    }

    /// `bulk_create` (`A`).
    pub(super) fn bulk_create(&mut self, sid: &str) {
        let Some(cwd) = self.tab(sid).map(|t| t.cwd.clone()) else {
            return;
        };
        if super::is_virtual(&cwd) {
            self.notice(sid, "warn", "Not a folder here: open one first");
            return;
        }
        self.bulk_start(sid, "create", "", &cwd.clone(), |file| Edit::Create {
            cwd,
            file,
        });
    }

    /// The editor ended (`ok`: it exited well): what changes is confirmed.
    pub fn edit_done(&mut self, token: u64, ok: bool) {
        let Some((sid, edit)) = self.edits.remove(&token) else {
            return;
        };
        let file = match &edit {
            Edit::Rename { file, .. } | Edit::Create { file, .. } => file.clone(),
        };
        let text = std::fs::read_to_string(&file);
        let _ = std::fs::remove_file(&file);
        if !self.sessions.contains_key(&sid) {
            return;
        }
        self.out.dirty.insert(sid.clone());
        let text = match (ok, text) {
            (false, _) => {
                self.notice(
                    &sid,
                    "warn",
                    "The editor quit with an error: nothing changed",
                );
                return;
            }
            (_, Err(e)) => {
                self.notice(&sid, "error", format!("{}: {e}", file.display()));
                return;
            }
            (_, Ok(t)) => t,
        };
        match edit {
            Edit::Rename { root, old, .. } => {
                let todo =
                    match plan::rename(&old, &text, |n| root.join(n).symlink_metadata().is_ok()) {
                        Ok(t) if t.is_empty() => return,
                        Ok(t) => t,
                        Err(e) => {
                            self.notice(&sid, "error", format!("Nothing renamed: {e}"));
                            return;
                        }
                    };
                let n = todo.len();
                let lines = todo.iter().map(|(o, n)| format!("{o} → {n}")).collect();
                let id = self.ask_id();
                self.ask(&sid, id, Then::BulkRename { root, todo }, |id| {
                    Ask::Confirm {
                        id,
                        title: format!("Rename {n} file{}?", plural(n)),
                        body: String::new(),
                        lines,
                        danger: false,
                        icon: "edit".into(),
                        accept: "Rename".into(),
                        cancel: String::new(),
                    }
                });
            }
            Edit::Create { cwd, .. } => {
                let todo = match plan::create(&text, |p| cwd.join(p).symlink_metadata().is_ok()) {
                    Ok(t) if t.is_empty() => return,
                    Ok(t) => t,
                    Err(e) => {
                        self.notice(&sid, "error", format!("Nothing created: {e}"));
                        return;
                    }
                };
                let n = todo.len();
                let lines = todo
                    .iter()
                    .map(|(p, d)| if *d { format!("{p}/") } else { p.clone() })
                    .collect();
                let id = self.ask_id();
                self.ask(&sid, id, Then::BulkCreate { cwd, todo }, |id| {
                    Ask::Confirm {
                        id,
                        title: format!("Create {n} file{}?", plural(n)),
                        body: String::new(),
                        lines,
                        danger: false,
                        icon: "note_add".into(),
                        accept: "Create".into(),
                        cancel: String::new(),
                    }
                });
            }
        }
    }

    /// "Rename n files?" said yes.
    pub(super) fn bulk_renamed(&mut self, sid: &str, root: &Path, todo: &[(String, String)]) {
        let mut failed = Vec::new();
        let mut recs = Vec::new();
        for (o, n) in todo {
            let (from, to) = (root.join(o), root.join(n));
            let allowed = self
                .roots
                .guard("rename", &from)
                .and_then(|()| self.roots.guard("rename to", &to));
            let r = if let Err(e) = allowed {
                Err(e)
            } else if to.symlink_metadata().is_ok() {
                Err(std::io::Error::other("there already"))
            } else {
                std::fs::rename(&from, &to)
            };
            match r {
                Ok(()) => {
                    recs.extend(crate::undo::Rec::moved(&from, &to).ok());
                    if let Some(t) = self.tab_mut(sid) {
                        t.selected.remove(&from);
                    }
                }
                Err(e) => failed.push(format!("{o} → {n}: {e}")),
            }
        }
        let what = format!("rename of {}", plural_files(recs.len()));
        self.journal_push(crate::undo::Entry::new(what, recs));
        self.bulk_after(sid, root, "rename", failed);
    }

    /// "Create n files?" said yes.
    pub(super) fn bulk_created(&mut self, sid: &str, cwd: &Path, todo: &[(String, bool)]) {
        let mut failed = Vec::new();
        let mut made = Vec::new();
        for (p, dir) in todo {
            let path = cwd.join(p);
            let top = super::undo::first_new(&path);
            let r = if let Err(e) = self.roots.guard("create", &path) {
                Err(e)
            } else if *dir {
                std::fs::create_dir_all(&path)
            } else {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| {
                        std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&path)
                            .map(drop)
                    })
            };
            match r {
                Ok(()) => made.push(top),
                Err(e) => failed.push(format!("{p}: {e}")),
            }
        }
        // Read once all is made: a folder made first holds the files after it.
        let recs: Vec<_> = made
            .iter()
            .filter_map(|p| crate::undo::Rec::made(p).ok())
            .collect();
        let what = format!("creation of {}", plural_files(recs.len()));
        self.journal_push(crate::undo::Entry::new(what, recs));
        self.bulk_after(sid, cwd, "create", failed);
    }

    fn bulk_after(&mut self, sid: &str, dir: &Path, what: &str, failed: Vec<String>) {
        self.changed(dir);
        if let Some(cwd) = self.tab(sid).map(|t| t.cwd.clone()) {
            self.changed(&cwd);
        }
        if let Some(first) = failed.first() {
            let more = if failed.len() > 1 {
                format!(" (and {} more)", failed.len() - 1)
            } else {
                String::new()
            };
            self.notice(sid, "error", format!("Failed to {what} {first}{more}"));
        }
    }
}

#[cfg(test)]
mod tests;

/// "a file" or "3 files" (the undo list's names).
fn plural_files(n: usize) -> String {
    if n == 1 {
        "a file".into()
    } else {
        format!("{n} files")
    }
}
