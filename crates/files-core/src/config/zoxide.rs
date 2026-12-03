//! `[zoxide]`: how Files feeds zoxide.

use serde::{Deserialize, Serialize};

/// `[zoxide]`: yazi's zoxide plugin's setup (`Z` reads zoxide's list).
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Zoxide {
    /// Every folder you enter is added to zoxide's list (`zoxide add`),
    /// so `Z` and your shell's `z` learn from Files too.
    pub update_db: bool,
}

impl Default for Zoxide {
    fn default() -> Self {
        Zoxide { update_db: true }
    }
}
