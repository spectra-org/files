//! After every input: what changed goes out (asks, notices, notifications,
//! tasks, views), and the folders on screen are watched.

use std::collections::BTreeSet;
use std::path::PathBuf;

use spectra_files_core::protocol::ServerMsg;

use super::{Core, Role};

impl Core {
    /// Sends what changed.
    pub(super) fn flush(&mut self) {
        let out = self.m.out.take();
        if let Some((sid, paths, cut)) = &out.clip_set
            && let Some(c) = &self.clipboard
            && let Err(e) = c.write(crate::clipboard::offer(paths, *cut))
        {
            self.m
                .notice(sid, "warn", format!("Can't copy to the clipboard: {e}"));
        }
        for (sid, text) in &out.clipboard {
            for c in self.of(sid) {
                self.send(c, &ServerMsg::Clipboard { text: text.clone() });
            }
        }
        for sid in &out.places {
            let rows = self.m.places_rows();
            let msg = ServerMsg::Rows {
                which: "places".into(),
                rows: spectra_files_core::model::Rows {
                    path: crate::manager::places::PLACES.into(),
                    count: rows.len(),
                    rows,
                    ..Default::default()
                },
            };
            for c in self.of(sid) {
                self.send(c, &msg);
            }
        }
        for sid in &out.settings {
            let page = crate::settings::page(&self.m.cfg, &self.m.source);
            for c in self.of(sid) {
                self.send(c, &ServerMsg::Settings(Box::new(page.clone())));
            }
        }
        self.places_out(out.mounts, out.remember, out.recent, out.marks);
        self.send_notes(out.notes);
        self.runs_out(out.runs, out.stop_runs, out.ask_more, out.zoxide);
        self.nc_out(out.nc_panels, out.urls);
        for (sid, id) in out.ask_done {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::AskDone { id });
            }
        }
        for (sid, n) in out.notices {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::Notice(n.clone()));
            }
        }
        for s in &out.spawns {
            if let Err(e) = self.spawner.open(s) {
                eprintln!(
                    "files: could not start {}: {e}",
                    s.argv.first().cloned().unwrap_or_default()
                );
            }
        }
        for (sid, spot) in &out.spots {
            for c in self.of(sid) {
                self.send(c, &ServerMsg::Spot(Box::new(spot.clone())));
            }
        }
        if out.history {
            self.save_history();
        }
        if out.sorts
            && self.m.cfg.sort.remember == spectra_files_core::config::Remember::State
            && let Some(s) = &self.io.state
            && let Err(e) = crate::manager::sorting::kept::save(s, &self.m.sorts)
        {
            eprintln!("files: kept sorts: {e}");
        }
        if out.picks
            && let Some(s) = &self.io.state
            && let Err(e) = crate::manager::pick::save_dirs(s, &self.m.picks)
        {
            eprintln!("files: picker folders: {e}");
        }
        for job in out.jobs {
            let token = job.token();
            let id = self.tasks.push(job);
            if let Some(t) = token {
                self.edits.insert(id, t);
            }
            self.tasks_moved = true;
        }
        for (id, answer) in out.replies {
            self.tasks.reply(id, answer);
        }
        for id in out.cancel_tasks {
            self.tasks_moved |= self.tasks.cancel(id);
        }
        let mut dirty = out.dirty;
        if self.tasks_moved {
            self.tasks_moved = false;
            let list = self.tasks.infos();
            for c in self.window_clients() {
                self.send(c, &ServerMsg::Tasks { list: list.clone() });
            }
            let info = self.info();
            let hosts: Vec<u64> = self
                .clients
                .iter()
                .filter(|(_, c)| c.role == Some(Role::Host))
                .map(|(i, _)| *i)
                .collect();
            for h in hosts {
                self.send(h, &ServerMsg::Info(info.clone()));
            }
            dirty.extend(self.m.sessions.keys().cloned());
        }
        for sid in &dirty {
            self.publish(sid);
        }
        for (sid, ask) in out.asks {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::Ask(ask.clone()));
            }
        }
        for (sid, result) in out.picked {
            if let Some(owner) = self.owners.remove(&sid) {
                self.send(
                    owner,
                    &ServerMsg::Picked {
                        session: sid.clone(),
                        result,
                    },
                );
            }
        }
        for sid in out.close {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::Close);
            }
        }
        self.rewatch();
        let hovered: Vec<PathBuf> = self
            .m
            .sessions
            .values()
            .filter_map(|s| s.tab().hovered_path())
            .collect();
        // During a share no preview job runs at all.
        let hovered = if self.previews_hidden() {
            Vec::new()
        } else {
            hovered
        };
        self.previews.keep(&hovered);
    }

    /// A screen is shared and `[modes] sharing` hides previews.
    pub(super) fn previews_hidden(&self) -> bool {
        self.m.sharing && self.m.cfg.modes.sharing == spectra_files_core::config::Sharing::Hide
    }

    /// Watch what any session shows.
    fn rewatch(&mut self) {
        let mut dirs = BTreeSet::new();
        for s in self.m.sessions.values() {
            let t = s.tab();
            if crate::manager::trash::is_trash(&t.cwd) {
                for d in self.m.trash_dirs() {
                    dirs.insert(d.join("files"));
                }
                continue;
            }
            if crate::manager::places::is_places(&t.cwd) {
                if let Some(p) = t
                    .hovered()
                    .and_then(|e| e.place.as_ref())
                    .filter(|p| !p.path.is_empty())
                {
                    dirs.insert(PathBuf::from(&p.path));
                }
                continue;
            }
            dirs.insert(t.cwd.clone());
            if let Some(p) = t.cwd.parent() {
                dirs.insert(p.to_path_buf());
            }
            if let Some(h) = t.hovered().filter(|e| e.dir) {
                dirs.insert(t.cwd.join(&h.name));
            }
        }
        let keep: Vec<PathBuf> = dirs.iter().cloned().collect();
        self.m.folders.retain(&keep);
        self.m.owners_retain();
        self.owners_io();
        self.watch.set(dirs);
    }
}
