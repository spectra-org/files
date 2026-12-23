//! Acting on files: open, yank and paste, link, remove, create, rename,
//! copy a path. File system work becomes a task (`Out::jobs`); questions go
//! to the window (`ask`) and continue in `answer`.

use std::path::{Path, PathBuf};

use spectra_files_core::model::Ask;

use super::cmd::Cmd;
use super::{Manager, Then, Yank};
use crate::fs;
use crate::open;
use crate::tasks::Job;

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// yazi's "{n} selected file{s}".
pub fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Where the caret starts in a rename: yazi's `--cursor`.
pub fn rename_cursor(name: &str, how: Option<&str>) -> usize {
    let len = name.chars().count();
    match how {
        Some("start") => 0,
        Some("before_ext") => match name.rfind('.') {
            Some(i) if i > 0 => name[..i].chars().count(),
            _ => len,
        },
        _ => len,
    }
}

impl Manager {
    pub(super) fn ask(&mut self, sid: &str, id: u64, then: Then, make: impl FnOnce(u64) -> Ask) {
        self.pending.insert(id, (sid.to_string(), then));
        self.out.asks.push((sid.to_string(), make(id)));
    }

    pub(super) fn act(&mut self, sid: &str, name: &str, c: &Cmd) {
        // `p`, Ctrl+V: what Files yanked with `y` or `x`; else the system clipboard.
        if name == "paste" && self.yank.as_ref().is_none_or(|y| y.clip) {
            return self.paste_clip(sid, c);
        }
        let t = self.tab_mut(sid).unwrap();
        let cwd = t.cwd.clone();
        match name {
            "open" => self.open(sid, c),
            "yank" => {
                let paths = t.targets();
                if !paths.is_empty() {
                    t.selected.clear();
                    let (cut, clip) = (c.flag("cut"), c.flag("clipboard"));
                    if clip {
                        self.out.clip_set = Some((sid.to_string(), paths.clone(), cut));
                    }
                    self.yank = Some(Yank { cut, paths, clip });
                    self.out.dirty.extend(self.sessions.keys().cloned());
                }
            }
            "unyank" => {
                self.yank = None;
                self.out.dirty.extend(self.sessions.keys().cloned());
            }
            "paste" | "link" | "hardlink" => {
                let Some(y) = self.yank.clone() else { return };
                let job = match name {
                    "paste" => Job::Paste {
                        srcs: y.paths,
                        dir: cwd,
                        cut: y.cut,
                        force: c.flag("force"),
                    },
                    "link" => Job::Link {
                        srcs: y.paths,
                        dir: cwd,
                        relative: c.flag("relative"),
                    },
                    _ => Job::Hardlink {
                        srcs: y.paths,
                        dir: cwd,
                    },
                };
                if name == "paste" && y.cut {
                    self.yank = None;
                }
                self.out.jobs.push(job);
            }
            "remove" => {
                let paths = t.targets();
                if paths.is_empty() {
                    return;
                }
                // GVfs' servers have no trash: `d` asks yazi's "Permanently delete".
                let no_trash = paths.iter().any(|p| self.remote_root(p).is_some());
                let permanently = c.flag("permanently") || no_trash;
                if c.flag("force") && !no_trash {
                    self.remove_now(sid, paths, permanently);
                    return;
                }
                let n = paths.len();
                let lines = paths.iter().map(|p| name_of(p)).collect();
                let title = if permanently {
                    format!("Permanently delete {n} selected file{}?", plural(n))
                } else {
                    format!("Trash {n} selected file{}?", plural(n))
                };
                let id = self.ask_id();
                self.ask(sid, id, Then::Remove { paths, permanently }, |id| {
                    Ask::Confirm {
                        id,
                        title,
                        body: if no_trash && !c.flag("permanently") {
                            "The server has no trash: deleted for good (u can't undo it):".into()
                        } else if permanently {
                            "Deleted for good: u can't undo it.".into()
                        } else {
                            String::new()
                        },
                        lines,
                        danger: permanently,
                        icon: String::new(),
                        accept: if permanently {
                            "Delete"
                        } else {
                            "Move to trash"
                        }
                        .into(),
                        cancel: String::new(),
                    }
                });
            }
            "create" => {
                let dir = c.flag("dir");
                let id = self.ask_id();
                self.ask(
                    sid,
                    id,
                    Then::Create {
                        dir,
                        force: c.flag("force"),
                    },
                    |id| {
                        Ask::input(
                            id,
                            if dir { "Create (dir):" } else { "Create:" },
                            String::new(),
                            0,
                            "top",
                            false,
                        )
                    },
                );
            }
            "rename" => {
                t.commit_visual();
                if t.selected.len() > 1 && !c.flag("hovered") {
                    let paths = t.selected.iter().cloned().collect();
                    self.bulk_rename(sid, paths);
                    return;
                }
                let from = match t.selected.iter().next().cloned() {
                    Some(p) => p,
                    None => match t.hovered_path() {
                        Some(p) => p,
                        None => return,
                    },
                };
                let value = name_of(&from);
                let cursor = rename_cursor(&value, c.opt("cursor"));
                let force = c.flag("force");
                let id = self.ask_id();
                self.ask(sid, id, Then::Rename { from, force }, |id| {
                    Ask::input(id, "Rename:", value, cursor, "hovered", false)
                });
            }
            "copy" => {
                let paths = t.targets();
                let what = c.arg(0).unwrap_or("path");
                let text = paths
                    .iter()
                    .map(|p| copy_text(p, what))
                    .collect::<Vec<_>>()
                    .join("\n");
                if !text.is_empty() {
                    self.out.clipboard.push((sid.to_string(), text));
                }
            }
            _ => {}
        }
    }

    pub(super) fn remove_now(&mut self, sid: &str, paths: Vec<PathBuf>, permanently: bool) {
        if let Some(t) = self.tab_mut(sid) {
            for p in &paths {
                t.selected.remove(p);
            }
        }
        self.out.jobs.push(if permanently {
            Job::Delete { paths }
        } else {
            Job::Trash { paths }
        });
    }

    fn open(&mut self, sid: &str, c: &Cmd) {
        if self.sessions[sid].pick.is_some() {
            self.pick_open(sid);
            return;
        }
        if let Some(p) = self.hovered_place(sid) {
            self.place_enter(sid, &p, true);
            return;
        }
        let t = self.tab_mut(sid).unwrap();
        t.commit_visual();
        let hovered_dir = t.hovered().is_some_and(|e| e.dir);
        if !c.flag("interactive") && t.selected.is_empty() && hovered_dir {
            self.nav(sid, "enter", &Cmd::default());
            return;
        }
        let paths = if c.flag("hovered") {
            t.hovered_path().into_iter().collect()
        } else {
            t.targets()
        };
        let Some(first) = paths.first().cloned() else {
            return;
        };
        let Ok(e) = fs::stat(&first) else { return };
        let mime = fs::mime_of(&first, &e);
        let rules = self.cfg.open.effective();
        let names = open::matching(&rules, &e.name, &mime, e.dir).to_vec();
        let openers = open::openers(&self.cfg.openers(), &names);
        if openers.is_empty() {
            self.notice(sid, "warn", format!("No opener for {mime}"));
            return;
        }
        if c.flag("interactive") {
            let mut options: Vec<String> = openers
                .iter()
                .map(|o| {
                    if o.desc.is_empty() {
                        o.run.clone()
                    } else {
                        o.desc.clone()
                    }
                })
                .collect();
            // The trash view: yazi's `trash` openers after the others.
            let mut extra = Vec::new();
            if self
                .tab(sid)
                .is_some_and(|t| super::trash::is_trash(&t.cwd))
            {
                options.extend(["Restore selected files".into(), "Empty trash bin".into()]);
                extra = vec!["trash_restore".into(), "trash_empty".into()];
            }
            let id = self.ask_id();
            let then = Then::OpenWith {
                paths,
                openers,
                extra,
            };
            self.ask(sid, id, then, |id| Ask::Pick {
                id,
                title: "Open with:".into(),
                options,
                icon: String::new(),
            });
            return;
        }
        self.start_opener(sid, &openers[0], &paths);
    }

    pub(super) fn start_opener(
        &mut self,
        sid: &str,
        o: &spectra_files_core::config::Opener,
        paths: &[PathBuf],
    ) {
        if crate::archive::is_extract(&o.run) {
            self.extract_start(sid, paths);
            return;
        }
        let cwd = paths
            .first()
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.home.clone());
        let spawn = open::command(o, paths, &cwd, &self.cfg.terminal);
        self.out.spawns.push(spawn);
    }
}

/// yazi's `copy` targets.
pub fn copy_text(p: &Path, what: &str) -> String {
    let dir = p.parent().unwrap_or(Path::new("/"));
    let url = |p: &Path| format!("file://{}", crate::trash::encode_path(p));
    match what {
        "dirpath" => dir.to_string_lossy().into_owned(),
        "filename" => name_of(p),
        "name_without_ext" => {
            let n = name_of(p);
            match n.rfind('.') {
                Some(i) if i > 0 => n[..i].to_string(),
                _ => n,
            }
        }
        "url" => url(p),
        "dirurl" => url(dir),
        _ => p.to_string_lossy().into_owned(),
    }
}
