//! Moving around: the cursor, folders, history, sort, hidden, filter,
//! find; the selection and visual mode; tabs.

use std::path::{Path, PathBuf};

use spectra_files_core::model::Ask;

use super::cmd::Cmd;
use super::tab::{Tab, Visual, filter_ok, smart_match};
use super::{Manager, Then};
use crate::fs;

/// Rows per window sent to a client, and how near its edge the cursor may
/// come before a new window goes out.
pub const WINDOW: usize = 1000;
const MARGIN: usize = 200;

impl Manager {
    /// Reads the current tab's folder into its listing again.
    pub fn refresh_session(&mut self, sid: &str) {
        self.folder_sort(sid);
        let Some(s) = self.sessions.get(sid) else {
            return;
        };
        let cwd = s.tab().cwd.clone();
        if super::trash::is_trash(&cwd) {
            let entries = self.trash_entries();
            let tab = self.sessions.get_mut(sid).unwrap().tab_mut();
            tab.set_items(&entries, |_| true);
            fit_offset(tab);
            self.out.dirty.insert(sid.to_string());
            return;
        }
        if let Some(hits) = s.tab().search.as_ref().map(|x| x.hits.clone()) {
            let tab = self.sessions.get_mut(sid).unwrap().tab_mut();
            tab.set_items(&hits, |_| true);
            fit_offset(tab);
            self.out.dirty.insert(sid.to_string());
            return;
        }
        if super::places::is_places(&cwd) {
            let entries = self.places_entries();
            let tab = self.sessions.get_mut(sid).unwrap().tab_mut();
            tab.set_items(&entries, |_| true);
            fit_offset(tab);
            self.out.dirty.insert(sid.to_string());
            return;
        }
        // A save lists every file (what you could save over, 158).
        let filter = s
            .filter
            .filter(|_| s.saving.is_none())
            .and_then(|i| s.pick.as_ref().and_then(|p| p.filters.get(i).cloned()));
        let folder = self.folders.get(&cwd).clone();
        let saving = self.saving_rows(sid, &cwd);
        let entries = if saving.is_empty() {
            folder.entries.clone()
        } else {
            folder.entries.iter().cloned().chain(saving).collect()
        };
        let s = self.sessions.get_mut(sid).unwrap();
        let tab = s.tab_mut();
        tab.set_items(&entries, |e| {
            filter
                .as_ref()
                .is_none_or(|f| filter_ok(f, e, || fs::mimes_of(&cwd.join(&e.name), e)))
        });
        fit_offset(tab);
        if let Some(err) = folder.error {
            self.notice(sid, "error", format!("{}: {err}", cwd.display()));
        }
        self.out.dirty.insert(sid.to_string());
    }

    /// A folder changed on disk: every session showing it reads it again.
    pub fn changed(&mut self, dir: &Path) {
        // A server's folder keeps its last listing when it can't be read
        // (the server went away; it is connected again).
        if self.remote_root(dir).is_some() {
            self.folders.reread(dir);
        } else {
            self.folders.invalidate(dir);
        }
        self.search_changed(dir);
        let ids: Vec<String> = self.sessions.keys().cloned().collect();
        for id in ids {
            let s = &self.sessions[&id];
            let t = s.tab();
            let shows = t.cwd == dir
                || t.cwd.parent() == Some(dir)
                || t.hovered_path().as_deref() == Some(dir)
                || (super::trash::is_trash(&t.cwd) && self.is_trash_dir(dir));
            if shows {
                self.refresh_session(&id);
            }
        }
    }

    pub(super) fn go(&mut self, sid: &str, dir: &Path, hover: Option<String>) {
        let Some(t) = self.tab_mut(sid) else { return };
        t.go(dir, true);
        if let Some(h) = hover {
            t.hovered_in.insert(dir.to_path_buf(), h);
        }
        self.refresh_session(sid);
    }

    pub(super) fn nav(&mut self, sid: &str, name: &str, c: &Cmd) {
        let page = self.sessions[sid].viewport;
        let home = self.home.clone();
        let t = self.tab_mut(sid).unwrap();
        let cwd = t.cwd.clone();
        match name {
            "arrow" => {
                t.arrow(c.arg(0).unwrap_or("0"), page);
                fit_offset(t);
            }
            "leave" if t.search.is_some() => self.search_exit(sid),
            "leave" if super::places::is_places(&cwd) => {}
            "leave" if super::trash::is_trash(&cwd) => {
                self.go(sid, Path::new(super::places::PLACES), None);
            }
            "leave" if cwd == Path::new("/") => {
                self.go(sid, Path::new(super::places::PLACES), None);
            }
            "leave" => {
                if let Some(p) = cwd.parent().map(Path::to_path_buf) {
                    let me = cwd.file_name().map(|n| n.to_string_lossy().into_owned());
                    self.go(sid, &p, me);
                }
            }
            "enter" if super::places::is_places(&cwd) => {
                if let Some(p) = t.hovered().and_then(|e| e.place.clone()) {
                    self.place_enter(sid, &p, true);
                }
            }
            "enter" => {
                if let Some(e) = t.hovered().filter(|e| e.dir).cloned() {
                    let p = t.path_of(&e);
                    self.go(sid, &p, None);
                }
            }
            "back" | "forward" => {
                let to = if name == "back" {
                    t.back.pop()
                } else {
                    t.fwd.pop()
                };
                if let Some(to) = to {
                    if name == "back" {
                        t.fwd.push(cwd);
                    } else {
                        t.back.push(cwd);
                    }
                    t.go(&to, false);
                    self.refresh_session(sid);
                }
            }
            "cd" if c.flag("interactive") => {
                let id = self.ask_id();
                self.ask(sid, id, Then::Cd { bar: false }, |id| {
                    let mut a = Ask::input(id, "Change directory:", String::new(), 0, "top", false);
                    if let Ask::Input { complete, .. } = &mut a {
                        *complete = "folders".into();
                    }
                    a
                });
            }
            "cd" => {
                let p = fs::expand(c.arg(0).unwrap_or("~"), &home, &cwd);
                self.cd(sid, &p);
            }
            "reveal" => {
                let p = fs::expand(c.arg(0).unwrap_or("~"), &home, &cwd);
                self.reveal(sid, &p);
            }
            "show" => {
                let p = fs::expand(c.arg(0).unwrap_or("~"), &home, &cwd);
                if p.is_dir() {
                    self.cd(sid, &p);
                } else {
                    self.reveal(sid, &p);
                    self.nc_show(sid, &p);
                }
            }
            "follow" => {
                if let Some(target) = t.hovered().and_then(|e| e.target.clone()) {
                    let p = fs::normalize(&cwd.join(target));
                    self.cd(sid, &p);
                }
            }
            "hidden" => {
                t.show_hidden = match c.arg(0) {
                    Some("show") => true,
                    Some("hide") => false,
                    _ => !t.show_hidden,
                };
                self.refresh_session(sid);
                self.search_again(sid);
            }
            "sort" => self.sort_cmd(sid, c),
            "linemode" => self.linemode_cmd(sid, c),
            "filter" => {
                let value = t.filter.clone();
                let id = self.ask_id();
                self.ask(sid, id, Then::Filter, |id| {
                    let n = value.chars().count();
                    Ask::input(id, "Filter:", value, n, "top", true)
                });
            }
            "find" => {
                let prev = c.flag("previous");
                let id = self.ask_id();
                self.ask(sid, id, Then::Find { prev }, |id| {
                    Ask::input(
                        id,
                        if prev { "Find previous:" } else { "Find next:" },
                        String::new(),
                        0,
                        "top",
                        true,
                    )
                });
            }
            "find_arrow" => {
                let p = t.find.clone();
                find(t, &p, c.flag("previous"), false);
            }
            _ => {}
        }
    }

    /// `cd`: a folder is entered, a file's folder entered with it hovered.
    pub(super) fn cd(&mut self, sid: &str, p: &Path) {
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => self.go(sid, p, None),
            Ok(_) => self.reveal(sid, p),
            Err(e) => self.notice(sid, "error", format!("{}: {e}", p.display())),
        }
    }

    /// yazi's `reveal`: `p`'s folder with `p` hovered (a folder too).
    pub(super) fn reveal(&mut self, sid: &str, p: &Path) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
        let dir = p
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("/"));
        self.go(sid, &dir, name.clone());
        if let (Some(t), Some(n)) = (self.tab_mut(sid), name)
            && let Some(i) = t.items.iter().position(|e| e.name == n)
        {
            t.cursor = i;
            t.remember();
            fit_offset(t);
        }
    }

    pub(super) fn select(&mut self, sid: &str, name: &str, c: &Cmd) {
        let t = self.tab_mut(sid).unwrap();
        match name {
            "toggle" => {
                if let Some(p) = t.hovered_path() {
                    let on = match c.opt("state") {
                        Some("on") => true,
                        Some("off") => false,
                        _ => !t.selected.contains(&p),
                    };
                    if on {
                        t.selected.insert(p);
                    } else {
                        t.selected.remove(&p);
                    }
                }
            }
            "toggle_all" => {
                let all: Vec<PathBuf> = t.items.iter().map(|e| t.path_of(e)).collect();
                for p in all {
                    let on = match c.opt("state") {
                        Some("on") => true,
                        Some("off") => false,
                        _ => !t.selected.contains(&p),
                    };
                    if on {
                        t.selected.insert(p);
                    } else {
                        t.selected.remove(&p);
                    }
                }
            }
            "visual_mode" => {
                if t.visual.is_some() {
                    t.commit_visual();
                } else if !t.items.is_empty() {
                    t.visual = Some(Visual {
                        anchor: t.cursor,
                        unset: c.flag("unset"),
                    });
                }
            }
            _ if c.flag("search") => self.search_exit(sid),
            _ => {
                // escape: visual, then find, then filter, then the
                // selection, then the search.
                if t.visual.is_some() {
                    t.commit_visual();
                } else if !t.find.is_empty() {
                    t.find.clear();
                } else if !t.filter.is_empty() {
                    t.filter.clear();
                    self.refresh_session(sid);
                } else if !t.selected.is_empty() {
                    t.selected.clear();
                } else if t.search.is_some() {
                    self.search_exit(sid);
                } else if !self.saving_escape(sid) && self.sessions[sid].pick.is_some() {
                    // A pick with nothing left to escape: cancelled (158).
                    self.end_pick(sid, Vec::new());
                }
            }
        }
    }

    pub(super) fn tabs(&mut self, sid: &str, name: &str, c: &Cmd) {
        let home = self.home.clone();
        let mgr = self.cfg.mgr.clone();
        let s = self.sessions.get_mut(sid).unwrap();
        let n = c.arg(0).and_then(|a| a.parse::<i64>().ok());
        match name {
            "tab_create" => {
                let dir = match c.arg(0) {
                    Some(p) => fs::expand(p, &home, &s.tab().cwd),
                    None if c.flag("current") => s.tab().cwd.clone(),
                    None => home,
                };
                let mut t = Tab::new(dir, &mgr);
                t.show_hidden = s.tab().show_hidden;
                t.sort = s.tab().sort;
                s.tabs.insert(s.tab + 1, t);
                s.tab += 1;
                self.refresh_session(sid);
            }
            "tab_switch" => {
                let len = s.tabs.len() as i64;
                let to = if c.flag("relative") {
                    (s.tab as i64 + n.unwrap_or(0)).rem_euclid(len)
                } else {
                    n.unwrap_or(0)
                };
                if (0..len).contains(&to) {
                    s.tab = to as usize;
                    self.refresh_session(sid);
                }
            }
            "tab_swap" => {
                let to = s.tab as i64 + n.unwrap_or(0);
                if (0..s.tabs.len() as i64).contains(&to) {
                    s.tabs.swap(s.tab, to as usize);
                    s.tab = to as usize;
                }
            }
            "tab_rename" => {
                let value = s.tab().title();
                let id = self.ask_id();
                self.ask(sid, id, Then::TabRename, |id| {
                    let n = value.chars().count();
                    Ask::input(id, "Rename tab:", value, n, "top", false)
                });
            }
            "tab_close" | "close" => {
                let i = if name == "tab_close" {
                    n.map_or(s.tab, |n| n as usize)
                } else {
                    s.tab
                };
                if s.tabs.len() > 1 && i < s.tabs.len() {
                    s.tabs.remove(i);
                    s.tab = s.tab.min(s.tabs.len() - 1);
                    self.refresh_session(sid);
                } else if s.tabs.len() == 1 {
                    self.quit(sid);
                }
            }
            _ => self.quit(sid),
        }
    }

    /// `q`: the window closes; a pick ends without a choice.
    pub(super) fn quit(&mut self, sid: &str) {
        if self.sessions.get(sid).is_some_and(|s| s.pick.is_some()) {
            self.end_pick(sid, Vec::new());
        } else {
            self.out.close.push(sid.to_string());
        }
    }
}

/// Moves to the next (or previous) row matching `pattern`, wrapping;
/// `here`: the cursor's own row counts (typing a find).
pub fn find(t: &mut Tab, pattern: &str, prev: bool, here: bool) {
    let n = t.items.len();
    if pattern.is_empty() || n == 0 {
        return;
    }
    let start = if here { 0 } else { 1 };
    for k in start..=n {
        let i = if prev {
            (t.cursor + n * 2 - k) % n
        } else {
            (t.cursor + k) % n
        };
        if smart_match(pattern, &t.items[i].name) {
            t.cursor = i;
            t.remember();
            fit_offset(t);
            return;
        }
    }
}

/// Moves the tab's row window when the cursor nears its edge.
pub fn fit_offset(t: &mut Tab) {
    let n = t.items.len();
    if n <= WINDOW {
        t.offset = 0;
        return;
    }
    let near_top = t.offset > 0 && t.cursor < t.offset + MARGIN;
    let near_end = t.offset + WINDOW < n && t.cursor + MARGIN >= t.offset + WINDOW;
    let outside = t.cursor < t.offset || t.cursor >= t.offset + WINDOW;
    if near_top || near_end || outside {
        t.offset = t.cursor.saturating_sub(WINDOW / 2).min(n - WINDOW);
    }
}
