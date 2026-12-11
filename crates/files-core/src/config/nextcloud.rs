//! `[nextcloud]`: what Files shows of Nextcloud sync in its synced folders:
//! Spectra's sync service (174) when it answers, else the official desktop
//! client (179). Nothing at all while neither answers; the login is the
//! service's shared account (or the client's), never here.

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
    /// files.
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

#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Nextcloud {
    /// Which files in a synced folder carry a badge on their icon.
    pub emblems: Emblems,
    /// The official Nextcloud desktop client's name, used while Spectra's
    /// sync service does not answer: its socket is
    /// `$XDG_RUNTIME_DIR/<client>/socket` (a branded client has its own
    /// name). Read when Files' service starts.
    pub client: String,
}

impl Default for Nextcloud {
    fn default() -> Self {
        Nextcloud {
            emblems: Emblems::default(),
            client: "Nextcloud".into(),
        }
    }
}
