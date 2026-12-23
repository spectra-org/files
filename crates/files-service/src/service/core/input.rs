//! What the core is fed: the clients, their roles and everything else it hears.

use super::*;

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
    /// The Nextcloud sync service's link.
    Nc(crate::nextcloud::Event),
    /// The official Nextcloud desktop client's link.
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

pub(super) fn role_of(client: &str, role: &str) -> Role {
    match (role, client) {
        ("host", _) | ("", "spectra") => Role::Host,
        ("cli", _) | ("", "cli" | "portal") => Role::Cli,
        _ => Role::Window,
    }
}
