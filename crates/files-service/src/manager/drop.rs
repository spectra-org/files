//! A drop from the window's mouse: files dragged onto a folder (from
//! Files or another app). A task like a paste, the yank left alone.
//!   drop <dir> [--copy | --link] -- <path>…
//! "Move to…" and "Copy to…" (156) carry the selection (or the hovered
//! file) until a folder is chosen, then drop it there:
//!   move_to | copy_to            start carrying
//!   move_to <dir> | copy_to <dir>   drop what is carried (else the targets)
//!   move_to --cancel             stop carrying

use std::path::{Path, PathBuf};

use spectra_files_core::model;

use super::Manager;
use super::cmd::Cmd;
use crate::tasks::Job;

/// What "Move to…" or "Copy to…" carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub copy: bool,
    pub paths: Vec<PathBuf>,
}

impl Carry {
    pub fn info(&self) -> model::Carry {
        model::Carry {
            copy: self.copy,
            count: self.paths.len(),
            name: match self.paths.as_slice() {
                [one] => one
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            },
        }
    }
}

impl Manager {
    pub(super) fn drop_files(&mut self, sid: &str, c: &Cmd) {
        let Some(dir) = c.arg(0).map(PathBuf::from) else {
            return;
        };
        let paths: Vec<PathBuf> = c.args[1..].iter().map(PathBuf::from).collect();
        let how = if c.flag("link") {
            How::Link
        } else if c.flag("copy") {
            How::Copy
        } else {
            How::Move
        };
        self.drop_paths(sid, &dir, paths, how);
    }

    /// `move_to`, `copy_to`.
    pub(super) fn carry(&mut self, sid: &str, name: &str, c: &Cmd) {
        let copy = name == "copy_to";
        if c.flag("cancel") {
            if let Some(s) = self.sessions.get_mut(sid) {
                s.carry = None;
            }
            return;
        }
        let Some(dir) = c.arg(0).map(PathBuf::from) else {
            let Some(t) = self.tab_mut(sid) else {
                return;
            };
            if super::places::is_places(&t.cwd) {
                self.notice(sid, "warn", "Places has no files: open a place first");
                return;
            }
            let paths = t.targets();
            if !paths.is_empty() {
                self.sessions.get_mut(sid).unwrap().carry = Some(Carry { copy, paths });
            }
            return;
        };
        let carried = self.sessions.get_mut(sid).and_then(|s| s.carry.take());
        let (copy, paths) = match carried {
            Some(c) => (c.copy, c.paths),
            None => (
                copy,
                self.tab_mut(sid).map(|t| t.targets()).unwrap_or_default(),
            ),
        };
        self.drop_paths(sid, &dir, paths, if copy { How::Copy } else { How::Move });
    }

    fn drop_paths(&mut self, sid: &str, dir: &Path, paths: Vec<PathBuf>, how: How) {
        if super::places::is_places(dir) || !dir.is_dir() {
            return;
        }
        let mut srcs = Vec::new();
        for p in paths {
            if !p.is_absolute() {
                continue;
            }
            if p.is_dir() && how != How::Link && dir.starts_with(&p) {
                self.notice(sid, "warn", "A folder can't go into itself");
                return;
            }
            // Moved onto its own folder: already there.
            if how == How::Move && p.parent() == Some(dir) {
                continue;
            }
            srcs.push(p);
        }
        if srcs.is_empty() {
            return;
        }
        let dir = dir.to_path_buf();
        self.out.jobs.push(match how {
            How::Link => Job::Link {
                srcs,
                dir,
                relative: false,
            },
            How::Copy | How::Move => Job::Paste {
                srcs,
                dir,
                cut: how == How::Move,
                force: false,
            },
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Move,
    Copy,
    Link,
}
