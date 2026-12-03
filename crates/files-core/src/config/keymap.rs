//! `[keymap]`: yazi's keymap.toml shape per layer, so a yazi snippet pastes
//! in under `[keymap.mgr]` and so on: `keymap` replaces the defaults,
//! `prepend_keymap` goes before them (wins), `append_keymap` after.

use serde::{Deserialize, Serialize};

use super::open::one_or_many;

/// One binding.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyEntry {
    /// The keys in yazi's notation (`g`, `<C-a>`, `<S-Enter>`, `<Space>`); a
    /// list is a sequence.
    #[serde(deserialize_with = "one_or_many")]
    pub on: Vec<String>,
    /// The commands, as yazi's (`arrow next`, `cd ~/Projects`); `noop`
    /// unbinds a default.
    #[serde(deserialize_with = "one_or_many")]
    pub run: Vec<String>,
    /// Shown in help and in the which popup.
    #[serde(default)]
    pub desc: String,
}

/// One layer's changes.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LayerKeys {
    /// Replaces the layer's defaults.
    pub keymap: Option<Vec<KeyEntry>>,
    /// Before the defaults: these win.
    pub prepend_keymap: Vec<KeyEntry>,
    /// After the defaults.
    pub append_keymap: Vec<KeyEntry>,
}

impl LayerKeys {
    pub fn all(&self) -> impl Iterator<Item = &KeyEntry> {
        self.keymap
            .iter()
            .flatten()
            .chain(&self.prepend_keymap)
            .chain(&self.append_keymap)
    }
}

/// Every layer of yazi's keymap.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Default, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct KeymapConfig {
    pub mgr: LayerKeys,
    pub tasks: LayerKeys,
    pub spot: LayerKeys,
    pub pick: LayerKeys,
    pub input: LayerKeys,
    pub confirm: LayerKeys,
    pub cmp: LayerKeys,
    pub help: LayerKeys,
    /// Files' own: how every list overlay (help, tasks, pick, confirm, the
    /// which popup) moves, on top of its yazi layer, which wins.
    pub list: LayerKeys,
}

/// The layer names, in yazi's order.
pub const LAYERS: [&str; 8] = [
    "mgr", "tasks", "spot", "pick", "input", "confirm", "cmp", "help",
];

/// Files' own layers, after yazi's.
pub const OWN_LAYERS: [&str; 1] = ["list"];

impl KeymapConfig {
    pub fn layer(&self, name: &str) -> Option<&LayerKeys> {
        Some(match name {
            "mgr" => &self.mgr,
            "tasks" => &self.tasks,
            "spot" => &self.spot,
            "pick" => &self.pick,
            "input" => &self.input,
            "confirm" => &self.confirm,
            "cmp" => &self.cmp,
            "help" => &self.help,
            "list" => &self.list,
            _ => return None,
        })
    }

    pub fn layers(&self) -> impl Iterator<Item = (&'static str, &LayerKeys)> {
        LAYERS
            .iter()
            .chain(&OWN_LAYERS)
            .filter_map(|l| Some((*l, self.layer(l)?)))
    }
}
