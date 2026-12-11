//! The official Nextcloud desktop client's socket lines (179), as its
//! Dolphin and Nautilus plugins speak them (`src/gui/socketapi/socketapi.cpp`,
//! `src/common/syncfilestatus.cpp`): one command per line, `VERB:argument`;
//! several paths in one argument are split by `\x1e`.

use std::path::{Path, PathBuf};

/// A file's status as the client says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Sync,
    New,
    Ignore,
    Error,
    /// Outside every synced folder (or the client is offline).
    Nop,
}

impl Status {
    fn parse(s: &str) -> Option<Status> {
        Some(match s {
            "OK" => Status::Ok,
            "SYNC" => Status::Sync,
            "NEW" => Status::New,
            "IGNORE" => Status::Ignore,
            "ERROR" => Status::Error,
            "NOP" => Status::Nop,
            _ => return None,
        })
    }

    /// Files' row state (`Row::nc`); `None`: no state (outside).
    pub fn row(self) -> Option<&'static str> {
        match self {
            Status::Ok => Some("synced"),
            Status::Sync | Status::New => Some("syncing"),
            Status::Error => Some("error"),
            Status::Ignore => Some("ignored"),
            Status::Nop => None,
        }
    }
}

/// One line from the client.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Version(String),
    /// A synced folder's root (sent on connect, and when one can sync).
    Register(PathBuf),
    Unregister(PathBuf),
    /// A path's status, answered or pushed; `shared`: the `+SWM` flag.
    Status {
        status: Status,
        shared: bool,
        path: PathBuf,
    },
    /// Everything under a root may have changed: ask again.
    UpdateView(PathBuf),
    MenuBegin,
    MenuItem {
        command: String,
        disabled: bool,
        text: String,
    },
    MenuEnd,
    /// Anything else (`SHARE:…`, `STRING:…`, errors).
    Other,
}

pub fn parse(line: &str) -> Line {
    let line = line.trim_end_matches(['\r', '\n']);
    let (verb, arg) = line.split_once(':').unwrap_or((line, ""));
    let path = || PathBuf::from(arg);
    match verb {
        "VERSION" => Line::Version(arg.into()),
        "REGISTER_PATH" if !arg.is_empty() => Line::Register(path()),
        "UNREGISTER_PATH" if !arg.is_empty() => Line::Unregister(path()),
        "UPDATE_VIEW" => Line::UpdateView(path()),
        "STATUS" => {
            // The status has no ':'; the path may.
            let Some((st, p)) = arg.split_once(':') else {
                return Line::Other;
            };
            let (st, shared) = match st.strip_suffix("+SWM") {
                Some(s) => (s, true),
                None => (st, false),
            };
            match Status::parse(st) {
                Some(status) if !p.is_empty() => Line::Status {
                    status,
                    shared,
                    path: p.into(),
                },
                _ => Line::Other,
            }
        }
        "GET_MENU_ITEMS" if arg == "BEGIN" => Line::MenuBegin,
        "GET_MENU_ITEMS" if arg == "END" => Line::MenuEnd,
        "MENU_ITEM" => {
            // COMMAND:flags:text (the text may hold ':').
            let mut it = arg.splitn(3, ':');
            match (it.next(), it.next(), it.next()) {
                (Some(c), Some(f), Some(t)) if !c.is_empty() => Line::MenuItem {
                    command: c.into(),
                    disabled: f.contains('d'),
                    text: t.into(),
                },
                _ => Line::Other,
            }
        }
        _ => Line::Other,
    }
}

/// A path the line protocol can carry (no newline, no separator).
fn sendable(p: &Path) -> Option<&str> {
    p.to_str().filter(|s| !s.contains(['\n', '\r', '\x1e']))
}

/// `VERB:path` (`RETRIEVE_FILE_STATUS`, `GET_MENU_ITEMS`, a menu item's
/// command); `None` for a path the protocol cannot carry or a verb that
/// is not one word.
pub fn command(verb: &str, path: &Path) -> Option<String> {
    let ok = !verb.is_empty()
        && verb
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let p = sendable(path).filter(|_| ok)?;
    Some(format!("{verb}:{p}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_with_the_shared_flag_and_colons_in_paths() {
        assert_eq!(
            parse("STATUS:OK+SWM:/h/Docs/a:b.txt\n"),
            Line::Status {
                status: Status::Ok,
                shared: true,
                path: "/h/Docs/a:b.txt".into()
            }
        );
        assert_eq!(
            parse("STATUS:NEW:/h/Docs/n"),
            Line::Status {
                status: Status::New,
                shared: false,
                path: "/h/Docs/n".into()
            }
        );
        assert_eq!(parse("STATUS:WHAT:/x"), Line::Other);
        assert_eq!(Status::Ignore.row(), Some("ignored"));
        assert_eq!(Status::Nop.row(), None);
    }

    #[test]
    fn roots_version_and_the_menu() {
        assert_eq!(
            parse("REGISTER_PATH:/h/Nextcloud"),
            Line::Register("/h/Nextcloud".into())
        );
        assert_eq!(
            parse("UNREGISTER_PATH:/h/Nextcloud"),
            Line::Unregister("/h/Nextcloud".into())
        );
        assert_eq!(
            parse("VERSION:35.0.0:1.1"),
            Line::Version("35.0.0:1.1".into())
        );
        assert_eq!(parse("GET_MENU_ITEMS:BEGIN"), Line::MenuBegin);
        assert_eq!(
            parse("MENU_ITEM:SHARE::Share options: more"),
            Line::MenuItem {
                command: "SHARE".into(),
                disabled: false,
                text: "Share options: more".into()
            }
        );
        assert_eq!(
            parse("MENU_ITEM:DISABLED:d:Resharing this file is not allowed"),
            Line::MenuItem {
                command: "DISABLED".into(),
                disabled: true,
                text: "Resharing this file is not allowed".into()
            }
        );
        assert_eq!(parse("GET_MENU_ITEMS:END"), Line::MenuEnd);
        assert_eq!(parse("SHARE_MENU_TITLE:Nextcloud"), Line::Other);
    }

    #[test]
    fn commands_carry_one_plain_path() {
        assert_eq!(
            command("RETRIEVE_FILE_STATUS", Path::new("/h/a b.txt")).as_deref(),
            Some("RETRIEVE_FILE_STATUS:/h/a b.txt\n")
        );
        assert_eq!(command("SHARE", Path::new("/h/a\nb")), None);
        assert_eq!(command("SHARE:x", Path::new("/h/a")), None, "one verb");
    }
}
