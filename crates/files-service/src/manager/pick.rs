//! Picking for another app (the FileChooser portal): a session whose
//! open (`Enter`, `o`) chooses instead of opening, like a GTK dialog's
//! "Open". Open: Enter on a folder goes in, on a file (or with a selection)
//! chooses; folder picks choose the selection or, with `pick_accept`
//! (`Ctrl+Enter`), the folder you are in. Save: a "Save as:" field opens at
//! once with the app's name; Enter on an existing file asks to replace it.
//! `q` and `Esc` from the window cancel. The chosen paths go out once, in
//! `Out::picked`, and the session ends.

use std::path::PathBuf;

use spectra_files_core::model::{Ask, PickKind, PickResult, PickSpec};

use super::Manager;
use super::Then;
use super::act::rename_cursor;
use super::answer::overwrite;
use super::cmd::Cmd;

impl Manager {
    pub(super) fn pick_started(&mut self, sid: &str, spec: &PickSpec) {
        if spec.kind == PickKind::Save {
            self.ask_save_name(sid, &spec.name.clone());
        }
    }

    fn ask_save_name(&mut self, sid: &str, value: &str) {
        let value = value.to_string();
        let cursor = rename_cursor(&value, Some("before_ext"));
        let id = self.ask_id();
        self.ask(sid, id, Then::SaveName, |id| {
            Ask::input(id, "Save as:", value, cursor, "top", false)
        });
    }

    fn spec(&self, sid: &str) -> Option<PickSpec> {
        self.sessions.get(sid).and_then(|s| s.pick.clone())
    }

    /// `open` in a pick.
    pub(super) fn pick_open(&mut self, sid: &str) {
        let Some(spec) = self.spec(sid) else { return };
        let t = self.tab_mut(sid).unwrap();
        t.commit_visual();
        let hovered = t.hovered().cloned();
        let hovered_path = t.hovered_path();
        let selected: Vec<PathBuf> = t.selected.iter().cloned().collect();
        if selected.is_empty() {
            match (&hovered, hovered_path) {
                (Some(e), _) if e.dir => self.nav(sid, "enter", &Cmd::default()),
                (Some(_), Some(p)) => match spec.kind {
                    PickKind::Open if !spec.directory => self.end_pick(sid, vec![p]),
                    PickKind::Save => {
                        let id = self.ask_id();
                        let paths = vec![p.clone()];
                        self.ask(sid, id, Then::SaveOver { paths }, |id| overwrite(id, &p));
                    }
                    _ => {}
                },
                _ => {}
            }
            return;
        }
        self.choose(sid, &spec, selected);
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
            let n = spec.filters.len();
            let s = self.sessions.get_mut(sid).unwrap();
            if n > 0 {
                let cur = s.filter.unwrap_or(0) as i64;
                let step = match c.arg(0) {
                    Some("prev") => -1,
                    Some(x) => x.parse().unwrap_or(1),
                    None => 1,
                };
                s.filter = Some((cur + step).rem_euclid(n as i64) as usize);
                self.refresh_session(sid);
            }
            return;
        }
        let cwd = self.tab(sid).unwrap().cwd.clone();
        match spec.kind {
            PickKind::Save => self.ask_save_name(sid, &spec.name.clone()),
            PickKind::SaveFiles => {
                let paths: Vec<PathBuf> = spec.files.iter().map(|f| cwd.join(f)).collect();
                let there: Vec<&PathBuf> = paths.iter().filter(|p| p.exists()).collect();
                if let Some(first) = there.first().map(|p| (*p).clone()) {
                    let id = self.ask_id();
                    self.ask(sid, id, Then::SaveOver { paths }, |id| {
                        overwrite(id, &first)
                    });
                } else {
                    self.end_pick(sid, paths);
                }
            }
            PickKind::Open => {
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
        }
    }

    /// The save field's answer.
    pub(super) fn save_named(&mut self, sid: &str, value: &str) {
        let v = value.trim();
        let Some(spec) = self.spec(sid) else { return };
        if v.is_empty() {
            return;
        }
        let cwd = self.tab(sid).unwrap().cwd.clone();
        let path = crate::fs::normalize(&cwd.join(v));
        if path.is_dir() {
            self.cd(sid, &path);
            self.ask_save_name(sid, &spec.name);
        } else if path.symlink_metadata().is_ok() {
            let id = self.ask_id();
            let paths = vec![path.clone()];
            self.ask(sid, id, Then::SaveOver { paths }, |id| overwrite(id, &path));
        } else {
            self.end_pick(sid, vec![path]);
        }
    }

    /// The pick is over: `paths` (empty: cancelled) go to the asker once.
    pub fn end_pick(&mut self, sid: &str, paths: Vec<PathBuf>) {
        let Some(s) = self.sessions.remove(sid) else {
            return;
        };
        if s.pick.is_none() {
            self.sessions.insert(sid.to_string(), s);
            return;
        }
        self.last_pick_dir = Some(s.tab().cwd.clone());
        self.pending.retain(|_, (owner, _)| owner != sid);
        let cancelled = paths.is_empty();
        self.out.picked.push((
            sid.to_string(),
            PickResult {
                paths: paths
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
                filter: s.filter,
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
            .or_else(|| self.last_pick_dir.clone().filter(|p| p.is_dir()))
            .unwrap_or_else(|| self.home.clone());
        self.open_session(&id, &dir, Some(spec));
        id
    }
}
