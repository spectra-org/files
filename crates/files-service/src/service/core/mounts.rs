//! The core's side of places and servers (155): the `Mounts` port's events
//! into the manager, a kept password tried before the window asks
//! (`auth`), the recent servers saved, remote folders polled and lost
//! servers connected again on the tick.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use spectra_rt::sync::mpsc::UnboundedSender;
use spectra_secret::SecretStore;

use super::{Core, In};
use crate::places::owners::{Lookup, NoLookup, SshLookup};
use crate::places::{MountCmd, MountEvent, Mounts, PasswordAsk, recent};
use crate::service::auth::{Auth, Saved};

/// How often the capacities in Places are read again while it is shown.
const CAPACITY: Duration = Duration::from_secs(30);

pub struct PlacesIo {
    pub mounts: Box<dyn Mounts>,
    pub auth: Auth,
    pub tx: Option<UnboundedSender<In>>,
    /// Files' state dir (the recent servers).
    pub state: Option<PathBuf>,
    pub last_poll: Instant,
    pub last_capacity: Instant,
    /// A server's names (`places::owners`).
    pub lookup: Arc<dyn Lookup>,
}

impl PlacesIo {
    pub fn none() -> PlacesIo {
        PlacesIo {
            mounts: Box::new(crate::places::FakeMounts::default()),
            auth: Auth::default(),
            tx: None,
            state: None,
            last_poll: Instant::now(),
            last_capacity: Instant::now(),
            lookup: Arc::new(NoLookup),
        }
    }
}

impl Core {
    /// The port, the keyring, the loop's sender and the state dir.
    pub fn with_places(
        mut self,
        mounts: Box<dyn Mounts>,
        store: Option<Arc<dyn SecretStore>>,
        tx: UnboundedSender<In>,
        state: Option<PathBuf>,
    ) -> Core {
        self.m.mounts_available = mounts.available();
        self.previews.remote_max = self.m.cfg.remote.preview_max;
        if let Some(s) = &state {
            self.m.recent = recent::load(s);
            self.m.marks = crate::places::state::load(s);
            self.m.shell_history = super::history::load(s);
            if self.m.cfg.picker.remember != spectra_files_core::config::PickRemember::Off {
                self.m.picks = crate::manager::pick::load_dirs(s);
            }
            if self.m.cfg.sort.remember == spectra_files_core::config::Remember::State {
                self.m.sorts = crate::manager::sorting::kept::load(s);
                self.m.sorts_loaded();
            }
        }
        self.io = PlacesIo {
            mounts,
            auth: Auth::new(store),
            tx: Some(tx),
            state,
            last_poll: Instant::now(),
            last_capacity: Instant::now(),
            lookup: Arc::new(SshLookup::default()),
        };
        self
    }

    /// Another way to a server's names (tests).
    pub fn with_lookup(mut self, lookup: Arc<dyn Lookup>) -> Core {
        self.io.lookup = lookup;
        self
    }

    /// The owners of files on servers: folders listed by the backend, a
    /// server's names looked up off the loop (inline without one: tests).
    pub(super) fn owners_io(&mut self) {
        let out = self.m.owners_out();
        for c in out.mounts {
            self.io.mounts.send(c);
        }
        for (root, server) in out.lookups {
            let lookup = self.io.lookup.clone();
            match self.io.tx.clone() {
                Some(tx) => {
                    std::thread::spawn(move || {
                        let names = lookup.names(&server).ok();
                        let _ = tx.send(In::Names { root, names });
                    });
                }
                None => self.m.names_came(root, lookup.names(&server).ok()),
            }
        }
    }

    /// Passwords kept until logout keep the service running.
    pub fn holds_passwords(&self) -> bool {
        self.io.auth.holds_session()
    }

    pub(super) fn mount_event(&mut self, ev: MountEvent) {
        match ev {
            MountEvent::AskPassword { op, ask } => self.ask_password(op, ask),
            MountEvent::Done { op, result } => {
                let key = self.m.op_key(op);
                if let Some((key, saved)) = self.io.auth.done(op, result.is_ok(), key.as_deref()) {
                    self.keep_forever(key, saved);
                }
                self.epoch += 1;
                self.m.mount_event(MountEvent::Done { op, result });
            }
            ev @ (MountEvent::Devices(_) | MountEvent::Owners { .. }) => {
                self.epoch += 1;
                self.m.mount_event(ev);
            }
            ev => self.m.mount_event(ev),
        }
    }

    /// A kept password first (once per operation), else the window asks.
    fn ask_password(&mut self, op: u64, ask: PasswordAsk) {
        if self.nc_password(op, &ask) {
            return;
        }
        if let Some(key) = self.m.op_key(op)
            && self.io.auth.first_try(op)
        {
            if let Some(s) = self.io.auth.session(&key) {
                let reply = s.reply(&ask);
                self.io.mounts.send(MountCmd::Reply { op, reply });
                return;
            }
            if let (Some(store), Some(tx)) = (self.io.auth.store.clone(), self.io.tx.clone()) {
                spectra_rt::spawn(async move {
                    // Never prompts: a locked keyring is "not found".
                    let found = store.get(&key).await.ok().flatten();
                    let _ = tx.send(In::Keyring { op, ask, found });
                });
                return;
            }
        }
        self.m.ask_password(op, ask);
    }

    pub(super) fn keyring_answer(&mut self, op: u64, ask: PasswordAsk, found: Option<String>) {
        match found.and_then(|j| serde_json::from_str::<Saved>(&j).ok()) {
            Some(s) => {
                let reply = s.reply(&ask);
                self.io.mounts.send(MountCmd::Reply { op, reply });
            }
            None => self.m.ask_password(op, ask),
        }
    }

    /// "Remember forever": the keyring (the unlock prompt may show: this
    /// is a new sign-in).
    fn keep_forever(&mut self, key: String, saved: Saved) {
        let (Some(store), Some(tx)) = (self.io.auth.store.clone(), self.io.tx.clone()) else {
            return;
        };
        let Ok(json) = serde_json::to_string(&saved) else {
            return;
        };
        spectra_rt::spawn(async move {
            if let Err(e) = spectra_secret::store_new(&*store, &key, &json).await {
                let _ = tx.send(In::Kept(format!("The password was not kept: {e}")));
            }
        });
    }

    /// From a drained `Out`: commands to the port, passwords to keep,
    /// the recent servers to disk.
    pub(super) fn places_out(
        &mut self,
        cmds: Vec<MountCmd>,
        remember: Vec<crate::manager::mounts::Remember>,
        recent: bool,
        marks: bool,
    ) {
        for c in cmds {
            self.io.mounts.send(c);
        }
        for r in remember {
            self.io.auth.remember(r);
        }
        if recent
            && let Some(s) = &self.io.state
            && let Err(e) = recent::save(s, &self.m.recent)
        {
            eprintln!("files: recent servers: {e}");
        }
        if marks
            && let Some(s) = &self.io.state
            && let Err(e) = crate::places::state::save(s, &self.m.marks)
        {
            eprintln!("files: pins and hidden places: {e}");
        }
    }

    /// On the tick: reconnects that are due, remote folders read again,
    /// capacities while Places is shown.
    pub(super) fn places_tick(&mut self) {
        let now = Instant::now();
        self.m.busy = self.tasks.running();
        self.m.tick(now);
        let every = Duration::from_secs(u64::from(self.m.cfg.remote.poll_secs.max(1)));
        if now.duration_since(self.io.last_poll) >= every {
            self.io.last_poll = now;
            self.changed.extend(self.m.remote_dirs());
        }
        let in_places = self
            .m
            .sessions
            .values()
            .any(|s| crate::manager::places::is_places(&s.tab().cwd));
        if in_places && now.duration_since(self.io.last_capacity) >= CAPACITY {
            self.io.last_capacity = now;
            self.io.mounts.send(MountCmd::Refresh);
        }
    }
}
