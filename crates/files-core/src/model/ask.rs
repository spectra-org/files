use serde::{Deserialize, Serialize};

/// A question for the window's layers (yazi's input, confirm and pick).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Ask {
    /// An input line (`create`, `rename`, `filter`, `find`, `tab_rename`):
    /// `cursor` is where the caret starts (rename: before the extension).
    Input {
        id: u64,
        title: String,
        value: String,
        cursor: usize,
        /// Where it opens: `hovered` (rename) or `top`.
        origin: String,
        /// Every change is sent as it is typed (filter, find).
        #[serde(default)]
        live: bool,
        /// A line under the title ("No key was accepted…").
        #[serde(default, skip_serializing_if = "String::is_empty")]
        body: String,
        /// Shown in place of `body` only while the input is empty ("Up:
        /// earlier commands").
        #[serde(default, skip_serializing_if = "String::is_empty")]
        hint_empty: String,
        /// Shown in place of `body` only once the input holds a `%` (what
        /// the shell prompt's `%h` and `%s` name now).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        hint_percent: String,
        /// A password: shown as dots, never kept in the input history.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        secret: bool,
        /// Completions (yazi's cmp layer): the window shows those matching
        /// what is typed; Tab takes one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        suggest: Vec<Suggestion>,
        /// One of these goes back with the answer (`choice`), moved with
        /// the cmp layer's keys; `choice` is the default.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        choices: Vec<String>,
        #[serde(default)]
        choice: usize,
        /// What was typed here before, oldest first (Up and Down recall
        /// it): the shell prompt's, kept in Files' state. Empty: the
        /// window's own memory of this title.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        history: Vec<String>,
        /// All of `value` starts selected: typing or a paste replaces it
        /// (the path bar).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        select: bool,
        /// What Tab completes from the service (`folders`: the last part
        /// of a path; answered with `ask_more`); "": nothing.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        complete: String,
    },
    /// A yes/no question with lines (the files that go).
    Confirm {
        id: u64,
        title: String,
        #[serde(default)]
        body: String,
        lines: Vec<String>,
        /// `danger`: permanently delete.
        #[serde(default)]
        danger: bool,
        /// The icon (a FilesLook kind or Material Symbols name); "": by
        /// `danger` (delete).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        icon: String,
        /// The buttons: what yes does ("Delete", "Move to trash") and what
        /// no says; "": the window's "Yes" and "Cancel".
        #[serde(default, skip_serializing_if = "String::is_empty")]
        accept: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        cancel: String,
    },
    /// One of several (`O`: "Open with:").
    Pick {
        id: u64,
        title: String,
        options: Vec<String>,
        /// The icon (Material Symbols); "": Open with's.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        icon: String,
    },
    /// A fuzzy list to choose one from (`Z` zoxide's folders, `z` the
    /// files under the folder): the window filters it as typed, fzf style.
    /// `items` may come in parts (`ask_more`) until `done`.
    Fuzzy {
        id: u64,
        title: String,
        items: Vec<String>,
        #[serde(default)]
        done: bool,
        /// What the items are relative to ("" absolute: `Z`), shown in
        /// the head.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        base: String,
        /// The list stops at this many (0: it has no end), said in the head.
        #[serde(default)]
        max: usize,
    },
}

/// A completion for an input (Connect to server: a `~/.ssh/config` host,
/// a recent server).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    /// What goes into the input.
    pub value: String,
    /// The icon's kind (`ssh`, `recent`, `server`).
    #[serde(default)]
    pub kind: String,
    /// A caption ("~/.ssh/config", "recent").
    #[serde(default)]
    pub note: String,
}

impl Ask {
    /// A plain input line.
    pub fn input(
        id: u64,
        title: &str,
        value: String,
        cursor: usize,
        origin: &str,
        live: bool,
    ) -> Ask {
        Ask::Input {
            id,
            title: title.into(),
            value,
            cursor,
            origin: origin.into(),
            live,
            body: String::new(),
            hint_empty: String::new(),
            hint_percent: String::new(),
            secret: false,
            suggest: Vec::new(),
            choices: Vec::new(),
            choice: 0,
            history: Vec::new(),
            select: false,
            complete: String::new(),
        }
    }

    pub fn id(&self) -> u64 {
        match self {
            Ask::Input { id, .. }
            | Ask::Confirm { id, .. }
            | Ask::Pick { id, .. }
            | Ask::Fuzzy { id, .. } => *id,
        }
    }
}

/// A short message under the status line (an error, "3 files copied").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    /// info | warn | error
    pub level: String,
    pub text: String,
}
