//! The key table: yazi's `keymap-default.toml` (26.9.1, MIT, vendored
//! unchanged in `keymap/`; a yazi update is a diff of that file), plus
//! Files' own pick keys, with the config's `[keymap]` merged in yazi's way
//! (`keymap` replaces a layer, `prepend_keymap` wins over it,
//! `append_keymap` comes last, the first binding of a key sequence counts).
//! Every command is either run by the service, run by the window, or on the
//! short "not supported" list (shown in help); `tests` fail on anything else.

mod support;

use std::collections::BTreeMap;

use serde::Deserialize;
use spectra_files_core::config::{
    KeyEntry, KeymapConfig,
    keymap::{LAYERS, OWN_LAYERS},
};
use spectra_files_core::protocol::Binding;

pub use support::{Where, classify, window_commands};

/// yazi's default keymap, as shipped by yazi.
pub const YAZI_DEFAULT: &str = include_str!("../../keymap/yazi-keymap-default.toml");

#[derive(Deserialize)]
struct Layer {
    keymap: Vec<KeyEntry>,
}

/// The defaults by layer.
pub fn defaults() -> BTreeMap<String, Vec<KeyEntry>> {
    let all: BTreeMap<String, Layer> =
        toml::from_str(YAZI_DEFAULT).expect("the vendored keymap parses");
    let mut out: BTreeMap<String, Vec<KeyEntry>> =
        all.into_iter().map(|(k, v)| (k, v.keymap)).collect();
    let mgr = out.entry("mgr".into()).or_default();
    mgr.splice(0..0, first());
    mgr.extend(own());
    out.entry("input".into()).or_default().extend(own_input());
    out.insert("list".into(), list());
    out
}

fn entry(on: &[&str], run: &str, desc: &str) -> KeyEntry {
    KeyEntry {
        on: on.iter().map(|s| s.to_string()).collect(),
        run: vec![run.into()],
        desc: desc.into(),
    }
}

/// Files' own keys that win over yazi's (153 undo): vim's `u` (free in
/// yazi's mgr layer) and Ctrl+r, which yazi uses for "invert selection";
/// that moves to Alt+r (`own`). A config gets yazi's back with
/// `[keymap.mgr] prepend_keymap = [{ on = "<C-r>", run = "toggle_all" }]`.
fn first() -> Vec<KeyEntry> {
    vec![
        entry(&["u"], "undo", "Undo the last file operation"),
        entry(&["<C-r>"], "redo", "Redo the last undone file operation"),
    ]
}

/// Files' own keys (free in yazi's defaults): a pick's (a file dialog for
/// another app), and places and servers (155).
fn own() -> Vec<KeyEntry> {
    vec![
        entry(
            &["g", "p"],
            "places",
            "Go to Places (devices, servers); there d hides a row, x forgets a recent server, . shows hidden rows",
        ),
        entry(&["g", "n"], "connect", "Connect to a server"),
        entry(
            &["<C-l>"],
            "goto",
            "Type or paste a location (the path bar): a path, a file, a server address",
        ),
        entry(
            &["<A-r>"],
            "toggle_all",
            "Invert selection of all files (yazi's Ctrl+r, which is redo here)",
        ),
        entry(&["M"], "mount", "Mount the hovered device"),
        entry(
            &["U"],
            "unmount",
            "Unmount the device (or the one this folder is on)",
        ),
        entry(
            &["E"],
            "eject",
            "Eject the device (or the one this folder is on)",
        ),
        entry(&["R"], "reconnect", "Connect to the server again now"),
        entry(
            &["b"],
            "pin",
            "Pin the hovered server to Places (elsewhere: the hovered folder); again: unpin",
        ),
        entry(
            &["g", "r"],
            "sudo",
            "Open the hovered server or this folder as root (sudo); in a root folder: without",
        ),
        entry(
            &["<C-Enter>"],
            "pick_accept",
            "Pick: choose the selection or this folder; save: save the file where it is",
        ),
        entry(&["F"], "pick_filter", "Pick: the next file type (open)"),
        entry(
            &["C"],
            "pick_choice",
            "Pick: the app's options (Enter changes one)",
        ),
    ]
}

/// Files' own input keys (free in yazi's): the clipboard as a desktop
/// field takes it, and Tab's folder completions (the path bar, `g <Space>`).
fn own_input() -> Vec<KeyEntry> {
    let paste = "Paste the clipboard at the cursor";
    vec![
        entry(&["<C-v>"], "paste --before", paste),
        entry(&["<C-V>"], "paste --before", paste),
        entry(&["<S-Insert>"], "paste --before", paste),
        entry(
            &["<Tab>"],
            "complete",
            "Complete the folder name (again: the next one)",
        ),
    ]
}

/// Files' own `list` layer: every list overlay moves like the main view
/// (help, tasks, pick, confirm; the which popup takes the moves only). A
/// key its yazi layer binds stays that layer's.
fn list() -> Vec<KeyEntry> {
    vec![
        entry(&["k"], "arrow prev", "Previous line"),
        entry(&["j"], "arrow next", "Next line"),
        entry(&["<Up>"], "arrow prev", "Previous line"),
        entry(&["<Down>"], "arrow next", "Next line"),
        entry(&["<C-p>"], "arrow prev", "Previous line"),
        entry(&["<C-n>"], "arrow next", "Next line"),
        entry(&["g", "g"], "arrow top", "Go to the top"),
        entry(&["G"], "arrow bot", "Go to the bottom"),
        entry(&["<C-u>"], "arrow -50%", "Move up half a page"),
        entry(&["<C-d>"], "arrow 50%", "Move down half a page"),
        entry(&["<C-b>"], "arrow -100%", "Move up one page"),
        entry(&["<C-f>"], "arrow 100%", "Move down one page"),
        entry(&["<PageUp>"], "arrow -100%", "Move up one page"),
        entry(&["<PageDown>"], "arrow 100%", "Move down one page"),
        entry(&["/"], "find", "Search the list"),
        entry(&["n"], "find_arrow", "Next match"),
        entry(&["N"], "find_arrow --previous", "Previous match"),
    ]
}

/// The table the window gets.
pub fn merged(cfg: &KeymapConfig) -> BTreeMap<String, Vec<Binding>> {
    let mut defs = defaults();
    let mut out = BTreeMap::new();
    for layer in LAYERS.iter().chain(&OWN_LAYERS) {
        let mine = cfg.layer(layer).cloned().unwrap_or_default();
        let base = mine
            .keymap
            .clone()
            .unwrap_or_else(|| defs.remove(*layer).unwrap_or_default());
        let mut seen: Vec<Vec<String>> = Vec::new();
        let mut list = Vec::new();
        for e in mine
            .prepend_keymap
            .iter()
            .chain(&base)
            .chain(&mine.append_keymap)
        {
            if seen.contains(&e.on) {
                continue;
            }
            seen.push(e.on.clone());
            if e.run.iter().all(|r| r.trim() == "noop") {
                continue;
            }
            let unsupported = e.run.iter().find_map(|r| match classify(layer, r) {
                Where::Unsupported(why) => Some(why.to_string()),
                _ => None,
            });
            list.push(Binding {
                on: e.on.clone(),
                run: e.run.clone(),
                desc: e.desc.clone(),
                unsupported,
            });
        }
        out.insert(layer.to_string(), list);
    }
    out
}

#[cfg(test)]
mod tests;

/// The table and the window's commands as one JSON document (`spectra-files
/// keymap`; the keys test's fixture).
pub fn json(cfg: &KeymapConfig) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "layers": merged(cfg),
        "window": window_commands(),
        // What the service runs (the window's mouse sends only these).
        "service": crate::manager::COMMANDS,
    }))
    .unwrap_or_default()
}
