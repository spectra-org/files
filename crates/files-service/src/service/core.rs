//! The service's state behind the socket: the manager, the task queue and
//! the clients. Sync: every input (`In`) is handled whole, then what changed
//! goes out to the clients of the sessions it touched. Hosts only ever get
//! `info` (counts); a pick's paths only go to the client that started it.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use spectra_files_core::Config;
use spectra_files_core::protocol::{ClientMsg, MAIN, ServerMsg, line};
use spectra_rt::sync::mpsc::UnboundedSender;

use crate::keymap;
use crate::manager::Manager;
use crate::open::Spawner;
use crate::tasks::Tasks;
use crate::watch::Watch;

mod flush;
mod history;
mod mounts;
mod nc_client;
mod nextcloud;
mod notes;
mod picks;
mod publish;
mod runs;

pub use mounts::PlacesIo;
pub use nextcloud::{NcIo, accounts_file, socket as nextcloud_socket};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Window,
    Cli,
    Host,
}

pub enum In {
    Connected {
        cid: u64,
        tx: UnboundedSender<String>,
    },
    Line {
        cid: u64,
        msg: ClientMsg,
    },
    Gone {
        cid: u64,
    },
    TaskDone {
        id: u64,
        r: Result<(), String>,
    },
    Changed(PathBuf),
    Config(Box<Config>),
    /// What the share watch sees (`share`).
    Share(crate::share::Seen),
    /// A preview job finished.
    Preview(
        crate::preview::Key,
        Box<spectra_files_core::protocol::Preview>,
    ),
    /// The `Mounts` port (devices, a mount's asks and end).
    Mount(crate::places::MountEvent),
    /// A server's user and group names (None: none to be had).
    Names {
        root: PathBuf,
        names: Option<crate::places::owners::Names>,
    },
    /// A kept password looked up in the keyring for a mount's ask.
    Keyring {
        op: u64,
        ask: crate::places::PasswordAsk,
        found: Option<String>,
    },
    /// Keeping a password in the keyring failed (said in the main window).
    Kept(String),
    /// The Nextcloud sync service's link (174).
    Nc(crate::nextcloud::Event),
    /// The official Nextcloud desktop client's link (179).
    NcClient(crate::nextcloud::client::Event),
    /// The shared Nextcloud account's user and app password for a mount's
    /// ask (`None`: none here).
    NcSecret {
        op: u64,
        ask: crate::places::PasswordAsk,
        found: Option<(String, crate::places::Secret)>,
    },
    /// A search or fuzzy list has output to drain.
    Wake,
    Tick,
}

/// What a client was sent last, so only changes go out.
#[derive(Default)]
struct Sent {
    view: String,
    rows: (String, u64, usize, u64),
    parent: (String, u64),
    preview: (String, u64),
}

struct Client {
    role: Option<Role>,
    session: String,
    tx: UnboundedSender<String>,
    sent: Sent,
    /// The last command sequence number it sent (its views' `ack`).
    seq: u64,
}

pub struct Core {
    pub m: Manager,
    pub tasks: Tasks,
    clients: HashMap<u64, Client>,
    spawner: Arc<dyn Spawner>,
    watch: Box<dyn Watch>,
    previews: super::previews::Previews,
    /// Which client started a pick.
    owners: HashMap<String, u64>,
    /// Bumped whenever a folder changed (parent rows and previews again).
    epoch: u64,
    changed: BTreeSet<PathBuf>,
    tasks_moved: bool,
    /// A host said a screen is shared; None: no host said anything.
    host_sharing: Option<bool>,
    seen: crate::share::Seen,
    /// The service is asked to stop.
    pub quit: bool,
    /// Another build took over: the socket goes, the tasks finish (`Retire`).
    pub retire: bool,
    io: PlacesIo,
    /// Desktop notifications (none in tests unless given).
    pub notifier: Option<Arc<dyn crate::notify::Notifier>>,
    /// Window clients shown and focused.
    focused: std::collections::HashSet<u64>,
    /// Tasks whose end the manager waits for (a bulk edit's editor): its token.
    edits: HashMap<u64, u64>,
    /// Searches and fuzzy lists running.
    runs: runs::Runs,
    /// The Nextcloud sync service (174).
    nc: NcIo,
}

fn role_of(client: &str, role: &str) -> Role {
    match (role, client) {
        ("host", _) | ("", "spectra") => Role::Host,
        ("cli", _) | ("", "cli" | "portal") => Role::Cli,
        _ => Role::Window,
    }
}

impl Core {
    pub fn new(
        m: Manager,
        tasks: Tasks,
        spawner: Arc<dyn Spawner>,
        watch: Box<dyn Watch>,
        previews: super::previews::Previews,
    ) -> Core {
        Core {
            m,
            tasks,
            clients: HashMap::new(),
            spawner,
            watch,
            previews,
            owners: HashMap::new(),
            epoch: 0,
            changed: BTreeSet::new(),
            tasks_moved: false,
            host_sharing: None,
            seen: Default::default(),
            quit: false,
            retire: false,
            io: PlacesIo::none(),
            notifier: None,
            focused: Default::default(),
            edits: HashMap::new(),
            runs: Default::default(),
            nc: NcIo::none(),
        }
    }

    pub fn clients(&self) -> usize {
        self.clients.len()
    }

    fn send(&self, cid: u64, m: &ServerMsg) {
        if let Some(c) = self.clients.get(&cid) {
            let _ = c.tx.send(line(m));
        }
    }

    /// Every window or CLI client of a session.
    fn of(&self, sid: &str) -> Vec<u64> {
        self.clients
            .iter()
            .filter(|(_, c)| c.role.is_some_and(|r| r != Role::Host) && c.session == sid)
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn handle(&mut self, input: In) {
        match input {
            In::Connected { cid, tx } => {
                self.clients.insert(
                    cid,
                    Client {
                        role: None,
                        session: MAIN.into(),
                        tx,
                        sent: Sent::default(),
                        seq: 0,
                    },
                );
            }
            In::Gone { cid } => {
                self.focused.remove(&cid);
                self.gone(cid)
            }
            In::Line { cid, msg } => self.line(cid, msg),
            In::TaskDone { id, r } => {
                let token = self.edits.remove(&id);
                let error = r.as_ref().err().cloned();
                if let Some(t) = token
                    && !self.m.journal.is_busy(t)
                {
                    self.m.edit_done(t, r.is_ok());
                }
                if let Some(end) = self.tasks.finish(id, r) {
                    self.task_note(&end.info, end.took);
                    self.m.task_ended(token, end, error);
                }
                self.tasks_moved = true;
                let dirs: Vec<PathBuf> = self
                    .m
                    .sessions
                    .values()
                    .map(|s| s.tab().cwd.clone())
                    .collect();
                self.changed.extend(dirs);
            }
            In::Changed(dir) => {
                self.changed.insert(dir);
            }
            In::Config(cfg) => {
                self.tasks.set_workers(cfg.tasks.file_workers as usize);
                self.previews.remote_max = cfg.remote.preview_max;
                crate::fs::icons::set_overrides(&cfg.icons, &self.m.home);
                self.m.folders = Default::default();
                self.m.cfg = *cfg;
                self.epoch += 1;
                let ids: Vec<String> = self.m.sessions.keys().cloned().collect();
                for id in ids {
                    self.m.refresh_session(&id);
                }
                let km = ServerMsg::Keymap {
                    layers: keymap::merged(&self.m.cfg.keymap),
                };
                for cid in self.window_clients() {
                    self.send(cid, &km);
                }
            }
            In::Preview(key, p) => {
                self.previews.done(key, *p);
                self.m.out.dirty.extend(self.m.sessions.keys().cloned());
            }
            In::Share(seen) => {
                self.seen = seen;
                self.share_changed();
            }
            In::Mount(ev) => self.mount_event(ev),
            In::Names { root, names } => {
                self.epoch += 1;
                self.m.names_came(root, names);
            }
            In::Keyring { op, ask, found } => self.keyring_answer(op, ask, found),
            In::Kept(text) => self.m.notice(MAIN, "error", text),
            In::Nc(ev) => self.nc_event(ev),
            In::NcClient(ev) => self.ncc_event(ev),
            In::NcSecret { op, ask, found } => self.nc_secret(op, ask, found),
            In::Wake => {}
            In::Tick => {
                self.places_tick();
                let changed = std::mem::take(&mut self.changed);
                if !changed.is_empty() {
                    self.epoch += 1;
                    for d in changed {
                        self.m.changed(&d);
                    }
                }
                self.tasks_moved |= self.tasks.tick();
                for (id, title, body) in self.tasks.prompts() {
                    let token = self.edits.get(&id).copied();
                    self.m.task_prompt(token, id, &title, &body);
                }
            }
        }
        self.drain_runs();
        self.flush();
    }

    /// Either source saying "shared" hides previews.
    fn share_changed(&mut self) {
        self.m.sharing = self.host_sharing == Some(true) || self.seen.on;
        self.m.share_known = self.host_sharing.is_some() || self.seen.known;
        // Previews go out again: hidden now, or back where the cursor is.
        self.epoch += 1;
        self.m.out.dirty.extend(self.m.sessions.keys().cloned());
    }

    fn window_clients(&self) -> Vec<u64> {
        self.clients
            .iter()
            .filter(|(_, c)| c.role == Some(Role::Window))
            .map(|(id, _)| *id)
            .collect()
    }

    fn line(&mut self, cid: u64, msg: ClientMsg) {
        let sid = self
            .clients
            .get(&cid)
            .map(|c| c.session.clone())
            .unwrap_or_default();
        if msg == ClientMsg::Retire {
            self.retire = true;
            let tasks = self.tasks.running();
            eprintln!("files: another build takes over; {tasks} running task(s) finish here first");
            let all: Vec<u64> = self.clients.keys().copied().collect();
            for cid in all {
                self.send(cid, &ServerMsg::Bye);
            }
            return;
        }
        match msg {
            ClientMsg::Hello {
                client,
                role,
                session,
            } => {
                let session = session
                    .or_else(|| client.strip_prefix("pick:").map(str::to_string))
                    .unwrap_or_else(|| MAIN.into());
                let r = role_of(&client, &role);
                let Some(c) = self.clients.get_mut(&cid) else {
                    return;
                };
                c.role = Some(r);
                c.session = session.clone();
                c.sent = Sent::default();
                if r == Role::Host {
                    let info = self.info();
                    self.send(cid, &ServerMsg::Info(info));
                    return;
                }
                if !self.m.sessions.contains_key(&session) {
                    self.send(cid, &ServerMsg::Close);
                    return;
                }
                self.send(
                    cid,
                    &ServerMsg::Keymap {
                        layers: keymap::merged(&self.m.cfg.keymap),
                    },
                );
                self.send(
                    cid,
                    &ServerMsg::Tasks {
                        list: self.tasks.infos(),
                    },
                );
                // A Nextcloud overlay opened before the window came
                // (`spectra-files open` on a conflict).
                if let Some(p) = self.m.nc_panels.get(&session) {
                    self.send(cid, &ServerMsg::Nextcloud(Box::new(p.panel.clone())));
                }
                self.m.out.dirty.insert(session);
            }
            _ if self
                .clients
                .get(&cid)
                .is_none_or(|c| c.role.is_none_or(|r| r == Role::Host)) =>
            {
                if let ClientMsg::Host { sharing } = msg {
                    self.host_sharing = Some(sharing);
                    self.share_changed();
                }
            }
            ClientMsg::Host { .. } => {}
            ClientMsg::Run { seq, run } => {
                for r in &run {
                    if r.trim() == "tasks:show" || r.trim() == "help" {
                        continue;
                    }
                    self.m.run(&sid, r);
                }
                if let Some(c) = self.clients.get_mut(&cid) {
                    c.seq = c.seq.max(seq);
                }
                self.m.out.dirty.insert(sid);
            }
            ClientMsg::Viewport { rows } => {
                if let Some(s) = self.m.sessions.get_mut(&sid) {
                    s.viewport = rows.max(1);
                }
            }
            ClientMsg::Answer {
                id,
                ok,
                value,
                choice,
            } => self.m.answer_with(id, ok, &value, choice),
            ClientMsg::Typing { id, value } => self.m.typing(id, &value),
            ClientMsg::Complete { id, value } => self.m.complete(id, &value),
            ClientMsg::PickStart { spec } => self.pick_start(cid, spec),
            ClientMsg::PickCancel { session } => {
                if self.owners.get(&session) == Some(&cid) {
                    self.m.end_pick(&session, Vec::new());
                }
            }
            ClientMsg::Gone => {
                if sid != MAIN {
                    self.m.end_pick(&sid, Vec::new());
                }
            }
            ClientMsg::Focus { shown, focused } => {
                if shown && focused {
                    self.focused.insert(cid);
                } else {
                    self.focused.remove(&cid);
                }
            }
            ClientMsg::Quit => self.quit = true,
            ClientMsg::Retire => {}
        }
    }
}
