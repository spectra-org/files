//! Ctrl+V and `p` with nothing yanked by `y` or `x`: a task reads the
//! system clipboard (files, a picture or text) and puts it in this folder.

use super::Manager;
use super::cmd::Cmd;
use crate::tasks::{Ended, Job};
use crate::undo::Rec;

impl Manager {
    pub(super) fn paste_clip(&mut self, sid: &str, c: &Cmd) {
        let Some(dir) = self.tab(sid).map(|t| t.cwd.clone()) else {
            return;
        };
        // Ctrl+C or Ctrl+X in Files: if the clipboard turns out empty its files still go.
        let fallback = self.yank.clone().map(|y| (y.paths, y.cut));
        if fallback.as_ref().is_some_and(|f| f.1) {
            self.yank = None;
        }
        let token = self.ask_id();
        self.clips.insert(token, sid.to_string());
        self.out.jobs.push(Job::PasteClip {
            dir,
            force: c.flag("force"),
            fallback,
            token,
        });
        self.out.dirty.extend(self.sessions.keys().cloned());
    }

    /// A clipboard paste ended: the new file is hovered and named, a failure said.
    pub(super) fn clip_ended(&mut self, token: u64, end: &Ended, error: Option<&str>) {
        let Some(sid) = self.clips.remove(&token) else {
            return;
        };
        if !self.sessions.contains_key(&sid) {
            return;
        }
        match error {
            Some(e) => self.notice(&sid, "warn", e),
            None => {
                if let Some(said) = end.info.log.last().filter(|l| l.starts_with("Pasted "))
                    && let Some(path) = end.recs.iter().rev().find_map(Rec::made_path)
                {
                    let path = path.to_path_buf();
                    self.hover(&sid, &path);
                    self.notice(&sid, "info", format!("{said} (u undoes)"));
                }
            }
        }
        self.out.dirty.insert(sid);
    }
}
