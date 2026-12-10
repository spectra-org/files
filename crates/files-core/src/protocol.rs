//! The service protocol: line JSON over the service's Unix socket
//! (`paths::socket`), every message an object with a `type`. See
//! docs/protocol.md.
//!
//! A client says `hello` with its role: a `window` (or `cli`) of a session
//! gets everything of that session; a `host` (Spectra's daemon) gets only
//! `info` (`FilesInfo::for_host`: counts, never names).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{
    Ask, FilesInfo, Notice, PickResult, PickSpec, Rows, Settings, Spot, TaskInfo, View,
};

/// Bumped on any change a peer of another version could misread.
pub const VERSION: u32 = 1;

/// The window's own session; picks get their own ids.
pub const MAIN: &str = "main";

/// One binding as the window's key engine reads it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub on: Vec<String>,
    pub run: Vec<String>,
    #[serde(default)]
    pub desc: String,
    /// Why it does nothing yet (shown in help); `None`: it works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsupported: Option<String>,
}

/// Client → service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// `role`: window | cli | host; `session`: which manager (default main).
    Hello {
        #[serde(default)]
        client: String,
        #[serde(default)]
        role: String,
        #[serde(default)]
        session: Option<String>,
    },
    /// From a host: a screen is shared, `[modes] sharing` applies.
    Host {
        sharing: bool,
    },
    /// Commands in yazi's form (`arrow next`, `cd ~/x`), run in order; `seq`
    /// comes back as the view's `ack`.
    Run {
        seq: u64,
        run: Vec<String>,
    },
    /// How many rows the current column shows (half and full page moves).
    Viewport {
        rows: usize,
    },
    /// The answer to an `ask`: `ok` false cancels; `value` the input or the
    /// picked option's index.
    Answer {
        id: u64,
        ok: bool,
        #[serde(default)]
        value: String,
        /// The input's choice (a password's "remember"), when it had choices.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        choice: Option<usize>,
    },
    /// An input's text while typed (`live` asks: filter, find).
    Typing {
        id: u64,
        value: String,
    },
    /// Tab in an input that completes (`complete`): its text now; the
    /// completions come back as `ask_more` items.
    Complete {
        id: u64,
        value: String,
    },
    /// Start a pick session (the portal); answered `picking`, later `picked`.
    PickStart {
        spec: PickSpec,
    },
    /// End a pick from outside (the app closed its request).
    PickCancel {
        session: String,
    },
    /// The window of a session went away: a pick cancels.
    Gone,
    /// The window is shown and focused (the service tells finished tasks
    /// as notifications only when it is not).
    Focus {
        shown: bool,
        focused: bool,
    },
    Quit,
    /// A client of another build takes over: the service gives up its
    /// socket at once (its clients get `bye`), finishes its running tasks,
    /// then stops.
    Retire,
}

/// Service → client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Hello {
        version: u32,
        pid: u32,
        #[serde(default)]
        build: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        exe: String,
        /// Limited to this many folders (a live check: `SPECTRA_SANDBOX`,
        /// `SPECTRA_FILES_ROOTS`); None: not limited.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roots: Option<u32>,
    },
    /// The key table (yazi's defaults with the config's changes), by layer.
    Keymap {
        layers: BTreeMap<String, Vec<Binding>>,
    },
    View(Box<View>),
    /// The current folder's window of rows, the parent's, or the hovered
    /// folder's (preview).
    Rows {
        which: String,
        rows: Rows,
    },
    Preview(Box<Preview>),
    Tasks {
        list: Vec<TaskInfo>,
    },
    Ask(Ask),
    /// An ask that is no longer needed.
    AskDone {
        id: u64,
    },
    /// More items of a fuzzy ask, appended; `done`: the list is whole. For
    /// an input that completes (`complete`): its completions, whole.
    AskMore {
        id: u64,
        items: Vec<String>,
        done: bool,
    },
    Notice(Notice),
    /// The settings page (`settings`).
    Settings(Box<Settings>),
    /// The hovered file's facts (`spot`, yazi's Tab).
    Spot(Box<Spot>),
    /// An overlay of the Nextcloud menu (174), or its next state.
    Nextcloud(Box<crate::model::NcPanel>),
    /// An address to open in the browser (Open in browser, 174): only ever
    /// the answer to a command the user ran in this window.
    OpenUrl {
        url: String,
    },
    /// Text for the clipboard (`c c` copy path), set by the window.
    Clipboard {
        text: String,
    },
    /// The session ends (its window closes): a pick ended, or `quit`.
    Close,
    /// For hosts: counts only.
    Info(FilesInfo),
    /// `pick_start`'s answer: the session id for the picker window.
    Picking {
        session: String,
    },
    /// How a pick ended, to the one who started it.
    Picked {
        session: String,
        result: PickResult,
    },
    Error {
        message: String,
    },
    Bye,
}

/// The preview column.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    /// The hovered file's path (the window loads images itself).
    pub path: String,
    /// folder | text | image | video | pdf | archive | font | empty | file
    /// (the fallback card: type, size, mime) | error | none | place (a row
    /// of Places) | remote (a remote file not read: too big for the link)
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mime: String,
    /// Text: the first 64 kB, as lines; an archive: its paths (folders end
    /// in `/`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// Folder: its first rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Rows>,
    /// Code: `lines` again as `[class, text]` runs (`comment`, `string`,
    /// `constant`, `keyword`, `function`, `type`, `tag`, or "" plain); the
    /// window picks the Theme role.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<Vec<(String, String)>>,
    /// A picture the window shows: the file itself (an image Qt reads) or one
    /// made from it (a video's frame, a PDF's first page, an SVG, HEIC, AVIF
    /// or JXL turned PNG) in the service's runtime dir.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// Facts beside it, `[label, value]`: duration, resolution, pages, EXIF,
    /// the fallback card's type, size and mime.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meta: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// A row of Places: the device, server or place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<crate::model::Place>,
}

pub fn line<T: Serialize>(m: &T) -> String {
    let mut s = serde_json::to_string(m).unwrap_or_default();
    s.push('\n');
    s
}

#[cfg(test)]
mod tests;
