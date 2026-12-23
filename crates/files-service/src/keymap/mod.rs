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
    let input = out.entry("input".into()).or_default();
    input.splice(0..0, input_first());
    input.extend(own_input());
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
/// Ctrl+C is yazi's `close` (Ctrl+C and Ctrl+X copy and cut to the system clipboard, F3).
fn first() -> Vec<KeyEntry> {
    vec![
        entry(&["u"], "undo", "Undo the last file operation"),
        entry(&["<C-r>"], "redo", "Redo the last undone file operation"),
        // A desktop's clipboard keys (Ctrl+V is in `own`): other apps paste what Ctrl+C or
        // Ctrl+X took. Not in an input line: the `input` layer's keys edit its text.
        entry(
            &["<C-c>"],
            "yank --clipboard",
            "Copy the files, also to the system clipboard (yazi: close the tab)",
        ),
        entry(
            &["<C-x>"],
            "yank --cut --clipboard",
            "Cut the files, also to the system clipboard",
        ),
    ]
}

/// Files' own keys (free in yazi's defaults): a pick's (a file dialog for
/// another app), and places and servers.
fn own() -> Vec<KeyEntry> {
    vec![
        // Ctrl+V beside yazi's `p` (the menus show the first key): the system clipboard's files, picture or text.
        entry(
            &["<C-v>"],
            "paste",
            "Paste the files, picture or text of the system clipboard (or what y or x took)",
        ),
        entry(
            &["g", "p"],
            "places",
            "Go to Places (devices, servers); there d hides a row, x forgets a recent server, . shows hidden rows",
        ),
        entry(&["g", "n"], "connect", "Connect to a server"),
        // `g p` is Places, so not PF1's `gp`: `s` for send.
        entry(
            &["g", "s"],
            "phone_send",
            "Send the selected files to a phone in reach (Spectra Connect); several: asks which",
        ),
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
        // A desktop's Delete and Shift+Delete, as `d` and `D` (Places: hide).
        entry(&["<Delete>"], "remove", "Trash selected files"),
        entry(
            &["<S-Delete>"],
            "remove --permanently",
            "Permanently delete selected files",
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

/// Files' input keys that win over yazi's: Ctrl+A selects all
/// (yazi: the line's start, which Home and `0` still are), Ctrl+C copies a
/// selection (without one it cancels, as yazi's).
fn input_first() -> Vec<KeyEntry> {
    vec![
        entry(&["<C-a>"], "select_all", "Select all"),
        entry(
            &["<C-c>"],
            "copy",
            "Copy the selection; without one: cancel input",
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
        entry(&["<C-x>"], "cut", "Cut the selection"),
        entry(&["<C-z>"], "undo", "Undo"),
        entry(&["<C-Z>"], "redo", "Redo"),
        entry(&["<C-y>"], "redo", "Redo"),
        entry(&["<S-Left>"], "move -1 --select", "Select a character back"),
        entry(&["<S-Right>"], "move 1 --select", "Select a character on"),
        entry(&["<S-Home>"], "move bol --select", "Select to the BOL"),
        entry(&["<S-End>"], "move eol --select", "Select to the EOL"),
        entry(
            &["<C-S-Left>"],
            "backward lean --select",
            "Select back to the start of the word",
        ),
        entry(
            &["<C-S-Right>"],
            "forward lean --end-of-word --select",
            "Select on to the end of the word",
        ),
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
