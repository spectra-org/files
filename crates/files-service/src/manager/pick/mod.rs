//! Picking for another app (the FileChooser portal, 153, 158): a session
//! whose open (`Enter`, `o`) chooses instead of opening, like a dialog's
//! default button. Open: Enter on a folder goes in, on a file (or with a
//! selection) chooses; folder picks choose the selection or, with
//! `pick_accept` (`Ctrl+Enter`), the folder you are in. Save: the file is a
//! row (`saving`): Enter on it or `pick_accept` saves it where it is, Enter
//! on an existing file saves over that one (asked). Everything works by
//! keys; `escape` with nothing to escape and `q` cancel. The chosen paths
//! go out once, in `Out::picked`, and the session ends.

mod remember;
pub mod saving;

use std::path::PathBuf;

use spectra_files_core::model::{PickKind, PickResult, PickSpec};

pub use remember::{PickDirs, load as load_dirs, save as save_dirs};

use super::Manager;
use super::cmd::Cmd;
use crate::open::glob_match;

/// The app's filter whose globs match `name` (a save's type follows its
/// extension, 158).
pub fn filter_for(spec: &PickSpec, name: &str) -> Option<usize> {
    let lower = name.to_lowercase();
    spec.filters.iter().position(|f| {
        !f.globs.is_empty()
            && !f.globs.iter().any(|g| g == "*")
            && f.globs
                .iter()
                .any(|g| glob_match(&g.to_lowercase(), &lower))
    })
}

impl Manager {
    fn spec(&self, sid: &str) -> Option<PickSpec> {
        self.sessions.get(sid).and_then(|s| s.pick.clone())
    }

    /// `open` in a pick.
    pub(super) fn pick_open(&mut self, sid: &str) {
        let Some(spec) = self.spec(sid) else { return };
        if spec.kind != PickKind::Open {
            self.save_open(sid, &spec);
            return;
        }
        let t = self.tab_mut(sid).unwrap();
        t.commit_visual();
        let hovered = t.hovered().cloned();
        let hovered_path = t.hovered_path();
        let selected: Vec<PathBuf> = t.selected.iter().cloned().collect();
        if selected.is_empty() {
            match (&hovered, hovered_path) {
                (Some(e), _) if e.dir => self.nav(sid, "enter", &Cmd::default()),
                (Some(_), Some(p)) if !spec.directory => self.end_pick(sid, vec![p]),
                _ => {}
            }
            return;
        }
        self.choose(sid, &spec, selected);
    }

    /// Enter in a save pick: on a row to save, save; on a folder, in; on
    /// an existing file (SaveFile), save over it.
    fn save_open(&mut self, sid: &str, spec: &PickSpec) {
        if self.hovering_save(sid) {
            self.save_here(sid);
            return;
        }
        let t = self.tab_mut(sid).unwrap();
        let Some(e) = t.hovered().cloned() else {
            return;
        };
        if e.dir {
            self.nav(sid, "enter", &Cmd::default());
            return;
        }
        let Some(p) = t.hovered_path() else { return };
        if spec.kind == PickKind::Save {
            self.save_to(sid, vec![p]);
        } else {
            self.notice(sid, "warn", "Enter on a file to save: these save together");
        }
    }

    /// Ends the pick with the selection, checked against what the app asked.
    fn choose(&mut self, sid: &str, spec: &PickSpec, paths: Vec<PathBuf>) {
        let want_dirs = spec.directory;
        let ok: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| p.is_dir() == want_dirs)
            .collect();
        if ok.is_empty() {
            let what = if want_dirs { "folders" } else { "files" };
            self.notice(sid, "warn", format!("This app asks for {what}"));
            return;
        }
        if ok.len() > 1 && !spec.multiple {
            self.notice(sid, "warn", "This app takes one");
            return;
        }
        self.end_pick(sid, ok);
    }

    pub(super) fn pick_cmd(&mut self, sid: &str, name: &str, c: &Cmd) {
        let Some(spec) = self.spec(sid) else { return };
        if name == "pick_filter" {
            // A save's type follows its name (158): no filter to switch.
            let n = spec.filters.len();
            if spec.kind != PickKind::Open || n == 0 {
                return;
            }
            let s = self.sessions.get_mut(sid).unwrap();
            let cur = s.filter.unwrap_or(0) as i64;
            let step = match c.arg(0) {
                Some("prev") => -1,
                Some(x) => x.parse().unwrap_or(1),
                None => 1,
            };
            s.filter = Some((cur + step).rem_euclid(n as i64) as usize);
            self.refresh_session(sid);
            return;
        }
        if name == "pick_app" {
            self.pick_app(sid, c.arg(0).unwrap_or_default());
            return;
        }
        if spec.kind != PickKind::Open {
            self.save_here(sid);
            return;
        }
        let cwd = self.tab(sid).unwrap().cwd.clone();
        let t = self.tab_mut(sid).unwrap();
        t.commit_visual();
        let mut sel: Vec<PathBuf> = t.selected.iter().cloned().collect();
        if sel.is_empty() {
            sel = if spec.directory {
                vec![cwd]
            } else {
                t.hovered_path().into_iter().collect()
            };
        }
        self.choose(sid, &spec, sel);
    }

    /// The picker window names the asking app's window class: an app
    /// without a portal id is remembered by it; a pick that did not move
    /// yet opens where that app last picked.
    fn pick_app(&mut self, sid: &str, class: &str) {
        let how = self.cfg.picker.remember;
        let Some(s) = self.sessions.get_mut(sid) else {
            return;
        };
        let Some(spec) = s.pick.as_ref() else { return };
        if !spec.app_id.is_empty() || class.is_empty() || !s.app_key.is_empty() {
            return;
        }
        let from_app = spec.folder.is_some();
        s.app_key = class.to_string();
        let t = s.tab();
        let untouched = t.back.is_empty() && s.saving.as_ref().is_none_or(|v| v.dir == t.cwd);
        if from_app || !untouched || how != spectra_files_core::config::PickRemember::App {
            return;
        }
        let Some(dir) = self.picks.dirs.get(class).map(PathBuf::from) else {
            return;
        };
        if !dir.is_dir() || dir == self.tab(sid).unwrap().cwd {
            return;
        }
        if let Some(v) = self.sessions.get_mut(sid).unwrap().saving.as_mut() {
            v.dir = dir.clone();
        }
        let t = self.tab_mut(sid).unwrap();
        t.go(&dir, false);
        self.refresh_session(sid);
    }

    /// The pick is over: `paths` (empty: cancelled) go to the asker once.
    pub fn end_pick(&mut self, sid: &str, paths: Vec<PathBuf>) {
        let Some(s) = self.sessions.remove(sid) else {
            return;
        };
        let Some(spec) = s.pick.clone() else {
            self.sessions.insert(sid.to_string(), s);
            return;
        };
        let cancelled = paths.is_empty();
        if !cancelled {
            let dir = match &s.saving {
                Some(v) => paths[0]
                    .parent()
                    .map(PathBuf::from)
                    .unwrap_or(v.dir.clone()),
                None => s.tab().cwd.clone(),
            };
            let how = self.cfg.picker.remember;
            if !super::is_virtual(&dir) && self.picks.keep(how, &s.app_key, &dir) {
                self.out.picks = true;
            }
        }
        // A save's type is the one its name matches (else the app's).
        let filter = match (&s.saving, paths.first()) {
            (Some(_), Some(p)) => {
                let n = p.file_name().unwrap_or_default().to_string_lossy();
                filter_for(&spec, &n).or(spec.filter)
            }
            _ => s.filter,
        };
        self.pending.retain(|_, (owner, _)| owner != sid);
        self.out.picked.push((
            sid.to_string(),
            PickResult {
                paths: paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
                filter,
                cancelled,
                choices: if cancelled {
                    Vec::new()
                } else {
                    s.choices
                        .iter()
                        .map(|c| (c.id.clone(), c.value.clone()))
                        .collect()
                },
            },
        ));
        self.out.close.push(sid.to_string());
        self.out.dirty.remove(sid);
    }

    /// Starts a pick session: where it opens and its id.
    pub fn start_pick(&mut self, spec: PickSpec) -> String {
        let id = self.new_pick_id();
        let dir = spec
            .folder
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| self.picks.recall(self.cfg.picker.remember, &spec.app_id))
            .unwrap_or_else(|| self.home.clone());
        self.open_session(&id, &dir, Some(spec));
        id
    }
}
