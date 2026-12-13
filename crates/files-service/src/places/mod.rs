//! Places, devices and servers (155): the `Mounts` port (drives, volumes
//! and mounts; mount, unmount, eject, connect to a server; the questions a
//! mount asks) with its adapters: `gio` (GIO's volume monitor and GVfs, on
//! its own thread; the `gio` feature), `NoMounts` (without GIO),
//! `FakeMounts` (tests) and `connect` (the connect app's socket, 170). Beside
//! it what Places lists from files: XDG user dirs, GTK bookmarks,
//! `~/.ssh/config` hosts, recent servers, how a GVfs FUSE path names its
//! server (`remote`) and who owns a file there (`owners`).

pub mod connect;
pub mod dirs;
#[cfg(feature = "gio")]
pub mod gio;
pub mod owners;
pub mod recent;
pub mod remote;
pub mod router;
pub mod ssh;
pub mod state;
pub mod sudo;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// A drive, volume or mount as GIO's volume monitor reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    /// Stable while the device is there (the adapter's own key).
    pub id: String,
    pub name: String,
    /// The icon's kind: drive | usb | optical | phone | camera | server
    pub kind: String,
    /// The drive's name, or the scheme for a server.
    pub detail: String,
    /// `/dev/sdb1` (unix-device).
    pub device: String,
    pub fs: String,
    /// Where it is mounted (a GVfs mount: its FUSE path).
    pub path: Option<PathBuf>,
    /// A mount's root location (`sftp://me@nas/`), for servers.
    pub uri: String,
    /// A server (or anything GVfs mounts without a device file).
    pub network: bool,
    pub size: u64,
    pub free: u64,
    pub can_mount: bool,
    pub can_unmount: bool,
    pub can_eject: bool,
    pub removable: bool,
    pub encrypted: bool,
    /// Files' own connection as root (`sftp+sudo://`, `sudo:///`).
    pub root: bool,
}

/// A password, never printed.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// The answer to a mount's question.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// `user` / `domain` only when they were asked for. GVfs is always told
    /// "never save" (Files keeps passwords itself, 155).
    Password {
        user: Option<String>,
        domain: Option<String>,
        password: Secret,
        anonymous: bool,
    },
    Choice(usize),
    Abort,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MountCmd {
    Mount {
        op: u64,
        id: String,
    },
    Unmount {
        op: u64,
        id: String,
    },
    Eject {
        op: u64,
        id: String,
    },
    /// Mount the server of `uri` (GVfs' mount_enclosing_volume, or a
    /// root connection with its configured `sftp_server`).
    Connect {
        op: u64,
        uri: String,
        sftp_server: String,
    },
    Reply {
        op: u64,
        reply: Reply,
    },
    /// Read the capacities again.
    Refresh,
    /// The owners the backend has for a GVfs folder's files (its FUSE path).
    Owners {
        dir: PathBuf,
    },
}

/// What a password ask needs (GMountOperation's `ask-password`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PasswordAsk {
    pub message: String,
    pub user: String,
    pub domain: String,
    pub need_user: bool,
    pub need_domain: bool,
    pub anonymous: bool,
    /// The backend could keep it (GVfs' flag): Files offers "remember".
    pub saving: bool,
    /// sudo's password for a root connection: kept only when you say so.
    pub sudo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MountEvent {
    /// Every device and mount now.
    Devices(Vec<Device>),
    AskPassword {
        op: u64,
        ask: PasswordAsk,
    },
    /// A question with choices (an unknown host key: "Log In Anyway",
    /// "Cancel Login").
    AskQuestion {
        op: u64,
        message: String,
        choices: Vec<String>,
    },
    /// The backend gave up asking (a timeout): the ask goes away.
    Aborted {
        op: u64,
    },
    /// An operation ended: `Ok(path)` the mounted (or connected) location's
    /// local path, when it has one.
    Done {
        op: u64,
        result: Result<Option<PathBuf>, String>,
    },
    /// The phones files can be sent to now (the phone adapter's; empty
    /// while spectra-connect does not answer).
    Phones(Vec<spectra_files_core::model::Phone>),
    /// A folder's owners by file name (empty: the backend has none).
    Owners {
        dir: PathBuf,
        owners: std::collections::HashMap<String, owners::Owner>,
    },
}

/// The port: commands go in; events come back through the callback the
/// adapter was made with.
pub trait Mounts: Send {
    fn send(&mut self, cmd: MountCmd);
    /// False: no GIO here (Places says so for servers).
    fn available(&self) -> bool {
        true
    }
}

/// Without GIO: no devices, no servers.
pub struct NoMounts {
    pub emit: Box<dyn Fn(MountEvent) + Send>,
}

impl Mounts for NoMounts {
    fn send(&mut self, cmd: MountCmd) {
        let op = match cmd {
            MountCmd::Mount { op, .. }
            | MountCmd::Unmount { op, .. }
            | MountCmd::Eject { op, .. }
            | MountCmd::Connect { op, .. } => op,
            _ => return,
        };
        (self.emit)(MountEvent::Done {
            op,
            result: Err("Files was built without GIO (no devices or servers)".into()),
        });
    }

    fn available(&self) -> bool {
        false
    }
}

/// For tests: records every command; the test answers with events.
#[derive(Clone, Default)]
pub struct FakeMounts {
    pub sent: Arc<Mutex<Vec<MountCmd>>>,
}

impl FakeMounts {
    pub fn take(&self) -> Vec<MountCmd> {
        std::mem::take(&mut *self.sent.lock().unwrap())
    }
}

impl Mounts for FakeMounts {
    fn send(&mut self, cmd: MountCmd) {
        self.sent.lock().unwrap().push(cmd);
    }
}

/// The callback an adapter sends its events to.
pub type Emit = Box<dyn Fn(MountEvent) + Send>;

/// How the service makes its adapter: given the callback for events.
pub type MountsFactory = Box<dyn FnOnce(Box<dyn Fn(MountEvent) + Send>) -> Box<dyn Mounts> + Send>;

/// The real adapters: GIO where built with it (else `NoMounts`), root
/// connections, and the connect app's when its socket is known (`connect`).
pub fn system(phone: Option<PathBuf>, bus: connect::kde::Bus) -> MountsFactory {
    Box::new(move |emit| {
        let join = router::Join::new(emit);
        #[cfg(feature = "gio")]
        let gio: Box<dyn Mounts> = Box::new(gio::GioMounts::start(join.side(router::Side::Gio)));
        #[cfg(not(feature = "gio"))]
        let gio: Box<dyn Mounts> = Box::new(NoMounts {
            emit: join.side(router::Side::Gio),
        });
        let r = router::Router::new(gio, Box::new(sudo_mounts(join.side(router::Side::Sudo))));
        Box::new(match phone {
            Some(socket) => r.with_connect(Box::new(connect::ConnectMounts::start(
                socket,
                bus,
                join.side(router::Side::Phone),
                connect::RETRY,
            ))),
            None => r,
        })
    })
}

fn sudo_mounts(emit: Box<dyn Fn(MountEvent) + Send>) -> sudo::SudoMounts {
    let base = remote::sudo_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("spectra-files-root"));
    sudo::SudoMounts::new(base, emit)
}
