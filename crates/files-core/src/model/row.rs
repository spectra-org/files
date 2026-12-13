use serde::{Deserialize, Serialize};

/// One file in a listing. Short keys: a big folder's window is ~1000 rows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// The file name; a search's row: its path from the searched folder
    /// (`docs/a.txt`), never an absolute one.
    #[serde(rename = "n")]
    pub name: String,
    /// A folder (or a link to one).
    #[serde(rename = "d", default, skip_serializing_if = "is_false")]
    pub dir: bool,
    /// A symbolic link.
    #[serde(rename = "l", default, skip_serializing_if = "is_false")]
    pub link: bool,
    /// Bytes; a folder's is unknown (0).
    #[serde(rename = "s", default)]
    pub size: u64,
    /// Modified and created, seconds since the epoch (0: unknown).
    #[serde(rename = "m", default)]
    pub mtime: i64,
    #[serde(rename = "b", default)]
    pub btime: i64,
    /// `st_mode` (type and permission bits).
    #[serde(rename = "p", default)]
    pub mode: u32,
    /// The owner's name (or uid).
    #[serde(rename = "o", default, skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// The group's name (or gid), beside the permissions in the status line.
    #[serde(rename = "g", default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The icon's kind: folder, image, video, audio, archive, pdf, text,
    /// code, doc, font, exec, file.
    #[serde(rename = "k", default)]
    pub kind: String,
    /// A link's target, as written in the link.
    #[serde(rename = "t", default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Places only: the section (places | devices | network), a caption at
    /// the row's end ("~/Downloads", "64 GB", "sftp · connected") and the
    /// used share of a device's capacity (0-1).
    #[serde(rename = "sec", default, skip_serializing_if = "String::is_empty")]
    pub section: String,
    #[serde(rename = "sub", default, skip_serializing_if = "String::is_empty")]
    pub sub: String,
    /// Places only: pinned (`b`), pinned in the config (locked), hidden
    /// (`d`, shown dimmed with `.`), a connection as root.
    #[serde(rename = "pin", default, skip_serializing_if = "is_false")]
    pub pinned: bool,
    #[serde(rename = "lock", default, skip_serializing_if = "is_false")]
    pub locked: bool,
    #[serde(rename = "hid", default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(rename = "root", default, skip_serializing_if = "is_false")]
    pub root: bool,
    #[serde(rename = "u", default, skip_serializing_if = "Option::is_none")]
    pub used: Option<f64>,
    /// Places only: the button at a device's end, `eject` or `unmount`
    /// (none when it can do neither).
    #[serde(rename = "out", default, skip_serializing_if = "String::is_empty")]
    pub out: String,
    /// Where the file is when not in the listed folder (a trashed file in
    /// its trash): the window's path for it.
    #[serde(rename = "at", default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// A content search's first matching line in the file, `12: text`.
    #[serde(rename = "h", default, skip_serializing_if = "String::is_empty")]
    pub hit: String,
    /// A save pick's file to save (158): a row with no file behind it yet.
    #[serde(rename = "sv", default, skip_serializing_if = "is_false")]
    pub save: bool,
    /// Inside a synced Nextcloud folder (174): `synced`, `pending`,
    /// `syncing`, `error`, `conflict` (a folder: the worst inside it), or
    /// `paused` (a synced folder itself), or `ignored` (left out by the
    /// official client, 179), or `skipped` (a subfolder that doesn't sync,
    /// 180: its copy here); empty elsewhere and inside a skipped folder.
    #[serde(rename = "nc", default, skip_serializing_if = "String::is_empty")]
    pub nc: String,
    /// Shared from the server (a link or people), beside `nc`.
    #[serde(rename = "ncs", default, skip_serializing_if = "is_false")]
    pub nc_shared: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A window of a folder's rows: `rows` are `offset..offset + rows.len()` of `count`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rows {
    /// The folder.
    pub path: String,
    /// Changes whenever the listing (not the cursor) changes.
    pub rev: u64,
    pub offset: usize,
    pub count: usize,
    pub rows: Vec<Row>,
    /// Date groups over the whole listing (157), empty when off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
}

/// A date group (157): its label row stands before row `start`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    #[serde(rename = "s")]
    pub start: usize,
    #[serde(rename = "l")]
    pub label: String,
}
