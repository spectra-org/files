//! Picking files for another app: what the FileChooser portal (OpenFile,
//! SaveFile, SaveFiles) asks and what goes back. A pick is a session of the
//! manager like the window's own, with its own tabs; the chosen paths go
//! only to the one who asked.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickKind {
    /// OpenFile: existing files (or folders with `directory`).
    #[default]
    Open,
    /// SaveFile: one new or existing path; the file is a row you rename
    /// and move (158).
    Save,
    /// SaveFiles: several such rows (`files`), saved in one folder.
    SaveFiles,
}

/// One file type filter: a name and globs (`*.png`) or mime types.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub name: String,
    #[serde(default)]
    pub globs: Vec<String>,
    #[serde(default)]
    pub mimes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PickSpec {
    pub kind: PickKind,
    /// The dialog's title, from the app.
    #[serde(default)]
    pub title: String,
    /// The accept button's label ("Open", "Save", "Upload").
    #[serde(default)]
    pub accept: String,
    #[serde(default)]
    pub multiple: bool,
    /// Folders, not files (OpenFile `directory`).
    #[serde(default)]
    pub directory: bool,
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// Index into `filters`.
    #[serde(default)]
    pub filter: Option<usize>,
    /// Where it opens; else the last folder picked in, else home.
    #[serde(default)]
    pub folder: Option<String>,
    /// SaveFile: the suggested name.
    #[serde(default)]
    pub name: String,
    /// SaveFiles: the names that go into the chosen folder.
    #[serde(default)]
    pub files: Vec<String>,
    /// The asking app's id and window handle (`wayland:…`), for placing
    /// the window over it.
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub parent: String,
    /// The app's extra options (the portal's `choices`), as it set them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
}

/// One of an app's extra options in its dialog: a checkbox (no `options`,
/// `value` "true" or "false") or one of several (`options`: id and label).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<(String, String)>,
    /// The option's id now (a checkbox: "true" or "false").
    pub value: String,
}

impl Choice {
    pub fn checkbox(&self) -> bool {
        self.options.is_empty()
    }

    /// The next value: a checkbox flips, else the next option (wraps).
    pub fn next(&self) -> String {
        if self.checkbox() {
            return if self.value == "true" {
                "false"
            } else {
                "true"
            }
            .into();
        }
        let i = self.options.iter().position(|(id, _)| *id == self.value);
        let n = i.map_or(0, |i| (i + 1) % self.options.len());
        self.options[n].0.clone()
    }

    /// What the window shows: the option's label (a checkbox: "on"/"off").
    pub fn shown(&self) -> String {
        if self.checkbox() {
            return if self.value == "true" { "on" } else { "off" }.into();
        }
        self.options
            .iter()
            .find(|(id, _)| *id == self.value)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| self.value.clone())
    }
}

/// What the window shows of a pick.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PickInfo {
    pub kind: PickKind,
    pub title: String,
    pub accept: String,
    pub multiple: bool,
    pub directory: bool,
    pub filters: Vec<String>,
    pub filter: Option<usize>,
    pub name: String,
    pub app_id: String,
    /// The app's extra options with their values now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// A save pick's rows to save (158): their names, the folder they are
    /// in, and whether `x` cut them (`p` puts them where you are).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saving: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub save_dir: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub save_cut: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl PickSpec {
    pub fn info(&self, filter: Option<usize>, choices: &[Choice]) -> PickInfo {
        PickInfo {
            kind: self.kind,
            title: self.title.clone(),
            accept: self.accept.clone(),
            multiple: self.multiple,
            directory: self.directory,
            filters: self.filters.iter().map(|f| f.name.clone()).collect(),
            filter,
            name: self.name.clone(),
            app_id: self.app_id.clone(),
            choices: choices.to_vec(),
            ..Default::default()
        }
    }
}

/// How a pick ended: the chosen absolute paths (empty: cancelled).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PickResult {
    pub paths: Vec<String>,
    pub filter: Option<usize>,
    pub cancelled: bool,
    /// The extra options' ids and values (only when the app gave some).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<(String, String)>,
}
