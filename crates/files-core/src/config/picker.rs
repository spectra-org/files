//! `[picker]`: the file chooser (the FileChooser portal's picker window).

use serde::{Deserialize, Serialize};

use super::PickRemember;

/// `[picker]`: the file chooser for other apps (Open and Save dialogs).
#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Picker {
    /// Where a picker opens when the app names no folder: the folder you
    /// last picked in from the same app (`app`: its portal id, else its
    /// window class; an app seen first opens where any app last picked),
    /// from any app (`shared`), or home (`off`). Kept in Files' state
    /// (`picks.json`).
    pub remember: PickRemember,
}
