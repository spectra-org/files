use serde::{Deserialize, Serialize};

/// The mode in the status line: yazi's NOR, SEL (`v`), UNS (`V`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Normal,
    Select,
    Unset,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TabInfo {
    /// The folder's name (or the tab's own name, `tab_rename`).
    pub name: String,
    pub cwd: String,
}

/// The settings the window needs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewConf {
    pub ratio: Vec<u32>,
    pub scrolloff: u32,
    pub show_symlink: bool,
    /// `[window]`: float | tile | rules, and hide | quit.
    pub window: String,
    pub close: String,
    /// `[modes] sharing`: blur | shown.
    pub sharing: String,
    /// `[nextcloud] emblems` (all | problems | off) for every column's rows,
    /// a synced folder's own row in its parent too (174).
    #[serde(default)]
    pub nc_emblems: String,
    /// `[window] decorations`: auto | app | system | none (179).
    #[serde(default)]
    pub decorations: String,
}

/// Everything small the window shows; the rows come apart (`Rows`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// The last command sequence number this view includes: the window
    /// moves its cursor at once and takes the service's only once caught up.
    pub ack: u64,
    pub tabs: Vec<TabInfo>,
    pub tab: usize,
    pub cwd: String,
    /// The tab has history to go `back` / `forward` to (the toolbar's arrows).
    #[serde(default)]
    pub can_back: bool,
    #[serde(default)]
    pub can_forward: bool,
    /// The listing revision the cursor and marks belong to.
    pub rev: u64,
    pub cursor: usize,
    pub count: usize,
    pub mode: Mode,
    /// The visual mode's anchor (`v`/`V`), an index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<usize>,
    /// Selected indices inside the current window of rows.
    pub selected: Vec<usize>,
    pub selected_count: usize,
    /// Yanked indices inside the current window of rows; `cut`: `x`.
    pub yanked: Vec<usize>,
    pub yanked_count: usize,
    pub cut: bool,
    pub filter: String,
    pub find: String,
    pub sort: String,
    pub sort_reverse: bool,
    /// Folders before files (`sort --dir-first`).
    #[serde(default)]
    pub sort_dir_first: bool,
    /// Date groups (`date`, `off`) as this folder has them.
    #[serde(default)]
    pub groups: String,
    /// A sort changed with `,` is kept for this folder (the View menu's
    /// "Back to this folder's default").
    #[serde(default)]
    pub sort_kept: bool,
    pub linemode: String,
    pub hidden: bool,
    /// Running tasks and their progress (0-1; -1 none).
    pub tasks: usize,
    pub progress: f64,
    /// A screen is shared (`[modes] sharing` applies).
    pub sharing: bool,
    /// Something tells the service about shares (Hyprland's socket or a
    /// host); false: a share would not blur.
    #[serde(default)]
    pub share_known: bool,
    pub conf: ViewConf,
    /// The tab shows the Places folder (155: places, devices, servers).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub places: bool,
    /// The tab shows the trash (`g t`): every trash's files, restore and
    /// empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trash: bool,
    /// The folder is on a server (a GVfs mount).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<super::RemoteInfo>,
    /// Set while this session picks files for another app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<super::PickInfo>,
    /// Files on their way to a folder ("Move to…", "Copy to…"): the window
    /// shows a bar until `move_to <dir>` or `move_to --cancel`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carry: Option<Carry>,
    /// The tab shows a search's results (`s`, `S`) instead of its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<SearchInfo>,
    /// What `u` and Ctrl+r would undo and redo ("rename of a.txt → b.txt";
    /// empty: nothing), for the menus' tooltips.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub undo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub redo: String,
    /// Phones files can be sent to now (`phone_send`; the menu's "Send to
    /// <name>"); empty without the connect app.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phones: Vec<super::Phone>,
    /// The folder is in a synced Nextcloud folder or on the account's
    /// WebDAV (174), while the sync service answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nextcloud: Option<super::NcView>,
    /// The synced folders listed here by their own row (174): their menu.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nc_roots: Vec<super::NcRoot>,
}

/// What "Move to…" or "Copy to…" carries (counts only: the paths stay in
/// the service).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Carry {
    /// Moved (`move_to`) or copied (`copy_to`).
    pub copy: bool,
    pub count: usize,
    /// The one file's name when it is one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A search shown in a tab (yazi's search folder): its rows are the files
/// found under `cwd`, named by their path from there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchInfo {
    /// `fd` (names) or `rg` (contents).
    pub via: String,
    pub subject: String,
    /// Still running (more rows come).
    pub running: bool,
    /// Why it stopped ("needs fd", a bad pattern).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
}
