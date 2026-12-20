//! Mounting from the manager (155): `M` / `U` / `E`, entering a device or
//! server in Places, Connect to server (`g n`), and what comes back from
//! the `Mounts` port: the device list, a mount's questions (a password, a
//! LUKS passphrase, an unknown host key) and its end. A server that goes
//! away under a tab is connected again with back-off (`R`: now).

use std::path::Path;
use std::time::Instant;

use spectra_files_core::config::SshHosts;
use spectra_files_core::model::{Ask, Place, Suggestion};
use spectra_files_core::uri::{self, Uri};

mod asks;
mod events;
mod owners;

pub use asks::wrap;
pub use owners::{OwnerView, Owners, OwnersOut};

use super::places::{PLACES, is_places};
use super::{Manager, Then};
use crate::places::{Device, MountCmd, Secret, ssh};

/// Nautilus' three choices (GTK's mount operation dialog); its default is
/// "until you logout" (`G_PASSWORD_SAVE_FOR_SESSION`, set by Nautilus).
pub const REMEMBER: [&str; 3] = [
    "Forget password immediately",
    "Remember password until you logout",
    "Remember forever",
];
pub const REMEMBER_DEFAULT: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Never,
    Session,
    Forever,
}

/// A password to keep once its mount worked (the service does).
#[derive(Clone, Debug)]
pub struct Remember {
    pub op: u64,
    pub key: String,
    pub keep: Keep,
    pub user: String,
    pub domain: String,
    pub password: Secret,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OpKind {
    Mount(String),
    Unmount(String),
    Eject(String),
    Connect { uri: String, again: bool },
}

#[derive(Clone, Debug)]
pub struct Op {
    pub sid: String,
    pub kind: OpKind,
    /// Go into the mounted place when done.
    pub enter: bool,
    pub name: String,
}

/// A server that went away under a tab.
#[derive(Clone, Debug)]
pub struct Offline {
    pub uri: String,
    pub tries: u32,
    pub next: Instant,
    pub busy: bool,
}

impl Manager {
    fn start_op(&mut self, sid: &str, kind: OpKind, enter: bool, name: &str) -> u64 {
        let op = self.next_op;
        self.next_op += 1;
        if let OpKind::Mount(id) | OpKind::Unmount(id) | OpKind::Eject(id) = &kind
            && self.roots.limited().is_some()
            && !self
                .devices
                .iter()
                .any(|d| d.id == *id && self.roots.device_allowed(d))
        {
            eprintln!(
                "spectra-files: REFUSED {kind:?}: not a device within the allowed roots (SPECTRA_SANDBOX / SPECTRA_FILES_ROOTS)"
            );
            self.notice(sid, "error", "Outside the folders this check may touch");
            return op;
        }
        let cmd = match &kind {
            OpKind::Mount(id) => MountCmd::Mount { op, id: id.clone() },
            OpKind::Unmount(id) => MountCmd::Unmount { op, id: id.clone() },
            OpKind::Eject(id) => MountCmd::Eject { op, id: id.clone() },
            OpKind::Connect { uri, .. } => MountCmd::Connect {
                op,
                uri: uri.clone(),
                sftp_server: self.sftp_server_of(uri),
            },
        };
        self.ops.insert(
            op,
            Op {
                sid: sid.into(),
                kind,
                enter,
                name: name.into(),
            },
        );
        self.out.mounts.push(cmd);
        op
    }

    /// The keyring key of a connect operation (`files:sftp://me@nas`).
    pub fn op_key(&self, op: u64) -> Option<String> {
        match &self.ops.get(&op)?.kind {
            OpKind::Connect { uri, .. } => Uri::parse(uri).map(|u| format!("files:{}", u.server())),
            _ => None,
        }
    }

    /// Enter, `l` or Enter on a row of Places.
    pub(crate) fn place_enter(&mut self, sid: &str, p: &Place, enter: bool) {
        // The trash opens as the trash view (every trash, restore, empty).
        if p.kind == "trash" {
            if enter {
                self.trash_open(sid);
            }
            return;
        }
        if !p.path.is_empty() {
            if enter {
                self.go(sid, Path::new(&p.path), None);
            }
            return;
        }
        match p.kind.as_str() {
            "connect" => self.ask_connect(sid),
            _ if !p.id.is_empty() && p.can_mount => {
                self.start_op(sid, OpKind::Mount(p.id.clone()), enter, &p.name);
            }
            _ if !p.uri.is_empty() => {
                if !self.mounts_available && !Uri::parse(&p.uri).is_some_and(|u| u.is_sudo()) {
                    self.notice(sid, "warn", "Servers need GVfs (GIO)");
                    return;
                }
                let uri = p.uri.clone();
                self.start_op(sid, OpKind::Connect { uri, again: false }, enter, &p.name);
            }
            _ => self.notice(sid, "warn", format!("{} can't be opened", p.name)),
        }
    }

    /// `M`, `U`, `E`, `R`, `g p`, `g n`.
    pub(crate) fn mount_cmd(&mut self, sid: &str, name: &str, c: &super::cmd::Cmd) {
        let cwd = self.tab(sid).unwrap().cwd.clone();
        match name {
            // The header's Places popup (156): the list, a row by its name.
            "places" if c.flag("list") => self.out.places.push(sid.to_string()),
            "places" => match c.arg(0) {
                Some(n) => match self.place_named(n) {
                    Some(p) => self.place_enter(sid, &p, true),
                    None => self.notice(sid, "warn", "No such place"),
                },
                None => self.go(sid, Path::new(PLACES), None),
            },
            "connect" => match c.arg(0) {
                Some(u) => {
                    let u = u.to_string();
                    self.connect_value(sid, &u);
                }
                None => self.ask_connect(sid),
            },
            "mount" => match self.hovered_place(sid) {
                Some(p) if p.mounted => self.notice(sid, "info", format!("{} is mounted", p.name)),
                Some(p) => self.place_enter(sid, &p.clone(), false),
                None => self.notice(sid, "warn", "Mount: hover a device in Places (g p)"),
            },
            "unmount" | "eject" => {
                // A row of the Places popup by its name, else the hovered
                // row, else the device this folder is on.
                let target = match c.arg(0) {
                    Some(n) => self
                        .place_named(n)
                        .and_then(|p| self.devices.iter().find(|d| d.id == p.id).cloned()),
                    None => match self.hovered_place(sid) {
                        Some(p) => self.devices.iter().find(|d| d.id == p.id).cloned(),
                        None if is_places(&cwd) => None,
                        None => self.device_of(&cwd).cloned(),
                    },
                };
                let Some(d) = target else {
                    self.notice(sid, "warn", "Not a drive or server");
                    return;
                };
                let can = if name == "eject" {
                    d.can_eject || d.can_unmount
                } else {
                    d.can_unmount
                };
                if !can {
                    self.notice(sid, "warn", format!("{} can't be {name}ed", d.name));
                    return;
                }
                if self.busy > 0 && !c.flag("force") {
                    let id = self.ask_id();
                    let title = format!(
                        "{} while tasks run?",
                        if name == "eject" { "Eject" } else { "Unmount" }
                    );
                    let then = Then::Unmount {
                        id: d.id.clone(),
                        eject: name == "eject",
                    };
                    let lines = vec![d.name.clone()];
                    self.ask(sid, id, then, |id| Ask::Confirm {
                        id,
                        title,
                        body: "A task may still write to it:".into(),
                        lines,
                        danger: true,
                        icon: "eject".into(),
                        accept: if name == "eject" { "Eject" } else { "Unmount" }.into(),
                        cancel: String::new(),
                    });
                    return;
                }
                self.unmount(sid, &d, name == "eject");
            }
            "sudo" => self.as_root(sid),
            "reconnect" => {
                let Some(root) = self.remote_root(&cwd) else {
                    self.notice(sid, "warn", "Not a folder on a server");
                    return;
                };
                if let Some(o) = self.offline.get_mut(&root) {
                    o.next = Instant::now();
                    o.tries = o
                        .tries
                        .min(self.cfg.remote.reconnect_tries.saturating_sub(1));
                    self.tick(Instant::now());
                } else {
                    self.changed(&cwd);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn unmount(&mut self, sid: &str, d: &Device, eject: bool) {
        if let Some(p) = &d.path {
            self.leaving.push(p.clone());
        }
        let kind = if eject && d.can_eject {
            OpKind::Eject(d.id.clone())
        } else {
            OpKind::Unmount(d.id.clone())
        };
        self.start_op(sid, kind, false, &d.name);
    }

    fn ask_connect(&mut self, sid: &str) {
        let mut suggest: Vec<Suggestion> = Vec::new();
        let mut add = |value: String, kind: &str, note: &str| {
            if !suggest.iter().any(|s| s.value == value) {
                suggest.push(Suggestion {
                    value,
                    kind: kind.into(),
                    note: note.into(),
                });
            }
        };
        for s in &self.cfg.places.servers {
            add(s.uri.clone(), "server", "config");
        }
        for p in self.marks.pins.iter().filter(|p| !p.starts_with('/')) {
            add(p.clone(), "server", "pinned");
        }
        for u in self.recent.iter().filter(|u| !self.suggestion_hidden(u)) {
            add(u.clone(), "recent", "recent");
        }
        if self.cfg.places.ssh_hosts != SshHosts::Off {
            for h in ssh::hosts(&self.env.ssh_config) {
                if !self.suggestion_hidden(&h) {
                    add(h, "ssh", "~/.ssh/config");
                }
            }
        }
        let id = self.ask_id();
        self.ask(sid, id, Then::Connect, |id| {
            let mut a = Ask::input(id, "Connect to server:", String::new(), 0, "top", false);
            if let Ask::Input {
                body, suggest: s, ..
            } = &mut a
            {
                *body = "sftp smb dav(s) ftp, sftp+sudo:// as root, or a ~/.ssh/config host".into();
                *s = suggest;
            }
            a
        });
    }

    /// What `g n` was answered: a URI or a bare host (sftp).
    pub(crate) fn connect_value(&mut self, sid: &str, value: &str) {
        let Some(u) = uri::from_input(value) else {
            if !value.trim().is_empty() {
                self.notice(sid, "error", format!("Not a server location: {value}"));
            }
            return;
        };
        if u.password {
            self.notice(sid, "error", "No password in the location: it is asked for");
            return;
        }
        if !self.mounts_available && !u.is_sudo() {
            self.notice(sid, "warn", "Servers need GVfs (GIO)");
            return;
        }
        let name = if u.is_local_sudo() {
            "This computer".to_string()
        } else {
            u.host.clone()
        };
        self.start_op(
            sid,
            OpKind::Connect {
                uri: u.text(),
                again: false,
            },
            true,
            &name,
        );
    }
}

impl Manager {
    /// Where a folder is as a location: a server's (`sftp://me@nas/srv`),
    /// a root connection's, or this computer's (`None`: a plain path).
    pub(crate) fn location_of(&self, dir: &Path) -> Option<Uri> {
        let root = self.remote_root(dir)?;
        let d = self
            .devices
            .iter()
            .find(|d| d.path.as_ref() == Some(&root))?;
        let mut u = Uri::parse(&d.uri)?;
        let rel = dir.strip_prefix(&root).ok()?;
        let base = u.path.trim_end_matches('/').to_string();
        u.path = format!("{base}/{}", rel.to_string_lossy());
        Some(u)
    }

    /// `g r`: the hovered place, or this folder, again as root (sudo); in a
    /// folder opened as root, back to it without.
    pub(crate) fn as_root(&mut self, sid: &str) {
        let Some(t) = self.tab(sid) else { return };
        let cwd = t.cwd.clone();
        let target = if is_places(&cwd) {
            let Some(p) = self.hovered_place(sid) else {
                return;
            };
            if !p.uri.is_empty() {
                Uri::parse(&p.uri)
            } else if !p.path.is_empty() {
                self.location_of(Path::new(&p.path))
                    .or_else(|| Uri::parse(&format!("sudo://{}", p.path)))
            } else {
                None
            }
        } else {
            self.location_of(&cwd)
                .or_else(|| Uri::parse(&format!("sudo://{}", cwd.display())))
        };
        let Some(u) = target else {
            self.notice(sid, "warn", "g r: hover a server or a folder");
            return;
        };
        if u.is_local_sudo() && !is_places(&cwd) && self.remote_root(&cwd).is_some() {
            // In a local folder opened as root: back to the plain path.
            let p = Path::new(if u.path.is_empty() { "/" } else { &u.path }).to_path_buf();
            self.go(sid, &p, None);
            return;
        }
        let next = if u.is_sudo() && !is_places(&cwd) {
            u.without_sudo()
        } else {
            match u.as_sudo() {
                Some(s) => s,
                None => {
                    let scheme = u.scheme.clone();
                    self.notice(sid, "warn", format!("{scheme}: root needs sftp (ssh)"));
                    return;
                }
            }
        };
        self.connect_value(sid, &next.text());
    }
}

impl Manager {
    /// A root connection's sftp-server from `[places] servers` ("": found
    /// on the server).
    fn sftp_server_of(&self, uri: &str) -> String {
        let Some(server) = Uri::parse(uri).filter(Uri::is_sudo).map(|u| u.server()) else {
            return String::new();
        };
        self.cfg
            .places
            .servers
            .iter()
            .find(|s| Uri::parse(&s.uri).is_some_and(|u| u.server() == server))
            .map(|s| s.sftp_server.clone())
            .unwrap_or_default()
    }
}
