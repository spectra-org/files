//! The file manager's state, yazi's model: sessions (the window's `main`,
//! and one per pick for another app), each with tabs; every tab a folder, a
//! cursor, a selection and visual mode. Commands come in yazi's form
//! (`arrow next`) and change the state; what the service must do outside
//! (start a task, ask the window, open a file, end a pick) is collected in
//! `Out` and drained by the service after each call. Sync and testable on
//! temp folders; the only disk access is through `fs` and the folder cache.

mod act;
mod answer;
mod bulk;
mod choices;
mod clip;
pub mod cmd;
mod drop;
mod edit;
mod extract;
mod folders;
mod goto;
pub mod mounts;
mod nav;
pub mod nextcloud;
mod out;
mod phone;
pub mod pick;
pub mod places;
pub mod search;
mod session;
pub mod shell;
pub mod sorting;
mod spot;
pub mod tab;
mod tools;
pub mod trash;
mod undo;
mod view;
pub use view::Want;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use spectra_files_core::Config;
use spectra_files_core::model::{Notice, PickSpec};

pub use answer::Then;
pub use folders::Folders;
pub use out::Out;
pub use session::Session;

/// The yanked files (`y`, `x`), shared by every tab as in yazi.
#[derive(Clone, Debug, PartialEq)]
pub struct Yank {
    pub cut: bool,
    pub paths: Vec<PathBuf>,
    /// Also put on the system clipboard (Ctrl+C, Ctrl+X): a paste reads that
    /// one, which may have changed since.
    pub clip: bool,
}

pub struct Manager {
    pub cfg: Config,
    /// Where `cfg` was read (the settings page says it).
    pub source: spectra_files_core::config::Source,
    pub home: PathBuf,
    pub folders: Folders,
    pub yank: Option<Yank>,
    pub sessions: BTreeMap<String, Session>,
    pub pending: HashMap<u64, (String, Then)>,
    pub sharing: bool,
    pub share_known: bool,
    next_ask: u64,
    next_pick: u64,
    /// Where pickers open: the last folder per app.
    pub picks: pick::PickDirs,
    pub out: Out,
    /// Where Places reads its files.
    pub env: places::PlacesEnv,
    /// Drives, volumes and mounts (the `Mounts` port's last list).
    pub devices: Vec<crate::places::Device>,
    /// False without GIO: servers can't be reached.
    pub mounts_available: bool,
    pub ops: HashMap<u64, mounts::Op>,
    next_op: u64,
    /// A mount's open ask, by operation.
    pub ask_ops: HashMap<u64, u64>,
    /// Recent servers (Files' state).
    pub recent: Vec<String>,
    /// Pinned and hidden places (Files' state).
    pub marks: crate::places::state::Marks,
    /// Servers that went away under a tab, by mount folder.
    pub offline: BTreeMap<PathBuf, mounts::Offline>,
    /// Who owns the files on servers (the backends', the servers' names).
    pub owners: mounts::Owners,
    /// The connected servers' mount folders and locations.
    known: BTreeMap<PathBuf, String>,
    /// Mount folders being unmounted on purpose (no reconnect).
    leaving: Vec<PathBuf>,
    /// Tasks running (unmounting asks first).
    pub busy: usize,
    /// Searches and fuzzy lists running, by run id.
    pub runs: HashMap<u64, search::Owner>,
    next_run: u64,
    /// A device list came (the first one is not news).
    devices_seen: bool,
    /// The shell commands run with (`shell`; `$SHELL`).
    pub login_shell: String,
    /// The shell prompt's earlier lines, oldest first (Files' state).
    pub shell_history: Vec<String>,
    /// Where bulk edits keep their lists while the editor runs.
    pub tmp: PathBuf,
    /// Bulk edits whose editor runs, by token.
    pub edits: HashMap<u64, (String, bulk::Edit)>,
    /// Archives being extracted, by token.
    pub extracts: HashMap<u64, extract::Extracting>,
    /// Clipboard pastes running, by token: the session that pasted.
    pub clips: HashMap<u64, String>,
    /// Where it may look and write (live checks limit it).
    pub roots: crate::roots::Roots,
    /// What `u` and Ctrl+r undo and redo.
    pub journal: crate::undo::Journal,
    /// Where a file a rename or create replaces goes first (the tasks' trash).
    pub trash: Option<crate::trash::Trash>,
    /// Sorts changed with `,`, per folder.
    pub sorts: sorting::kept::KeptSorts,
    /// Phones files can be sent to (the phone adapter's last list).
    pub phones: Vec<spectra_files_core::model::Phone>,
    /// The connect app's socket (`phone_send`'s tasks connect to it).
    pub connect_socket: Option<PathBuf>,
    /// Where `phone_send`'s tasks look for kdeconnectd without the app.
    pub kde_bus: crate::places::connect::kde::Bus,
    /// The Nextcloud sync service as last heard.
    pub nc: crate::nextcloud::Nc,
    /// The official Nextcloud desktop client as last heard.
    pub ncc: crate::nextcloud::client::Client,
    /// A Nextcloud overlay open, per session.
    pub nc_panels: HashMap<String, nextcloud::PanelCtx>,
    /// A conflict `show` asked for before the sync service's state came.
    pub nc_waiting_show: Option<(String, PathBuf)>,
}

/// The commands the service runs (the parity test checks the keymap
/// against this list and the window's).
pub const COMMANDS: &[&str] = &[
    "escape",
    "quit",
    "close",
    "arrow",
    "leave",
    "enter",
    "back",
    "forward",
    "cd",
    "follow",
    "toggle",
    "toggle_all",
    "visual_mode",
    "open",
    "yank",
    "unyank",
    "paste",
    "link",
    "hardlink",
    "remove",
    "create",
    "rename",
    "copy",
    "hidden",
    "linemode",
    "filter",
    "find",
    "find_arrow",
    "sort",
    "tab_create",
    "tab_close",
    "tab_switch",
    "tab_swap",
    "tab_rename",
    "task_cancel",
    "pick_accept",
    "pick_filter",
    "noop",
    "places",
    "connect",
    "mount",
    "unmount",
    "eject",
    "reconnect",
    "pin",
    "sudo",
    // The window's mouse: a row of another column hovered, files dropped
    // on a folder.
    "reveal",
    "drop",
    // `spectra-files open <path>` (the shell's Nextcloud popout, 174): a
    // folder opened, a file hovered in its folder, a conflict's overlay.
    "show",
    // The header's toolbar: "Move to…" and "Copy to…", a terminal
    // here, the settings page.
    "move_to",
    "copy_to",
    "terminal",
    "settings",
    // Phase 2: shell commands, bulk create (bulk rename is `rename` on
    // several), spot, the trash view (`plugin trash`) and its restore and
    // empty, a pick's extra options.
    "shell",
    "bulk_create",
    "spot",
    "plugin",
    "trash_restore",
    "trash_empty",
    "pick_choice",
    // The picker window names the asking app's window class.
    "pick_app",
    // Search and jumps (153 phase 2): `plugin fd|rg|fzf|zoxide` as yazi's
    // keys run them, `search` and `search_do` as yazi's commands.
    "search",
    "search_do",
    // Undo and redo of file operations (vim's `u` and Ctrl+r; 153).
    "undo",
    "redo",
    // The path bar (Ctrl+L): a typed or pasted location.
    "goto",
    // "Send to <phone>" (shell decision 170, PF1).
    "phone_send",
    // The Nextcloud menu: no default keys, a keymap may bind them.
    "nc_share",
    "nc_share_options",
    "nc_internal_link",
    "nc_browser",
    "nc_versions",
    "nc_activity",
    "nc_sync",
    "nc_pause",
    "nc_resume",
    "nc_conflict",
    "nc_add_folder",
    // A subfolder out of sync and back (180, FM1 and NS1).
    "nc_skip_folder",
    "nc_unskip_folder",
    "nc_close",
    // The official client's menu items (179 OM1): `nc_client <COMMAND>`.
    "nc_client",
];

/// What does nothing in Places (no files there).
const NOT_IN_PLACES: &[&str] = &[
    "yank",
    "paste",
    "link",
    "hardlink",
    "remove",
    "create",
    "rename",
    "copy",
    "follow",
    "phone_send",
];

impl Manager {
    pub fn new(cfg: Config, home: PathBuf) -> Manager {
        let mut m = Manager {
            cfg,
            source: spectra_files_core::config::Source::Default,
            home: home.clone(),
            folders: Folders::default(),
            yank: None,
            sessions: BTreeMap::new(),
            pending: HashMap::new(),
            sharing: false,
            share_known: false,
            next_ask: 1,
            next_pick: 1,
            picks: Default::default(),
            out: Out::default(),
            env: places::PlacesEnv::for_home(&home),
            devices: Vec::new(),
            mounts_available: true,
            ops: HashMap::new(),
            next_op: 1,
            ask_ops: HashMap::new(),
            recent: Vec::new(),
            marks: Default::default(),
            offline: BTreeMap::new(),
            owners: Default::default(),
            known: BTreeMap::new(),
            leaving: Vec::new(),
            busy: 0,
            devices_seen: false,
            login_shell: shell::login_shell(),
            shell_history: Vec::new(),
            tmp: std::env::temp_dir().join(format!("spectra-files-{}", crate::trash::rustix_uid())),
            edits: HashMap::new(),
            extracts: HashMap::new(),
            clips: HashMap::new(),
            runs: HashMap::new(),
            next_run: 0,
            roots: crate::roots::Roots::all(),
            journal: Default::default(),
            trash: Some(crate::trash::Trash {
                home: home.join(".local/share/Trash"),
                uid: crate::trash::rustix_uid(),
            }),
            sorts: Default::default(),
            phones: Vec::new(),
            connect_socket: None,
            kde_bus: Default::default(),
            nc: Default::default(),
            ncc: Default::default(),
            nc_panels: HashMap::new(),
            nc_waiting_show: None,
        };
        let start = m.home.clone();
        m.open_session(spectra_files_core::protocol::MAIN, &start, None);
        m
    }

    /// Makes a session (a pick when `spec` is given) at `dir`.
    pub fn open_session(&mut self, id: &str, dir: &Path, spec: Option<PickSpec>) {
        let s = Session::new(id, dir, &self.cfg.mgr, spec);
        self.sessions.insert(id.to_string(), s);
        self.refresh_session(id);
    }

    pub fn new_pick_id(&mut self) -> String {
        let id = format!("pick-{}", self.next_pick);
        self.next_pick += 1;
        id
    }

    pub fn ask_id(&mut self) -> u64 {
        let id = self.next_ask;
        self.next_ask += 1;
        id
    }

    pub fn notice(&mut self, sid: &str, level: &str, text: impl Into<String>) {
        self.out.notices.push((
            sid.to_string(),
            Notice {
                level: level.into(),
                text: text.into(),
            },
        ));
    }

    /// Runs one command line in a session.
    pub fn run(&mut self, sid: &str, line: &str) {
        if !self.sessions.contains_key(sid) {
            return;
        }
        let before = self.tab(sid).map(|t| t.cwd.clone());
        self.run_one(sid, line);
        self.entered(sid, before);
        self.sweep_runs();
    }

    fn run_one(&mut self, sid: &str, line: &str) {
        let c = cmd::parse(line);
        let name = c.name.strip_prefix("mgr:").unwrap_or(&c.name).to_string();
        self.out.dirty.insert(sid.to_string());
        let in_places = self.tab(sid).is_some_and(|t| places::is_places(&t.cwd));
        if in_places && name == "remove" {
            self.place_hide(sid);
            return;
        }
        if in_places && name == "yank" && c.flag("cut") {
            self.place_forget(sid);
            return;
        }
        if in_places && NOT_IN_PLACES.contains(&name.as_str()) {
            self.notice(sid, "warn", "Places has no files: open a place first");
            return;
        }
        if self.tab(sid).is_some_and(|t| trash::is_trash(&t.cwd)) && self.in_trash(sid, &name, &c) {
            return;
        }
        if self.saving_cmd(sid, &name, &c) {
            return;
        }
        match name.as_str() {
            "places" | "connect" | "mount" | "unmount" | "eject" | "reconnect" | "sudo" => {
                self.mount_cmd(sid, &name, &c)
            }
            "arrow" | "leave" | "enter" | "back" | "forward" | "cd" | "reveal" | "show"
            | "follow" | "hidden" | "sort" | "linemode" | "filter" | "find" | "find_arrow" => {
                self.nav(sid, &name, &c)
            }
            "toggle" | "toggle_all" | "visual_mode" | "escape" => self.select(sid, &name, &c),
            "tab_create" | "tab_close" | "tab_switch" | "tab_swap" | "tab_rename" | "close"
            | "quit" => self.tabs(sid, &name, &c),
            "pick_accept" | "pick_filter" | "pick_app" => self.pick_cmd(sid, &name, &c),
            "task_cancel" => {
                if let Some(id) = c.arg(0).and_then(|a| a.parse().ok()) {
                    self.out.cancel_tasks.push(id);
                }
            }
            "pin" => self.pin(sid),
            "drop" => self.drop_files(sid, &c),
            "move_to" | "copy_to" => self.carry(sid, &name, &c),
            "terminal" => self.terminal(sid),
            "settings" => self.out.settings.push(sid.to_string()),
            "shell" => self.shell(sid, line),
            "bulk_create" => self.bulk_create(sid),
            "spot" => self.spot(sid),
            "plugin" if c.arg(0) == Some("trash") => self.trash_open(sid),
            "trash_restore" => self.trash_restore(sid),
            "trash_empty" => self.trash_empty(sid),
            "pick_choice" => self.pick_choice(sid, &c),
            "plugin" | "search" | "search_do" => self.search_cmd(sid, &name, &c),
            "goto" => self.goto_cmd(sid, &c),
            "undo" => self.undo_cmd(sid, false),
            "redo" => self.undo_cmd(sid, true),
            "phone_send" => self.phone_send(sid, &c),
            n if n.starts_with("nc_") && COMMANDS.contains(&n) => self.nc_cmd(sid, n, &c),
            "noop" => {}
            n if COMMANDS.contains(&n) => self.act(sid, n, &c),
            other => self.notice(sid, "warn", format!("{other}: not supported")),
        }
    }

    /// The session's current tab (mutably).
    pub fn tab_mut(&mut self, sid: &str) -> Option<&mut tab::Tab> {
        self.sessions.get_mut(sid).map(|s| s.tab_mut())
    }

    pub fn tab(&self, sid: &str) -> Option<&tab::Tab> {
        self.sessions.get(sid).map(|s| s.tab())
    }
}

#[cfg(test)]
mod tests;

/// Places and the trash view: a tab's folder that is no folder on disk.
pub fn is_virtual(p: &Path) -> bool {
    places::is_places(p) || trash::is_trash(p)
}
