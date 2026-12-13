//! "Send to <phone>" (shell decision 170, PF1): `phone_send [id]` sends the
//! selection (else the hovered file) to a phone in reach as a task. One
//! phone: that one; several: the one named, else "Send to:" asks. Folders
//! are left out: KDE Connect's share plugin sends files.

use std::path::PathBuf;

use spectra_files_core::model::{Ask, Phone};

use super::cmd::Cmd;
use super::{Manager, Then};
use crate::tasks::Job;

impl Manager {
    /// The phone adapter's list changed: the menu's items follow.
    pub fn phones_now(&mut self, list: Vec<Phone>) {
        if self.phones != list {
            self.phones = list;
            self.out.dirty.extend(self.sessions.keys().cloned());
        }
    }

    pub(super) fn phone_send(&mut self, sid: &str, c: &Cmd) {
        if self.phones.is_empty() {
            self.notice(sid, "warn", "No phone in reach (Spectra Connect)");
            return;
        }
        let Some(t) = self.tab_mut(sid) else { return };
        let all = t.targets();
        let files: Vec<PathBuf> = all
            .iter()
            .filter(|p| crate::fs::stat(p).is_ok_and(|e| !e.dir))
            .cloned()
            .collect();
        if files.is_empty() {
            let why = if all.is_empty() {
                "Nothing to send"
            } else {
                "Folders can't be sent to a phone, only files"
            };
            self.notice(sid, "warn", why);
            return;
        }
        if files.len() < all.len() {
            let n = all.len() - files.len();
            self.notice(
                sid,
                "info",
                format!("{n} folder{} left out: only files go to a phone", plural(n)),
            );
        }
        let named = c.arg(0).map(str::to_string);
        let phone = match named {
            Some(id) => match self.phones.iter().find(|p| p.id == id) {
                Some(p) => p.clone(),
                None => {
                    self.notice(sid, "warn", "That phone is not in reach");
                    return;
                }
            },
            None if self.phones.len() == 1 => self.phones[0].clone(),
            None => {
                let phones = self.phones.clone();
                let options = phones.iter().map(|p| p.name.clone()).collect();
                let id = self.ask_id();
                let then = Then::PhoneSend {
                    paths: files,
                    phones,
                };
                self.ask(sid, id, then, |id| Ask::Pick {
                    id,
                    title: "Send to:".into(),
                    options,
                    icon: "smartphone".into(),
                });
                return;
            }
        };
        self.phone_job(phone, files);
    }

    /// The task that hands the files to the connect app.
    pub(super) fn phone_job(&mut self, phone: Phone, paths: Vec<PathBuf>) {
        let Some(socket) = self.connect_socket.clone() else {
            return;
        };
        self.out.jobs.push(Job::PhoneSend {
            socket,
            bus: self.kde_bus.clone(),
            device: phone.id,
            name: phone.name,
            paths,
        });
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
