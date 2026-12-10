//! `[places]` and `[remote]`: what the Places folder lists besides the
//! user dirs, devices and connected servers (155), and how a remote folder
//! (a GVfs mount) is read. Logins never go here (111): passwords are asked
//! when GVfs needs one and kept in the keyring if you say so. What you hide
//! or pin in the app (`d`, `b` in Places) is Files' state, not config.

use serde::{Deserialize, Serialize};

/// A folder of your own in Places (GTK's bookmarks are read too).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    /// `~/…` or an absolute path.
    pub path: String,
    /// Shown instead of the folder's name.
    #[serde(default)]
    pub name: String,
}

/// A server pinned under Network (`l` connects to it); first, with a
/// locked pin.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Server {
    /// A GVfs location: `sftp://host/path`, `smb://nas/share`,
    /// `davs://host/dav`, `ftp://host`; no password in it. As root:
    /// `sftp+sudo://admin@nas/` (your ssh keys, then sudo on the server).
    pub uri: String,
    #[serde(default)]
    pub name: String,
    /// As root only: the server's sftp-server program (`sudo` runs it),
    /// when it is not found by itself (`command -v`, the usual places,
    /// sshd_config's `Subsystem sftp`), e.g. a NAS's own path.
    #[serde(default)]
    pub sftp_server: String,
}

/// Where `~/.ssh/config`'s hosts show.
#[derive(
    Deserialize, Serialize, Debug, Clone, Copy, Default, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SshHosts {
    /// In Connect to server's suggestions (`g n`) only.
    #[default]
    Suggest,
    /// Also listed under Network in Places.
    Places,
    /// Not read.
    Off,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Places {
    pub bookmarks: Vec<Bookmark>,
    /// Your servers: pinned first under Network.
    pub servers: Vec<Server>,
    /// `Host` entries of `~/.ssh/config` (read only, `Include` followed).
    pub ssh_hosts: SshHosts,
    /// How many recent servers Network lists (`g n` suggests them all).
    #[schemars(range(max = 50))]
    pub recent_max: u32,
    /// The NEXTCLOUD section (174): the shared Nextcloud account to browse
    /// over WebDAV and the synced folders, while the Nextcloud sync service
    /// runs.
    pub nextcloud: bool,
}

impl Default for Places {
    fn default() -> Self {
        Places {
            bookmarks: Vec::new(),
            servers: Vec::new(),
            ssh_hosts: SshHosts::Suggest,
            recent_max: 5,
            nextcloud: true,
        }
    }
}
/// `[remote]`: a folder on a server (a GVfs mount, read through its FUSE path).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Remote {
    /// How often a remote folder on screen is read again (no change
    /// events come from a server).
    #[schemars(range(min = 1, max = 600))]
    pub poll_secs: u32,
    /// The largest remote file previewed (bytes); bigger ones only open.
    pub preview_max: u64,
    /// How often a lost server is connected again before giving up (`R`
    /// tries once more).
    #[schemars(range(max = 50))]
    pub reconnect_tries: u32,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            poll_secs: 5,
            preview_max: 64 * 1024 * 1024,
            reconnect_tries: 5,
        }
    }
}
