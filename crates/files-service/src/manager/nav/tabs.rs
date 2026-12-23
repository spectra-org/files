//! Tabs: open, close, switch.

use super::*;

impl Manager {
    pub(in crate::manager) fn tabs(&mut self, sid: &str, name: &str, c: &Cmd) {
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
}
