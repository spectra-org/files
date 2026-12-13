//! What the window shows of the Nextcloud sync service (174): the folder's
//! state in the view (`NcView`), a row's emblem (`Row::nc`, `Row::nc_shared`)
//! and the overlays its menu opens (`NcPanel`: share options, versions,
//! activity, a conflict). Files never sees the app password; these are only
//! what the service answered.

use serde::{Deserialize, Serialize};

/// The tab's folder inside a synced folder, or on the account's WebDAV.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcView {
    /// The synced folder's name (`Documents`); empty on the server.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
    /// The folder on the server (`/Documents/Invoices`): the tab's folder.
    pub remote: String,
    /// The synced folder's state (`idle`, `paused`, `pending`, `syncing`,
    /// `conflict`, `error`, `signin`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    /// A failed folder's reason, or a held-up run's warning, in plain words
    /// (the service's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// The end of its last good run (Unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<u64>,
    /// Conflict copies in the synced folder.
    #[serde(default)]
    pub conflicts: usize,
    /// `[nextcloud] emblems`: all | problems | off.
    pub emblems: String,
    /// The server has the activity app (else no "Activity…").
    #[serde(default)]
    pub activity: bool,
    /// The tab is on the account's WebDAV (Places' account row), not in a
    /// synced folder: the menu works on the server's paths.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub server: bool,
    /// On the server: the synced folder there is here, by remote path →
    /// its local folder (`/Documents` → `~/Documents`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub synced: Vec<(String, String)>,
    /// The official desktop client syncs this folder (179), not Spectra's
    /// service: no chip and no overlays; its own menu (`menu`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub client: bool,
    /// The client's menu for the hovered row, verbatim (OM1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu: Vec<NcItem>,
    /// The hovered row's name `menu` is for (empty: none yet).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub menu_for: String,
    /// Folders listed here that the config's `skip` leaves out (180): their
    /// "Sync this folder again…" is off ("Set in nextcloud.toml").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_skips: Vec<String>,
    /// The tab's folder is a skipped one (180) or inside one: its files
    /// are not synced.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
}

/// A synced folder listed in the tab's folder (its own row, outside the
/// pair: ~/Documents in home): the row's Nextcloud menu acts on that pair.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcRoot {
    /// The row's name.
    pub name: String,
    #[serde(default)]
    pub paused: bool,
    /// The server has the activity app (else no "Activity…").
    #[serde(default)]
    pub activity: bool,
}

/// One share of a file, as Share options lists it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcShare {
    pub id: String,
    /// `link`, `user`, `group`, `email`, `federated`, `other`.
    pub kind: String,
    /// Who it is with (a person's or group's name); empty for a link.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub with: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default)]
    pub edit: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub expires: String,
    #[serde(default)]
    pub password: bool,
}

/// One version the server keeps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcVersion {
    pub id: String,
    pub mtime: u64,
    pub size: u64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default)]
    pub current: bool,
}

/// One activity on a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcActivity {
    pub kind: String,
    pub subject: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub user: String,
    /// ISO 8601.
    pub time: String,
}

/// One side of a conflict.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcSide {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub mtime: i64,
    /// The first lines of a text file (empty otherwise, and while sharing).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// The row's icon kind (image: the window shows the picture).
    pub kind: String,
}

/// A conflict: the server's copy took the name (`theirs`), this
/// computer's became the conflict copy (`mine`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcConflict {
    pub mine: NcSide,
    pub theirs: NcSide,
    /// Which of the folder's conflicts (from 1) of how many.
    pub index: usize,
    pub total: usize,
    /// The synced folder's local path (`~/Documents`).
    pub folder: String,
    /// `conflict` or `case_clash`.
    pub kind: String,
}

/// An overlay the Nextcloud menu opened (`nc_share_options`, `nc_versions`,
/// `nc_activity`, `nc_conflict`): the window shows it until Esc.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcPanel {
    /// share | versions | activity | conflict | none (closes it)
    pub kind: String,
    /// The file's name and where it is on the server.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub remote: String,
    /// The server's host (`cloud.example.org`).
    #[serde(default)]
    pub host: String,
    /// Waiting for the service's answer.
    #[serde(default)]
    pub busy: bool,
    /// Why it failed (said in words).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shares: Vec<NcShare>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<NcVersion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activity: Vec<NcActivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict: Option<NcConflict>,
}

/// One item of the official client's menu (its `MENU_ITEM`, 179 OM1):
/// running it sends `command` back to the client, which opens its own
/// dialogs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NcItem {
    pub command: String,
    /// The client's words, verbatim.
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}
