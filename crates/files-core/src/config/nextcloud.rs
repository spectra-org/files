//! `[nextcloud]`: what Files shows of the Nextcloud sync service (174) in
//! its synced folders. Nothing at all while the service does not answer;
//! the login is the service's shared account, never here.

use serde::{Deserialize, Serialize};

/// Which files carry a badge on their icon.
#[derive(
    Deserialize, Serialize, Debug, Clone, Copy, Default, PartialEq, Eq, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Emblems {
    /// Every file in a synced folder, synced ones with a check (Nautilus).
    #[default]
    All,
    /// Only what needs you (syncing, pending, conflict, error) and shared
    /// files; the header says when the folder last synced.
    Problems,
    /// None (the menu and the details stay).
    Off,
}

impl Emblems {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Problems => "problems",
            Self::Off => "off",
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Clone, Default, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Nextcloud {
    /// Which files in a synced folder carry a badge on their icon.
    pub emblems: Emblems,
}
