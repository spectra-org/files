use serde::{Deserialize, Serialize};

/// One row of the Places folder (155, PL3) as the preview shows it: a
/// place (a user dir, the trash, a bookmark), a device (a drive, a volume,
/// a phone) or a server. Sizes in bytes; 0 unknown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// A device's key for mount, unmount and eject (empty: not a device).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// places | devices | network
    pub section: String,
    /// The icon's kind (`home`, `usb`, `server`, …; FilesLook's icons).
    pub kind: String,
    pub name: String,
    /// One line under the name ("Kingston DataTraveler · USB", "sftp · connected").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// Where it opens (a local or GVfs FUSE path), when it has one now.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// A server's location (sftp://…).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uri: String,
    /// The device file (`/dev/sdb1`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// The file system (`exfat`, `ext4`, `sftp`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fs: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub free: u64,
    #[serde(default)]
    pub mounted: bool,
    #[serde(default)]
    pub can_mount: bool,
    #[serde(default)]
    pub can_unmount: bool,
    #[serde(default)]
    pub can_eject: bool,
    #[serde(default)]
    pub removable: bool,
    /// Locked (LUKS): mounting asks the passphrase.
    #[serde(default)]
    pub encrypted: bool,
    /// Pinned (`b`, Files' state), or `locked`: declared in `[places]
    /// servers` (only the config unpins it).
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub locked: bool,
    /// Hidden with `d`; listed (dimmed) only while hidden files are shown (`.`).
    #[serde(default)]
    pub hidden: bool,
    /// A connection as root (sudo).
    #[serde(default)]
    pub root: bool,
    /// Trash: how many items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<u64>,
    /// A synced Nextcloud folder (174): its state as a row shows it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nc: String,
}

impl Place {
    /// Used share of the capacity, 0-1 (`None`: unknown).
    pub fn used(&self) -> Option<f64> {
        (self.size > 0).then(|| (self.size.saturating_sub(self.free)) as f64 / self.size as f64)
    }
}

/// A remote folder's server (NW2: the header's chip).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RemoteInfo {
    /// sftp | smb | dav | davs | ftp | mtp …
    pub scheme: String,
    pub host: String,
    /// The server went away; the listing shown is the last one read.
    #[serde(default)]
    pub offline: bool,
    /// Reconnect attempts so far (offline only).
    #[serde(default)]
    pub tries: u32,
    /// As root (sudo): the header and status say so loudly.
    #[serde(default)]
    pub root: bool,
    /// The user it logged in as (`admin` of `sftp+sudo://admin@nas`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub user: String,
    /// `[remote] preview_max`: the window loads no bigger image itself.
    #[serde(default)]
    pub preview_max: u64,
}
