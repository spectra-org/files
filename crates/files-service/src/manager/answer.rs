//! What happens with the window's answers: an input's text, a confirm, a
//! pick of options. yazi's create and rename (with its overwrite confirm),
//! filter and find as typed.

use std::path::{Path, PathBuf};

use spectra_files_core::config::Opener;
use spectra_files_core::model::Ask;

use super::Manager;
use super::nav::{find, fit_offset};
use crate::fs;
use crate::places::{MountCmd, PasswordAsk, Reply};

#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    /// `g <Space>`, or the path bar (`bar`).
    Cd {
        bar: bool,
    },
    Filter,
    Find {
        prev: bool,
    },
    TabRename,
    Remove {
        paths: Vec<PathBuf>,
        permanently: bool,
    },
    Create {
        dir: bool,
        force: bool,
    },
    CreateOver {
        path: PathBuf,
        dir: bool,
    },
    Rename {
        from: PathBuf,
        force: bool,
    },
    RenameOver {
        from: PathBuf,
        to: PathBuf,
    },
    OpenWith {
        paths: Vec<PathBuf>,
        openers: Vec<Opener>,
        /// Commands after the openers (the trash view's restore, empty).
        extra: Vec<String>,
    },
    /// A save pick's row renamed (`r`, 158).
    SaveRename {
        from: String,
    },
    /// A save pick's "save over it?"
    SaveOver {
        paths: Vec<PathBuf>,
    },
    /// Connect to server (`g n`).
    Connect,
    /// A mount's user name, then its password.
    AuthUser {
        op: u64,
        ask: PasswordAsk,
        keep: bool,
    },
    Password {
        op: u64,
        ask: PasswordAsk,
        keep: bool,
    },
    /// A mount's question with `n` choices.
    Question {
        op: u64,
        n: usize,
    },
    /// A search's pattern (`s`, `S`).
    Search {
        via: crate::search::Via,
        args: Vec<String>,
    },
    /// A fuzzy list's choice (`z`: under `base`; `Z`: a folder).
    Jump {
        base: Option<PathBuf>,
    },
    /// "Unmount while tasks run?"
    Unmount {
        id: String,
        eject: bool,
    },
    /// "Send to:" which phone (`phone_send` with several in reach).
    PhoneSend {
        paths: Vec<PathBuf>,
        phones: Vec<spectra_files_core::model::Phone>,
    },
    /// A shell command's line (`;`, `:`).
    Shell(Box<super::shell::Pending>),
    /// A pick's extra options listed (`pick_choice`).
    Choice,
    /// "Rename n files?" and "Create n files?" after the editor.
    BulkRename {
        root: PathBuf,
        todo: Vec<(String, String)>,
    },
    BulkCreate {
        cwd: PathBuf,
        todo: Vec<(String, bool)>,
    },
    /// "Empty trash?"
    TrashEmpty,
    /// A running task's password (an archive's): `task` waits for it.
    TaskPassword {
        task: u64,
        token: u64,
    },
    /// An input of the Nextcloud menu (174).
    Nextcloud(super::nextcloud::Asked),
}

pub(super) fn overwrite(id: u64, path: &Path) -> Ask {
    Ask::Confirm {
        id,
        title: "Overwrite file?".into(),
        body: "Will overwrite the following file:".into(),
        lines: vec![path.to_string_lossy().into_owned()],
        danger: true,
        icon: String::new(),
        accept: "Overwrite".into(),
        cancel: String::new(),
    }
}

impl Manager {
    /// The text of a live input as it is typed.
    pub fn typing(&mut self, id: u64, value: &str) {
        let Some((sid, then)) = self.pending.get(&id).cloned() else {
            return;
        };
        let Some(t) = self.tab_mut(&sid) else { return };
        match then {
            Then::Filter => {
                t.filter = value.to_string();
                self.refresh_session(&sid);
            }
            Then::Find { prev } => find(t, value, prev, true),
            _ => return,
        }
        self.out.dirty.insert(sid);
    }

    pub fn answer(&mut self, id: u64, ok: bool, value: &str) {
        self.answer_with(id, ok, value, None);
    }

    /// An answer with the input's choice (a password's "remember").
    pub fn answer_with(&mut self, id: u64, ok: bool, value: &str, choice: Option<usize>) {
        let sid = self.pending.get(&id).map(|(s, _)| s.clone());
        let before = sid
            .as_deref()
            .and_then(|s| self.tab(s))
            .map(|t| t.cwd.clone());
        self.answer_one(id, ok, value, choice);
        if let Some(sid) = sid {
            self.entered(&sid, before);
        }
        self.sweep_runs();
    }

    fn answer_one(&mut self, id: u64, ok: bool, value: &str, choice: Option<usize>) {
        let Some((sid, then)) = self.pending.remove(&id) else {
            return;
        };
        match &then {
            Then::AuthUser { op, .. } | Then::Password { op, .. } | Then::Question { op, .. } => {
                self.ask_ops.remove(op);
                if !ok {
                    let op = *op;
                    self.out.mounts.push(MountCmd::Reply {
                        op,
                        reply: Reply::Abort,
                    });
                    return;
                }
            }
            Then::TaskPassword { task, token } => {
                self.task_password(*task, *token, ok.then_some(value));
                return;
            }
            _ => {}
        }
        if !self.sessions.contains_key(&sid) {
            return;
        }
        self.out.dirty.insert(sid.clone());
        let cwd = self.tab(&sid).unwrap().cwd.clone();
        match then {
            Then::Filter if !ok => {
                self.tab_mut(&sid).unwrap().filter.clear();
                self.refresh_session(&sid);
            }
            Then::Find { .. } if ok => self.tab_mut(&sid).unwrap().find = value.to_string(),
            _ if !ok => {}
            Then::Filter | Then::Find { .. } => {}
            Then::Cd { bar } => self.cd_answer(&sid, bar, value),
            Then::TabRename => {
                let v = value.trim();
                self.tab_mut(&sid).unwrap().name = (!v.is_empty()).then(|| v.to_string());
            }
            Then::Remove { paths, permanently } => self.remove_now(&sid, paths, permanently),
            Then::Create { dir, force } => {
                let v = value.trim();
                if v.is_empty() {
                    return;
                }
                let dir = dir || v.ends_with('/');
                let path = fs::normalize(&cwd.join(v));
                if path.symlink_metadata().is_ok() && !force {
                    if path.is_dir() && dir {
                        self.hover(&sid, &path);
                        return;
                    }
                    let id = self.ask_id();
                    let ask = self.replace_ask(id, &path);
                    self.ask(
                        &sid,
                        id,
                        Then::CreateOver {
                            path: path.clone(),
                            dir,
                        },
                        |_| ask,
                    );
                    return;
                }
                self.create(&sid, &path, dir);
            }
            Then::CreateOver { path, dir } => self.create(&sid, &path, dir),
            Then::Rename { from, force } => {
                let v = value.trim();
                let Some(parent) = from.parent() else { return };
                if v.is_empty() || v.contains('/') {
                    return;
                }
                let to = parent.join(v);
                if to == from {
                    return;
                }
                if to.symlink_metadata().is_ok() && !force {
                    let id = self.ask_id();
                    let ask = self.replace_ask(id, &to);
                    self.ask(
                        &sid,
                        id,
                        Then::RenameOver {
                            from,
                            to: to.clone(),
                        },
                        |_| ask,
                    );
                    return;
                }
                self.rename(&sid, &from, &to);
            }
            Then::RenameOver { from, to } => self.rename(&sid, &from, &to),
            Then::OpenWith {
                paths,
                openers,
                extra,
            } => {
                let i = value.parse::<usize>().unwrap_or(usize::MAX);
                if let Some(o) = openers.get(i) {
                    self.start_opener(&sid, &o.clone(), &paths);
                } else if let Some(cmd) = i.checked_sub(openers.len()).and_then(|j| extra.get(j)) {
                    self.run(&sid, cmd);
                }
            }
            Then::Shell(p) => self.shell_answered(&sid, value, &p),
            Then::Choice => self.choice_picked(&sid, value),
            Then::BulkRename { root, todo } => self.bulk_renamed(&sid, &root, &todo),
            Then::BulkCreate { cwd, todo } => self.bulk_created(&sid, &cwd, &todo),
            Then::TrashEmpty => self.trash_emptied(),
            // Answered above, sessions or not.
            Then::TaskPassword { .. } => {}
            Then::Nextcloud(a) => self.nc_answered(&sid, a, value),
            Then::Search { via, args } => self.search_start(&sid, via, value, args),
            Then::Jump { base } => self.jump_to(&sid, base, value),
            Then::SaveRename { from } => self.save_renamed(&sid, &from, value),
            Then::SaveOver { paths } => self.save_over(&sid, paths),
            Then::Connect => self.connect_value(&sid, value),
            Then::AuthUser { op, mut ask, keep } => {
                let anonymous = ask.anonymous && value.trim().is_empty();
                if anonymous {
                    self.out.mounts.push(MountCmd::Reply {
                        op,
                        reply: Reply::Password {
                            user: None,
                            domain: None,
                            password: Default::default(),
                            anonymous: true,
                        },
                    });
                    return;
                }
                ask.user = value.trim().to_string();
                if let Some(o) = self.ops.get(&op).cloned() {
                    self.ask_secret(op, &o, ask, keep);
                }
            }
            Then::Password { op, ask, keep } => self.password_given(op, &ask, keep, value, choice),
            Then::Question { op, n } => {
                // A confirm answers yes with "" (the first choice).
                let i = value.parse::<usize>().unwrap_or(0).min(n.saturating_sub(1));
                self.out.mounts.push(MountCmd::Reply {
                    op,
                    reply: Reply::Choice(i),
                });
            }
            Then::Unmount { id, eject } => {
                if let Some(d) = self.devices.iter().find(|d| d.id == id).cloned() {
                    self.unmount(&sid, &d, eject);
                }
            }
            Then::PhoneSend { paths, phones } => {
                let i = value.parse::<usize>().unwrap_or(usize::MAX);
                if let Some(p) = phones.get(i) {
                    self.phone_job(p.clone(), paths);
                }
            }
        }
    }

    /// Reads the folder of `path` again and puts the cursor on it (in it
    /// when it is in a sub folder of the current one: on its first part).
    pub(super) fn hover(&mut self, sid: &str, path: &Path) {
        let cwd = self.tab(sid).unwrap().cwd.clone();
        let Ok(rel) = path.strip_prefix(&cwd) else {
            return;
        };
        let Some(first) = rel.components().next() else {
            return;
        };
        let name = first.as_os_str().to_string_lossy().into_owned();
        self.changed(&cwd);
        let t = self.tab_mut(sid).unwrap();
        if let Some(i) = t.items.iter().position(|e| e.name == name) {
            t.cursor = i;
            t.remember();
            fit_offset(t);
        }
    }
}
