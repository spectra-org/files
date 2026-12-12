//! What the `Mounts` port says: the device list (a server lost under a
//! tab, a drive gone), an operation's end, and the reconnects due.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use spectra_files_core::uri::Uri;

use super::{Offline, OpKind};
use crate::manager::Manager;
use crate::manager::places::{PLACES, is_places};
use crate::notify::{Note, NoteKind};
use crate::places::{Device, MountEvent, recent};

impl Manager {
    /// Everything the port says that is not a password.
    pub fn mount_event(&mut self, ev: MountEvent) {
        match ev {
            MountEvent::Devices(mut list) => {
                list.retain(|d| self.roots.device_allowed(d));
                self.devices_now(list)
            }
            MountEvent::AskPassword { op, ask } => self.ask_password(op, ask),
            MountEvent::AskQuestion {
                op,
                message,
                choices,
            } => self.ask_question(op, &message, choices),
            MountEvent::Aborted { op } => self.drop_ask(op),
            MountEvent::Done { op, result } => self.op_done(op, result),
            MountEvent::Owners { dir, owners } => self.owners_came(dir, owners),
            MountEvent::Phones(list) => self.phones_now(list),
        }
    }

    fn drop_ask(&mut self, op: u64) {
        if let Some(id) = self.ask_ops.remove(&op)
            && let Some((sid, _)) = self.pending.remove(&id)
        {
            self.out.ask_done.push((sid, id));
        }
    }

    fn op_done(&mut self, op: u64, result: Result<Option<PathBuf>, String>) {
        self.drop_ask(op);
        let Some(o) = self.ops.remove(&op) else {
            return;
        };
        let sid = o.sid.clone();
        match (&o.kind, result) {
            (OpKind::Connect { uri, again }, Ok(path)) => {
                if !again {
                    recent::push(&mut self.recent, uri);
                    self.out.recent = true;
                }
                if let Some(root) = path.as_deref().and_then(|p| self.remote_root(p)) {
                    self.offline.remove(&root);
                }
                match path {
                    Some(p) if o.enter && self.sessions.contains_key(&sid) => self.cd(&sid, &p),
                    Some(_) => {}
                    None => self.notice(
                        &sid,
                        "warn",
                        format!(
                            "{} connected, but GVfs' FUSE folder (gvfsd-fuse) is missing",
                            o.name
                        ),
                    ),
                }
            }
            (OpKind::Connect { uri, again: true }, Err(e)) => {
                let max = self.cfg.remote.reconnect_tries;
                let mut gave_up = false;
                for off in self.offline.values_mut().filter(|x| &x.uri == uri) {
                    off.busy = false;
                    off.tries += 1;
                    off.next = Instant::now() + backoff(off.tries);
                    gave_up = off.tries >= max;
                }
                if gave_up {
                    self.note(NoteKind::Failed, &o.name, &e);
                    self.notice(
                        &sid,
                        "error",
                        format!("{}: {e} · gave up, R tries again", o.name),
                    );
                }
                self.out.dirty.extend(self.sessions.keys().cloned());
            }
            (OpKind::Mount(_), Ok(Some(p))) if o.enter && self.sessions.contains_key(&sid) => {
                self.go(&sid, &p, None)
            }
            (OpKind::Unmount(id) | OpKind::Eject(id), Ok(_)) => {
                if id.starts_with("vol:") {
                    self.note(NoteKind::SafeToRemove, &o.name, "");
                }
                let verb = if matches!(o.kind, OpKind::Eject(_)) {
                    "ejected"
                } else {
                    "unmounted"
                };
                self.notice(&sid, "info", format!("{} {verb}", o.name));
            }
            (_, Ok(_)) => {}
            (_, Err(e)) => {
                self.note(NoteKind::Failed, &o.name, &e);
                self.notice(&sid, "error", format!("{}: {e}", o.name));
            }
        }
        self.refresh_places();
    }

    /// Every session showing Places reads it again.
    pub fn refresh_places(&mut self) {
        let ids: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| is_places(&s.tab().cwd))
            .map(|(k, _)| k.clone())
            .collect();
        for id in ids {
            self.refresh_session(&id);
        }
        self.out.dirty.extend(self.sessions.keys().cloned());
    }

    /// The device list changed: Places again; a tab on a server that went
    /// away keeps its listing and the server is connected again; a tab on a
    /// drive that was unmounted goes to Places.
    fn devices_now(&mut self, list: Vec<Device>) {
        let now: BTreeMap<PathBuf, String> = list
            .iter()
            .filter(|d| d.network)
            .filter_map(|d| Some((d.path.clone()?, d.uri.clone())))
            .collect();
        let gone_local: Vec<PathBuf> = self
            .devices
            .iter()
            .filter(|d| !d.network)
            .filter_map(|d| d.path.clone())
            .filter(|p| !list.iter().any(|n| n.path.as_ref() == Some(p)))
            .collect();
        let lost: Vec<(PathBuf, String)> = self
            .known
            .iter()
            .filter(|(p, _)| !now.contains_key(*p))
            .map(|(p, u)| (p.clone(), u.clone()))
            .collect();
        if self.devices_seen {
            let fresh: Vec<String> = list
                .iter()
                // A phone is mounted only when asked for, once per folder: no news.
                // Internal drives (fstab's /mnt/data) are mounted at boot and
                // show up late at every start: only removable ones are news.
                .filter(|d| !d.network && !d.root && d.removable && d.path.is_some())
                .filter(|d| !d.id.starts_with(crate::places::connect::PREFIX))
                .filter(|d| {
                    !self
                        .devices
                        .iter()
                        .any(|o| o.id == d.id && o.path.is_some())
                })
                .map(|d| d.name.clone())
                .collect();
            for name in fresh {
                self.note(NoteKind::Mounted, &name, "");
            }
        }
        self.devices_seen = true;
        self.devices = list;
        for root in now.keys() {
            if let Some(o) = self.offline.remove(root) {
                let host = Uri::parse(&o.uri).map(|u| u.host).unwrap_or_default();
                self.note(NoteKind::ServerBack, &host, "");
                let ids = self.sessions_under(root);
                for id in ids {
                    self.notice(&id, "info", "Connected again");
                    let cwd = self.tab(&id).unwrap().cwd.clone();
                    self.changed(&cwd);
                }
            }
        }
        for (root, uri) in lost {
            let ids = self.sessions_under(&root);
            if self.leaving.contains(&root) || ids.is_empty() {
                for id in ids {
                    self.go(&id, Path::new(PLACES), None);
                }
                continue;
            }
            let host = Uri::parse(&uri).map(|u| u.host).unwrap_or_default();
            self.note(NoteKind::ServerLost, &host, "");
            for id in &ids {
                self.notice(
                    id,
                    "error",
                    format!("{host} stopped answering · connecting again"),
                );
            }
            self.offline.insert(
                root,
                Offline {
                    uri,
                    tries: 0,
                    next: Instant::now() + Duration::from_secs(1),
                    busy: false,
                },
            );
        }
        for root in gone_local {
            for id in self.sessions_under(&root) {
                self.go(&id, Path::new(PLACES), None);
            }
        }
        self.leaving.retain(|p| now.contains_key(p));
        self.known = now;
        self.refresh_places();
    }

    fn sessions_under(&self, root: &Path) -> Vec<String> {
        self.sessions
            .iter()
            .filter(|(_, s)| s.tab().cwd.starts_with(root))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// The GVfs mount folder `p` is in.
    pub fn remote_root(&self, p: &Path) -> Option<PathBuf> {
        [self.env.gvfs.as_deref(), self.env.sudo.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|r| crate::places::remote::mount_of(r, p))
    }

    /// Reconnects that are due.
    pub fn tick(&mut self, now: Instant) {
        let max = self.cfg.remote.reconnect_tries;
        let due: Vec<(PathBuf, String)> = self
            .offline
            .iter()
            .filter(|(_, o)| !o.busy && o.tries < max && o.next <= now)
            .map(|(p, o)| (p.clone(), o.uri.clone()))
            .collect();
        for (root, uri) in due {
            let Some(sid) = self.sessions_under(&root).into_iter().next() else {
                self.offline.remove(&root);
                continue;
            };
            if let Some(o) = self.offline.get_mut(&root) {
                o.busy = true;
            }
            let name = Uri::parse(&uri).map(|u| u.host).unwrap_or_default();
            self.start_op(&sid, OpKind::Connect { uri, again: true }, false, &name);
        }
    }

    /// The remote folders on screen that are read again on the poll.
    pub fn remote_dirs(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for s in self.sessions.values() {
            let t = s.tab();
            if let Some(root) = self.remote_root(&t.cwd)
                && !self.offline.contains_key(&root)
            {
                out.push(t.cwd.clone());
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

fn backoff(tries: u32) -> Duration {
    Duration::from_secs(2u64.saturating_pow(tries.min(6)))
}

impl Manager {
    /// For a desktop notification (the service decides by `[notify]`).
    pub fn note(&mut self, kind: NoteKind, name: &str, detail: &str) {
        self.out.notes.push(Note {
            kind,
            name: name.into(),
            detail: detail.into(),
        });
    }
}
