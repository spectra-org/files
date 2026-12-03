//! Hiding and pinning in Places (Files' state, `places::state`): `d` hides
//! or shows a row again (Places has no files to delete), `x` forgets a
//! recent server (history, not a cut), `b` pins or unpins a server, or a
//! folder outside Places. `[places] servers` are pins of the config:
//! locked, only the config changes them.
//!
//! Writing the config from here (pins or hides as `[places]` keys) is not
//! done on purpose (declarative config, 155 Open); `Marks` is the one place
//! such a writer would hook in.

use super::{Manager, is_places, key};

impl Manager {
    /// `d` / `D` in Places.
    pub(crate) fn place_hide(&mut self, sid: &str) {
        let Some(p) = self.hovered_place(sid) else {
            return;
        };
        if p.kind == "connect" {
            return;
        }
        if p.locked {
            self.notice(sid, "warn", format!("{} is in your config", p.name));
            return;
        }
        let hidden = self.marks.toggle_hidden(&key(&p));
        let showing = self.tab(sid).is_some_and(|t| t.show_hidden);
        let text = match (hidden, showing) {
            (true, false) => format!("{} hidden · . shows hidden places", p.name),
            (true, true) => format!("{} hidden", p.name),
            (false, _) => format!("{} shown again", p.name),
        };
        self.notice(sid, "info", text);
        self.out.marks = true;
        self.refresh_places();
    }

    /// `x` in Places: a recent server leaves the history, every spelling of
    /// it, and its hidden mark (connected again, it comes back as new).
    pub(crate) fn place_forget(&mut self, sid: &str) {
        let Some(p) = self.hovered_place(sid) else {
            return;
        };
        if p.kind != "recent" {
            self.notice(sid, "warn", "x forgets a recent server; d hides any row");
            return;
        }
        crate::places::recent::forget(&mut self.recent, &p.uri);
        self.out.recent = true;
        if self.marks.unhide(&p.uri) {
            self.out.marks = true;
        }
        self.notice(sid, "info", format!("{} removed from recent", p.name));
        self.refresh_places();
    }

    /// `b`: in Places the hovered server (or pinned folder); elsewhere the
    /// hovered folder, else this one.
    pub(crate) fn pin(&mut self, sid: &str) {
        let Some(t) = self.tab(sid) else { return };
        let (k, name) = if is_places(&t.cwd) {
            let Some(p) = self.hovered_place(sid) else {
                return;
            };
            if p.locked {
                self.notice(sid, "warn", format!("{} is pinned in your config", p.name));
                return;
            }
            let k = if !p.uri.is_empty() {
                p.uri.clone()
            } else if p.kind == "bookmark" && p.pinned {
                p.path.clone()
            } else {
                self.notice(sid, "warn", "b pins a server here (or a folder elsewhere)");
                return;
            };
            (k, p.name.clone())
        } else {
            let dir = match t.hovered().filter(|e| e.dir) {
                Some(e) => t.cwd.join(&e.name),
                None => t.cwd.clone(),
            };
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "/".into());
            (dir.to_string_lossy().into_owned(), name)
        };
        let on = self.marks.toggle_pin(&k);
        let verb = if on { "pinned to Places" } else { "unpinned" };
        self.notice(sid, "info", format!("{name} {verb}"));
        self.out.marks = true;
        self.refresh_places();
    }

    /// A `g n` suggestion is not offered when hidden.
    pub(crate) fn suggestion_hidden(&self, uri: &str) -> bool {
        self.marks.is_hidden(uri)
            || (!uri.contains("://") && self.marks.is_hidden(&format!("sftp://{uri}/")))
    }
}
