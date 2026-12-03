//! Sorts per folder (157): a folder takes the sort you changed there with
//! `,` (kept), else its `[[sort.folder]]` rule, else `[mgr]`'s; date
//! groups while sorted by a time.

pub mod groups;
pub mod kept;
pub mod rules;

use std::path::Path;

use spectra_files_core::config::{Groups, Linemode, SortBy};

use super::Manager;
use super::cmd::Cmd;
use crate::fs::SortOpts;
use kept::Kept;

/// What a folder sorts by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FolderView {
    pub sort: SortOpts,
    pub linemode: Linemode,
    pub groups: Groups,
}

impl Manager {
    /// The sort `dir` takes now.
    pub fn sort_for(&self, dir: &Path) -> FolderView {
        let m = &self.cfg.mgr;
        let mut v = FolderView {
            sort: SortOpts {
                by: m.sort_by,
                reverse: m.sort_reverse,
                dir_first: m.sort_dir_first,
                sensitive: m.sort_sensitive,
            },
            linemode: m.linemode,
            groups: m.groups,
        };
        if let Some(r) = rules::find(
            &self.cfg.sort.folder,
            dir,
            &self.home,
            &self.env.config_home,
        ) {
            v.sort.by = r.by.unwrap_or(v.sort.by);
            v.sort.reverse = r.reverse.unwrap_or(v.sort.reverse);
            v.sort.dir_first = r.dir_first.unwrap_or(v.sort.dir_first);
            v.linemode = r.linemode.unwrap_or(v.linemode);
            v.groups = r.groups.unwrap_or(v.groups);
        }
        if let Some(k) = self.sorts.get(dir) {
            v.sort.by = k.by;
            v.sort.reverse = k.reverse;
            v.sort.dir_first = k.dir_first;
            v.linemode = k.linemode;
            v.groups = k.groups;
        }
        v
    }

    /// A tab that entered another folder takes that folder's sort
    /// (Places and the trash keep the tab's).
    pub(super) fn folder_sort(&mut self, sid: &str) {
        let Some(t) = self.tab(sid) else { return };
        let cwd = t.cwd.clone();
        if super::is_virtual(&cwd) || t.sorted_for.as_deref() == Some(cwd.as_path()) {
            return;
        }
        let v = self.sort_for(&cwd);
        let t = self.tab_mut(sid).unwrap();
        t.sort = v.sort;
        t.linemode = v.linemode;
        t.groups = v.groups;
        t.sorted_for = Some(cwd);
    }

    /// After the kept sorts were read: every tab sorts its folder again.
    pub fn sorts_loaded(&mut self) {
        let ids: Vec<String> = self.sessions.keys().cloned().collect();
        for id in ids {
            if let Some(s) = self.sessions.get_mut(&id) {
                for t in &mut s.tabs {
                    t.sorted_for = None;
                }
            }
            self.refresh_session(&id);
        }
    }

    /// yazi's `sort` (`by`, `--reverse`, `--dir-first`, `--sensitive`) and
    /// Files' own `--groups=date|off` (alone it changes only the groups)
    /// and `--reset` (back to the folder's default); the folder keeps it.
    pub(super) fn sort_cmd(&mut self, sid: &str, c: &Cmd) {
        let Some(t) = self.tab_mut(sid) else { return };
        let cwd = t.cwd.clone();
        if c.flag("reset") {
            t.sorted_for = None;
            if self.sorts.forget(&cwd) {
                self.out.sorts = true;
            }
            self.refresh_session(sid);
            return;
        }
        let only_groups = c.arg(0).is_none() && c.opts.contains_key("groups");
        if !only_groups {
            if let Some(by) = c.arg(0).and_then(SortBy::parse) {
                t.sort.by = by;
            }
            t.sort.reverse = c.flag("reverse");
            if c.opts.contains_key("dir-first") {
                t.sort.dir_first = c.flag("dir-first");
            }
            if c.opts.contains_key("sensitive") {
                t.sort.sensitive = c.flag("sensitive");
            }
        }
        if let Some(g) = c.opt("groups").and_then(Groups::parse) {
            t.groups = g;
        }
        self.keep_sort(sid);
        self.refresh_session(sid);
    }

    /// yazi's `linemode`; a folder that keeps a sort keeps it too.
    pub(super) fn linemode_cmd(&mut self, sid: &str, c: &Cmd) {
        let Some(t) = self.tab_mut(sid) else { return };
        if let Some(m) = c.arg(0).and_then(Linemode::parse) {
            t.linemode = m;
        }
        let cwd = t.cwd.clone();
        if self.sorts.get(&cwd).is_some() {
            self.keep_sort(sid);
        }
    }

    fn keep_sort(&mut self, sid: &str) {
        let Some(t) = self.tab(sid) else { return };
        if super::is_virtual(&t.cwd) {
            return;
        }
        let k = Kept {
            by: t.sort.by,
            reverse: t.sort.reverse,
            dir_first: t.sort.dir_first,
            linemode: t.linemode,
            groups: t.groups,
        };
        let cwd = t.cwd.clone();
        if self.sorts.get(&cwd) != Some(&k) {
            self.sorts.keep(&cwd, k);
            self.out.sorts = true;
        }
    }
}
