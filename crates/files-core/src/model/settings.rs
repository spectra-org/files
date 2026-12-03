use serde::{Deserialize, Serialize};

/// The settings page (156): every setting's value and where it comes from.
/// Read only: the file may be Nix's, so the window never edits it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// The file read, "" without one (the defaults).
    pub file: String,
    /// `files.toml` (Files' own) | `config.toml` (its `[files]` table) | `none`.
    pub kind: String,
    /// The file is in the Nix store (home-manager's `programs.spectra.files.settings`).
    pub nix: bool,
    /// The file can be written (false for Nix's).
    pub writable: bool,
    pub rows: Vec<Setting>,
}

/// One setting, `mgr.sort_by`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    pub key: String,
    pub value: String,
    /// Set in the file; false: the default.
    pub set: bool,
}
