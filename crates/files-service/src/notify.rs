//! Desktop notifications (`[notify]`): the `Notifier` port, its adapter on
//! org.freedesktop.Notifications (zbus, the session bus) and a fake for
//! tests. What the manager saw comes as a `Note`; `text` makes it words,
//! without file, folder or server names while a screen is shared (as
//! previews blur).

use std::sync::{Arc, Mutex};

use spectra_files_core::config::Notify;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteKind {
    /// A drive or phone was mounted (not one Places itself is mounting).
    Mounted,
    /// Ejected or unmounted by Files: safe to remove.
    SafeToRemove,
    /// A long task finished (its kind: copy, move, delete…).
    TaskDone,
    /// A task, mount or connection failed.
    Failed,
    ServerLost,
    ServerBack,
}

/// What happened, with the name it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// A drive's, server's or task's name (left out while sharing).
    pub name: String,
    /// A task's kind, a failure's message.
    pub detail: String,
}

/// A notification as sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub summary: String,
    pub body: String,
    pub icon: String,
    /// 0 low, 1 normal, 2 critical.
    pub urgency: u8,
}

/// Whether `[notify]` lets this kind through.
pub fn allowed(n: &Note, cfg: &Notify) -> bool {
    match n.kind {
        NoteKind::Mounted => cfg.mounted,
        NoteKind::SafeToRemove => cfg.safe_to_remove,
        NoteKind::TaskDone => cfg.tasks,
        NoteKind::Failed => cfg.failed,
        NoteKind::ServerLost | NoteKind::ServerBack => cfg.servers,
    }
}

fn task_word(kind: &str) -> &str {
    match kind {
        "copy" => "Copy",
        "move" => "Move",
        "trash" => "Moving to the trash",
        "delete" => "Delete",
        "link" | "hardlink" => "Linking",
        "paste" => "Paste",
        "restore" => "Restore",
        _ => "Task",
    }
}

/// The words; `sharing`: no names.
pub fn text(n: &Note, sharing: bool) -> Sent {
    let name = if sharing || n.name.is_empty() {
        None
    } else {
        Some(n.name.as_str())
    };
    let (summary, body, icon, urgency) = match n.kind {
        NoteKind::Mounted => (
            name.map_or("A drive was mounted".into(), |x| format!("{x} mounted")),
            String::new(),
            "drive-removable-media",
            1,
        ),
        NoteKind::SafeToRemove => (
            name.map_or("Safe to remove the drive".into(), |x| {
                format!("{x} can be removed")
            }),
            "It is safe to unplug it now.".into(),
            "media-eject",
            1,
        ),
        NoteKind::TaskDone => (
            format!("{} finished", task_word(&n.detail)),
            name.map(str::to_string).unwrap_or_default(),
            "folder",
            0,
        ),
        NoteKind::Failed => (
            name.map_or("Something failed in Files".into(), |x| {
                format!("{x} failed")
            }),
            if sharing {
                String::new()
            } else {
                n.detail.clone()
            },
            "dialog-error",
            2,
        ),
        NoteKind::ServerLost => (
            name.map_or("A server stopped answering".into(), |x| {
                format!("{x} stopped answering")
            }),
            "Files connects again.".into(),
            "network-offline",
            1,
        ),
        NoteKind::ServerBack => (
            name.map_or("A server is back".into(), |x| format!("{x} is back")),
            String::new(),
            "network-server",
            0,
        ),
    };
    Sent {
        summary,
        body,
        icon: icon.into(),
        urgency,
    }
}

pub trait Notifier: Send + Sync {
    fn notify(&self, n: Sent);
}

/// For tests: keeps every notification.
#[derive(Clone, Default)]
pub struct FakeNotifier {
    pub sent: Arc<Mutex<Vec<Sent>>>,
}

impl Notifier for FakeNotifier {
    fn notify(&self, n: Sent) {
        self.sent.lock().unwrap().push(n);
    }
}

/// org.freedesktop.Notifications on the session bus: one connection, made
/// at the first notification; each notification stands alone.
#[derive(Default)]
pub struct DbusNotifier {
    conn: Arc<Mutex<Option<zbus::Connection>>>,
}

impl Notifier for DbusNotifier {
    fn notify(&self, n: Sent) {
        let conn = self.conn.clone();
        spectra_rt::spawn(async move {
            let have = conn.lock().unwrap().clone();
            let conn = match have {
                Some(c) => c,
                None => match zbus::Connection::session().await {
                    Ok(c) => {
                        *conn.lock().unwrap() = Some(c.clone());
                        c
                    }
                    Err(e) => return eprintln!("files: notifications: {e}"),
                },
            };
            let mut hints = std::collections::HashMap::<&str, zbus::Variant>::new();
            hints.insert("urgency", zbus::Variant::U8(n.urgency));
            hints.insert("desktop-entry", zbus::Variant::from("spectra-files"));
            let r = conn
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &(
                        "Spectra Files",
                        0u32,
                        n.icon.as_str(),
                        n.summary.as_str(),
                        n.body.as_str(),
                        Vec::<&str>::new(),
                        hints,
                        -1i32,
                    ),
                )
                .await;
            if let Err(e) = r {
                eprintln!("files: notification: {e}");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(kind: NoteKind, name: &str, detail: &str) -> Note {
        Note {
            kind,
            name: name.into(),
            detail: detail.into(),
        }
    }

    #[test]
    fn names_only_when_not_sharing() {
        let n = note(NoteKind::SafeToRemove, "KINGSTON", "");
        assert_eq!(text(&n, false).summary, "KINGSTON can be removed");
        let s = text(&n, true);
        assert!(!format!("{s:?}").contains("KINGSTON"));
        let t = note(
            NoteKind::TaskDone,
            "Copy secret-plan.pdf → ~/Private",
            "copy",
        );
        assert_eq!(text(&t, false).summary, "Copy finished");
        assert!(text(&t, false).body.contains("secret-plan"));
        assert!(!format!("{:?}", text(&t, true)).contains("secret"));
        let f = note(NoteKind::Failed, "nas", "/srv/secret: denied");
        assert!(!format!("{:?}", text(&f, true)).contains("secret"));
    }

    #[test]
    fn per_kind_switches() {
        let mut c = Notify::default();
        assert!(allowed(&note(NoteKind::Mounted, "", ""), &c));
        c.mounted = false;
        assert!(!allowed(&note(NoteKind::Mounted, "", ""), &c));
        c.servers = false;
        assert!(!allowed(&note(NoteKind::ServerBack, "", ""), &c));
    }
}
