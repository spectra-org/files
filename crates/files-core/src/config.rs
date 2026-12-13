//! The files config: files.toml's keys, or the `[files]` table of Spectra's
//! config.toml (`file` says which). Names and defaults follow yazi
//! (`yazi-default.toml` 26.9.1) where yazi has the same setting.

pub mod file;
pub mod keymap;
pub mod nextcloud;
pub mod notify;
pub mod open;
pub mod places;
mod validate;
pub mod zoxide;

use serde::{Deserialize, Serialize};

pub use file::{Source, load, source};
pub use keymap::{KeyEntry, KeymapConfig, LayerKeys};
pub use nextcloud::{Emblems, Nextcloud};
pub use notify::Notify;
pub use open::{OpenConfig, OpenRule, Opener, default_openers, default_rules};
pub use places::{Bookmark, Places, Remote, Server, SshHosts};
pub use zoxide::Zoxide;

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($v:ident => $s:literal),+ $(,)? } default $d:ident) => {
        $(#[$m])*
        #[derive(Deserialize, Serialize, schemars::JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $(
                #[serde(rename = $s)]
                $v,
            )+
        }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s,)+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)+ _ => None }
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::$d
            }
        }
    };
}

str_enum!(
    /// How the list is sorted (yazi's `sort_by`).
    SortBy { None => "none", Mtime => "mtime", Btime => "btime", Extension => "extension", Alphabetical => "alphabetical", Natural => "natural", Size => "size", Random => "random" } default Alphabetical
);
str_enum!(
    /// What a row shows at its end (yazi's `linemode`).
    Linemode { None => "none", Size => "size", Btime => "btime", Mtime => "mtime", Permissions => "permissions", Owner => "owner" } default None
);
str_enum!(
    /// Whether yazi's own config (`~/.config/yazi`) is read too: `off`
    /// only so far (`read` comes later).
    YaziConfig { Off => "off" } default Off
);
str_enum!(
    /// What a screen share shows of the window: everything but the
    /// preview pane's content (not rendered at all), or all.
    Sharing { Hide => "hide", Shown => "shown" } default Hide
);
str_enum!(
    /// How the window is placed: opened at its size so Hyprland floats and
    /// centres it, left to Hyprland (tiled), or to the user's rules.
    WindowPlace { Float => "float", Tile => "tile", Rules => "rules" } default Float
);
str_enum!(
    /// Closing hides the window (the process stays) or ends the app.
    Close { Hide => "hide", Quit => "quit" } default Hide
);
str_enum!(
    /// The window's title bar and buttons (179 WC1): `auto` draws the
    /// window's own minimize, maximize and close in its header on a
    /// floating desktop (KDE, GNOME) and nothing on a tiling one (Hyprland,
    /// sway, niri, river); `app` always the window's own buttons (no
    /// desktop title bar); `system` the desktop's title bar; `none`
    /// neither (the header still moves the window, the edges resize).
    Decorations { Auto => "auto", App => "app", System => "system", None => "none" } default Auto
);
str_enum!(
    /// Date groups (157): a label row before each day, week, month or
    /// year while the list is sorted by a time.
    Groups { Off => "off", Date => "date" } default Off
);
str_enum!(
    /// Where a sort changed with `,` is kept: Files' state (across
    /// restarts) or until the service stops.
    Remember { State => "state", Session => "session" } default State
);

str_enum!(
    /// Where a picker opens next time (158): the folder you last picked in
    /// from the same app, from any app, or never remembered (the app's
    /// folder, else home).
    PickRemember { App => "app", Shared => "shared", Off => "off" } default App
);

pub mod sort;
pub use sort::{FolderSort, Sort};
pub mod picker;
pub use picker::Picker;

/// `[mgr]`: the list, as yazi's section of the same name.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Mgr {
    /// The widths of the parent, current and preview columns.
    pub ratio: Vec<u32>,
    pub sort_by: SortBy,
    /// Upper and lower case sort apart.
    pub sort_sensitive: bool,
    /// The other way round.
    pub sort_reverse: bool,
    /// Folders before files.
    pub sort_dir_first: bool,
    pub linemode: Linemode,
    /// Show dotfiles.
    pub show_hidden: bool,
    /// Show a link's target in the status line.
    pub show_symlink: bool,
    /// Rows kept between the cursor and the list's edge.
    #[schemars(range(max = 50))]
    pub scrolloff: u32,
    /// Date groups where no folder sort says (`[[sort.folder]]`).
    pub groups: Groups,
}

impl Default for Mgr {
    fn default() -> Self {
        Self {
            ratio: vec![1, 4, 3],
            sort_by: SortBy::Alphabetical,
            sort_sensitive: false,
            sort_reverse: false,
            sort_dir_first: true,
            linemode: Linemode::None,
            show_hidden: false,
            show_symlink: true,
            scrolloff: 5,
            groups: Groups::Off,
        }
    }
}

/// `[tasks]`: how many file operations run at once (yazi's `file_workers`).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Tasks {
    #[schemars(range(min = 1, max = 16))]
    pub file_workers: u32,
}

impl Default for Tasks {
    fn default() -> Self {
        Self { file_workers: 3 }
    }
}

/// `[modes]`: what a screen share shows.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Modes {
    pub sharing: Sharing,
}

/// `[window]`: the window, its own Quickshell process like the music app.
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct WindowConfig {
    pub window: WindowPlace,
    pub close: Close,
    pub decorations: Decorations,
}

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Use the files app (on where it is installed unless set).
    pub enable: bool,
    /// Whether `enable` was in the file (read, never written).
    #[serde(skip)]
    #[schemars(skip)]
    pub enable_set: bool,
    pub yazi_config: YaziConfig,
    /// The terminal that runs blocking openers (`block = true`, e.g.
    /// `$EDITOR`): its argv, the command follows.
    pub terminal: Vec<String>,
    pub mgr: Mgr,
    /// Named openers, yazi's `[opener]` (`edit`, `open`, `reveal`, `play`,
    /// `extract`); a name set here replaces the default's list.
    pub opener: std::collections::BTreeMap<String, Vec<Opener>>,
    pub open: OpenConfig,
    pub tasks: Tasks,
    pub keymap: KeymapConfig,
    pub modes: Modes,
    pub window: WindowConfig,
    pub places: Places,
    pub remote: Remote,
    pub notify: Notify,
    pub zoxide: Zoxide,
    pub sort: Sort,
    pub picker: Picker,
    pub nextcloud: Nextcloud,
    /// Folder icons of your own: a folder name (`vendor`) or path
    /// (`~/Notes`) → a Material Symbols name (`inventory_2`, `edit_note`).
    pub icons: std::collections::BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enable: false,
            enable_set: false,
            yazi_config: YaziConfig::Off,
            terminal: vec!["xdg-terminal-exec".into()],
            mgr: Mgr::default(),
            opener: Default::default(),
            open: OpenConfig::default(),
            tasks: Tasks::default(),
            keymap: KeymapConfig::default(),
            modes: Modes::default(),
            window: WindowConfig::default(),
            places: Places::default(),
            remote: Remote::default(),
            notify: Notify::default(),
            zoxide: Zoxide::default(),
            sort: Sort::default(),
            picker: Picker::default(),
            nextcloud: Nextcloud::default(),
            icons: Default::default(),
        }
    }
}

impl Config {
    /// The openers by name: the defaults, with the config's names replacing theirs.
    pub fn openers(&self) -> std::collections::BTreeMap<String, Vec<Opener>> {
        let mut all = default_openers();
        for (k, v) in &self.opener {
            all.insert(k.clone(), v.clone());
        }
        all
    }
}

#[cfg(test)]
mod tests;
