//! A save pick's files to save (158): rows with no file behind them, the
//! way yazi saves with termfilechooser but without its placeholder file,
//! so nothing is written until the app saves and a cancel leaves nothing.
//! They start in the folder the pick opens in, first in its list; `r`
//! renames one, `x` then `p` (or a drop on a folder) moves them, Enter on
//! one or `pick_accept` saves them where they are. Commands that need a
//! real file say "not saved yet".

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_files_core::model::{Ask, PickKind, PickSpec};

use super::super::cmd::Cmd;
use super::super::{Manager, Then};
use crate::fs::Entry;

/// What a pick saves and where it is now.
#[derive(Clone, Debug, PartialEq)]
pub struct Saving {
    pub dir: PathBuf,
    pub names: Vec<String>,
    /// `x` cut them: `p` puts them in the folder you are in.
    pub cut: bool,
}

/// Commands that need a file on disk.
const NEEDS_FILE: &[&str] = &[
    "remove",
    "copy",
    "link",
    "hardlink",
    "shell",
    "spot",
    "move_to",
    "copy_to",
    "follow",
    "bulk_create",
];

pub const NOT_SAVED: &str = "Not saved yet: r renames it, x and p move it, Enter saves it";

impl Saving {
    pub fn for_pick(p: &PickSpec, dir: &Path) -> Option<Saving> {
        let names = match p.kind {
            PickKind::Open => return None,
            PickKind::Save if p.name.trim().is_empty() => vec!["Untitled".to_string()],
            PickKind::Save => vec![p.name.clone()],
            PickKind::SaveFiles => p.files.clone(),
        };
        let names: Vec<String> = names
            .into_iter()
            .filter_map(|n| {
                Path::new(&n)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
            })
            .collect();
        (!names.is_empty()).then(|| Saving {
            dir: dir.to_path_buf(),
            names,
            cut: false,
        })
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.names.iter().map(|n| self.dir.join(n)).collect()
    }

    /// Whether `p` is one of the rows to save.
    pub fn holds(&self, p: &Path) -> bool {
        p.parent() == Some(self.dir.as_path())
            && p.file_name()
                .is_some_and(|f| self.names.iter().any(|n| f == n.as_str()))
    }

    /// Its rows when `dir` is shown: a name taken there says so.
    pub fn entries(&self, dir: &Path) -> Vec<Arc<Entry>> {
        if dir != self.dir {
            return Vec::new();
        }
        let now = chrono::Local::now().timestamp();
        // Owned as the folder is (the app writes it as you).
        let (uid, gid) = std::fs::metadata(dir).map_or((0, 0), |m| (m.uid(), m.gid()));
        self.names
            .iter()
            .map(|n| {
                let taken = dir.join(n).symlink_metadata().is_ok();
                Arc::new(Entry {
                    name: n.clone(),
                    save: true,
                    mtime: now,
                    btime: now,
                    mode: 0o100644,
                    uid,
                    gid,
                    sub: if taken {
                        "replaces the file of this name".into()
                    } else {
                        String::new()
                    },
                    ..Default::default()
                })
            })
            .collect()
    }
}

impl Manager {
    fn saving(&self, sid: &str) -> Option<&Saving> {
        self.sessions.get(sid).and_then(|s| s.saving.as_ref())
    }

    fn saving_mut(&mut self, sid: &str) -> Option<&mut Saving> {
        self.sessions.get_mut(sid).and_then(|s| s.saving.as_mut())
    }

    /// A save pick's rows in `dir`.
    pub(in crate::manager) fn saving_rows(&self, sid: &str, dir: &Path) -> Vec<Arc<Entry>> {
        self.saving(sid).map(|s| s.entries(dir)).unwrap_or_default()
    }

    /// The hovered row is one to save.
    pub(in crate::manager) fn hovering_save(&self, sid: &str) -> bool {
        self.tab(sid)
            .and_then(|t| t.hovered())
            .is_some_and(|e| e.save)
    }

    /// The rows to save among the targets (selection, else the hovered row).
    fn targets_saving(&mut self, sid: &str) -> bool {
        let Some(s) = self.saving(sid).cloned() else {
            return false;
        };
        let Some(t) = self.tab_mut(sid) else {
            return false;
        };
        t.commit_visual();
        if t.selected.is_empty() {
            return t.hovered().is_some_and(|e| e.save);
        }
        t.selected.iter().any(|p| s.holds(p))
    }

    /// A command on the rows to save; true when it was theirs.
    pub(in crate::manager) fn saving_cmd(&mut self, sid: &str, name: &str, c: &Cmd) -> bool {
        if self.saving(sid).is_none() {
            return false;
        }
        match name {
            "rename" if self.hovering_save(sid) => {
                let from = self.tab(sid).unwrap().hovered().unwrap().name.clone();
                let cursor = super::super::act::rename_cursor(&from, Some("before_ext"));
                let id = self.ask_id();
                let value = from.clone();
                self.ask(sid, id, Then::SaveRename { from }, |id| {
                    Ask::input(id, "Rename:", value, cursor, "hovered", false)
                });
                true
            }
            "yank" if self.targets_saving(sid) => {
                if !c.flag("cut") {
                    self.notice(sid, "warn", NOT_SAVED);
                    return true;
                }
                let s = self.saving_mut(sid).unwrap();
                s.cut = true;
                let held: Vec<PathBuf> = s.paths();
                let t = self.tab_mut(sid).unwrap();
                t.selected.retain(|p| !held.contains(p));
                true
            }
            "unyank" => {
                self.saving_mut(sid).unwrap().cut = false;
                false
            }
            "paste" if self.saving(sid).is_some_and(|s| s.cut) => {
                let cwd = self.tab(sid).unwrap().cwd.clone();
                self.save_move(sid, &cwd);
                true
            }
            "drop" => {
                let Some(dir) = c.arg(0).map(PathBuf::from) else {
                    return false;
                };
                let s = self.saving(sid).unwrap().clone();
                if !c.args[1..].iter().any(|p| s.holds(Path::new(p))) {
                    return false;
                }
                if dir.is_dir() {
                    self.save_move(sid, &dir);
                }
                true
            }
            // A bulk rename with it, an opener for it, a file operation.
            "rename" if self.targets_saving(sid) => {
                self.notice(sid, "warn", NOT_SAVED);
                true
            }
            "open" if c.flag("interactive") && self.hovering_save(sid) => {
                self.notice(sid, "warn", NOT_SAVED);
                true
            }
            n if NEEDS_FILE.contains(&n) && self.targets_saving(sid) => {
                self.notice(sid, "warn", NOT_SAVED);
                true
            }
            _ => false,
        }
    }

    /// The rows to save go to `dir` (a cut is done); the list shows them there.
    fn save_move(&mut self, sid: &str, dir: &Path) {
        if super::super::is_virtual(dir) {
            self.notice(sid, "warn", "Not a folder to save in");
            return;
        }
        let s = self.saving_mut(sid).unwrap();
        s.dir = dir.to_path_buf();
        s.cut = false;
        let first = s.paths()[0].clone();
        self.cd(sid, dir);
        self.refresh_session(sid);
        self.hover(sid, &first);
    }

    /// `escape` with nothing else to escape: drops a cut; false when there
    /// was none.
    pub(in crate::manager) fn saving_escape(&mut self, sid: &str) -> bool {
        match self.saving_mut(sid) {
            Some(s) if s.cut => {
                s.cut = false;
                true
            }
            _ => false,
        }
    }

    /// The rename's answer: a plain name, not a path.
    pub(in crate::manager) fn save_renamed(&mut self, sid: &str, from: &str, value: &str) {
        let v = value.trim();
        if v.is_empty() || v == from {
            return;
        }
        if v.contains('/') || v == "." || v == ".." {
            self.notice(sid, "warn", "A name, not a path: x and p move it");
            return;
        }
        let Some(s) = self.saving_mut(sid) else {
            return;
        };
        if s.names.iter().any(|n| n == v) {
            return;
        }
        let Some(n) = s.names.iter_mut().find(|n| *n == from) else {
            return;
        };
        *n = v.to_string();
        let p = s.dir.join(v);
        self.refresh_session(sid);
        self.hover(sid, &p);
    }

    /// Saves the rows where they are: a name taken there is asked first.
    pub(in crate::manager) fn save_here(&mut self, sid: &str) {
        let Some(s) = self.saving(sid).cloned() else {
            return;
        };
        let paths = s.paths();
        if let Some(dir) = paths.iter().find(|p| p.is_dir()) {
            let n = dir.file_name().unwrap_or_default().to_string_lossy();
            self.notice(
                sid,
                "warn",
                format!("A folder is named {n}: r renames the file"),
            );
            return;
        }
        self.save_to(sid, paths);
    }

    /// Ends the pick with `paths`, asking first when one is there.
    pub(in crate::manager) fn save_to(&mut self, sid: &str, paths: Vec<PathBuf>) {
        let Some(first) = paths.iter().find(|p| p.symlink_metadata().is_ok()).cloned() else {
            self.end_pick(sid, paths);
            return;
        };
        let id = self.ask_id();
        let ask = self.replace_ask(id, &first);
        let ask = match ask {
            Ask::Confirm {
                id,
                body,
                lines,
                danger,
                ..
            } => Ask::Confirm {
                id,
                title: if paths.len() == 1 {
                    "Save over this file?".into()
                } else {
                    "Save over these files?".into()
                },
                body,
                lines: if paths.len() == 1 {
                    lines
                } else {
                    paths
                        .iter()
                        .filter(|p| p.symlink_metadata().is_ok())
                        .map(|p| p.to_string_lossy().into_owned())
                        .collect()
                },
                danger,
                icon: "save_as".into(),
                accept: "Save over".into(),
                cancel: String::new(),
            },
            other => other,
        };
        self.ask(sid, id, Then::SaveOver { paths }, |_| ask);
    }

    /// "Save over?" said yes: the old files go to the trash first (one
    /// undo brings them back), then the paths go to the app.
    pub(in crate::manager) fn save_over(&mut self, sid: &str, paths: Vec<PathBuf>) {
        let there: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.symlink_metadata().is_ok())
            .cloned()
            .collect();
        let mut recs = Vec::new();
        let mut lost = None;
        let mut failed = None;
        for p in &there {
            let r = self
                .roots
                .guard("save over", p)
                .and_then(|()| self.clear_way(p));
            match r {
                Ok(w) => {
                    recs.extend(w.rec);
                    lost = lost.or(w.lost);
                }
                Err(e) => {
                    failed = Some(format!("{}: {e}", p.display()));
                    break;
                }
            }
        }
        // Journaled even when one failed: what went to the trash comes back.
        if !recs.is_empty() || lost.is_some() {
            let what = super::super::undo::what(&there);
            self.journal_push(crate::undo::Entry {
                what: format!("overwrite of {what}"),
                recs,
                lost,
            });
        }
        match failed {
            Some(e) => self.notice(sid, "error", e),
            None => self.end_pick(sid, paths),
        }
    }
}
