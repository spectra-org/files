use serde::{Deserialize, Serialize};

/// A paired phone in reach that takes files (the connect app's `can.share`,
/// shell decision 170): one "Send to <name>" each in the window's menu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phone {
    /// KDE Connect's device id.
    pub id: String,
    pub name: String,
    /// phone | tablet | … (the connect app's `kind`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}
