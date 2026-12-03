use serde::{Deserialize, Serialize};

/// yazi's spot (`Tab`): the hovered file's facts as a table in sections
/// ("Base", "Trash", "Device"). Names and paths: the window only.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// The file it is about (the window matches the preview's facts to it).
    pub path: String,
    pub name: String,
    /// The icon's kind, as a row's.
    #[serde(default)]
    pub kind: String,
    pub sections: Vec<SpotSection>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpotSection {
    pub title: String,
    /// `[label, value]`.
    pub rows: Vec<(String, String)>,
}
