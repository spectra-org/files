//! The selection and visual mode.

use super::*;

impl Manager {
    pub(in crate::manager) fn select(&mut self, sid: &str, name: &str, c: &Cmd) {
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
                    // A pick with nothing left to escape: cancelled.
                    self.end_pick(sid, Vec::new());
                }
            }
        }
    }
}
