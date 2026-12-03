//! `[sort]` (157): a sort per folder, Downloads' built in, and where a
//! sort changed with `,` is kept.

use serde::{Deserialize, Serialize};

use super::{Groups, Linemode, Remember, SortBy};

/// `[sort]`: sorts per folder; a folder without one sorts as `[mgr]` says.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Sort {
    /// Where a sort you change with `,` (or the View menu) is kept for its
    /// folder: Files' state (`sort.json`, kept across restarts) or this
    /// run only. "Back to this folder's default" drops it.
    pub remember: Remember,
    /// Sorts per folder, the first that matches wins; setting the list
    /// replaces the default (Downloads newest first by when its files
    /// arrived, grouped by date).
    pub folder: Vec<FolderSort>,
}

impl Default for Sort {
    fn default() -> Self {
        Sort {
            remember: Remember::State,
            folder: vec![FolderSort::downloads()],
        }
    }
}

/// One folder's sort; what it leaves out comes from `[mgr]`.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderSort {
    /// An XDG user dir's name (`download`, `documents`, `pictures`,
    /// `music`, `videos`, `desktop`), `~/…` or an absolute path.
    pub path: String,
    #[serde(default)]
    pub by: Option<SortBy>,
    /// The other way round (`true` with a time: newest first).
    #[serde(default)]
    pub reverse: Option<bool>,
    /// Folders before files (inside each date group when grouped).
    #[serde(default)]
    pub dir_first: Option<bool>,
    #[serde(default)]
    pub linemode: Option<Linemode>,
    /// Date groups (`date`) while sorted by a time.
    #[serde(default)]
    pub groups: Option<Groups>,
    /// The rule holds in the folder's subfolders too.
    #[serde(default)]
    pub subfolders: bool,
}

impl FolderSort {
    /// The built-in rule: Downloads newest first by birth time, grouped.
    pub fn downloads() -> FolderSort {
        FolderSort {
            path: "download".into(),
            by: Some(SortBy::Btime),
            reverse: Some(true),
            dir_first: Some(false),
            linemode: Some(Linemode::Btime),
            groups: Some(Groups::Date),
            subfolders: false,
        }
    }
}
