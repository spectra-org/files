//! Who runs a command: the service (`manager::COMMANDS`), the window (keys
//! and drawing only exist there: help, the task list, the input line's vi
//! editing, the confirm and pick layers, preview scrolling), or nobody yet.

use std::collections::BTreeMap;

use crate::manager::{COMMANDS, cmd};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Service,
    Window,
    Unsupported(&'static str),
}

/// The commands the window runs, by layer (the window's keys test checks
/// that its engine has each one).
const WINDOW: &[(&str, &[&str])] = &[
    ("mgr", &["help", "tasks:show", "seek"]),
    ("tasks", &["close", "arrow", "inspect", "cancel", "help"]),
    ("pick", &["close", "arrow", "help"]),
    (
        "input",
        &[
            "close",
            "escape",
            "insert",
            "visual",
            "replace",
            "move",
            "backward",
            "forward",
            "delete",
            "yank",
            "paste",
            "undo",
            "redo",
            "casefy",
            "backspace",
            "kill",
            "recall",
            "complete",
            "select_all",
            "copy",
            "cut",
            "help",
        ],
    ),
    ("confirm", &["close", "arrow", "help"]),
    // Completions of an input that offers them (Connect to server) and a
    // password's remember choice.
    ("cmp", &["close", "arrow", "help"]),
    ("help", &["escape", "close", "arrow"]),
    // The spot's table (Tab): its rows, the next file's, a value copied.
    ("spot", &["close", "arrow", "swipe", "copy", "help"]),
    ("list", &["arrow", "find", "find_arrow"]),
];

/// Not there yet, with why (shown in help). Everything else is a bug the
/// parity test finds.
fn unsupported(layer: &str, name: &str, args: &[String]) -> Option<&'static str> {
    let first = args.first().map(String::as_str);
    Some(match (layer, name, first) {
        ("mgr", "suspend", _) => "a window has nothing to suspend to (153)",
        // yazi 26's trash plugin is Files' trash view.
        ("mgr", "plugin", Some("trash")) => return None,
        // yazi's built-in plugins Files runs itself (search, jumps).
        ("mgr", "plugin", Some("fd" | "rg" | "fzf" | "zoxide")) => return None,
        ("mgr", "plugin", _) => "Lua plugins: never (153)",
        _ => return None,
    })
}

pub fn classify(layer: &str, run: &str) -> Where {
    let c = cmd::parse(run);
    if let Some(why) = unsupported(layer, &c.name, &c.args) {
        return Where::Unsupported(why);
    }
    let window = WINDOW
        .iter()
        .find(|(l, _)| *l == layer)
        .is_some_and(|(_, cmds)| cmds.contains(&c.name.as_str()));
    // `input:close` from the cmp layer: another layer's command.
    if !window
        && let Some((l, rest)) = c.name.split_once(':')
        && WINDOW.iter().any(|(w, _)| *w == l)
        && l != layer
    {
        let tail = run.trim().strip_prefix(&c.name).unwrap_or("");
        return classify(l, &format!("{rest}{tail}"));
    }
    if window {
        Where::Window
    } else if layer == "mgr" && COMMANDS.contains(&c.name.as_str()) {
        Where::Service
    } else {
        Where::Unsupported("unknown command")
    }
}

pub fn window_commands() -> BTreeMap<String, Vec<String>> {
    WINDOW
        .iter()
        .map(|(l, c)| (l.to_string(), c.iter().map(|s| s.to_string()).collect()))
        .collect()
}
