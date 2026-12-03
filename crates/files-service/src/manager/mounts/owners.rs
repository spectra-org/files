//! Who owns a file on a server, as the rows say it (`places::owners`):
//! never this computer's names for a server's ids. Per folder where it is:
//! - here, and `sudo:///`: the ids of the file system, this computer's names;
//! - root over ssh (sshfs, `idmap=none`): the server's ids, the server's
//!   names (one ssh lookup per connection);
//! - GVfs sftp: the ids from the backend (the FUSE path says the local
//!   user), the server's names; nfs: its ids as numbers; ftp and afp: the
//!   names the backend gives;
//! - any other GVfs backend (WebDAV, smb, phones…): none.
//!
//! A backend's owners come once per folder read with another listing; the
//! server's names once per connection (again after a reconnect). Until
//! they come a row shows numbers, or nothing for a backend's folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use spectra_files_core::model::Row;
use spectra_files_core::uri::Uri;

use crate::fs::{Entry, group_name, owner_name};
use crate::manager::Manager;
use crate::places::owners::{Names, Owner};
use crate::places::{MountCmd, remote};

#[derive(Default)]
pub struct Owners {
    /// A GVfs folder's owners from its backend, by file name.
    dirs: HashMap<PathBuf, HashMap<String, Owner>>,
    /// The server's names by mount folder; None: asked, not there yet.
    hosts: HashMap<PathBuf, Option<Names>>,
}

/// What the service does for the owners: list folders through the
/// `Mounts` port, look a server's names up (by mount folder).
#[derive(Debug, Default, PartialEq)]
pub struct OwnersOut {
    pub mounts: Vec<MountCmd>,
    pub lookups: Vec<(PathBuf, Uri)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ids {
    /// The file system's (`Entry::uid`).
    Stat,
    /// The backend's, through `Mounts`.
    Backend,
    /// No owner at all.
    None,
}

/// Where a folder's owners come from.
#[derive(Clone, Debug, PartialEq)]
struct Source {
    ids: Ids,
    /// The mount folder whose server names the ids (None: this computer,
    /// or numbers / the backend's own names).
    server: Option<PathBuf>,
}

/// How a folder's rows say their owners.
pub struct OwnerView<'a> {
    ids: Ids,
    /// `Stat` ids named by this computer.
    local: bool,
    dir: Option<&'a HashMap<String, Owner>>,
    names: Option<&'a Names>,
}

impl OwnerView<'_> {
    pub fn row(&self, e: &Entry) -> Row {
        let mut r = e.row_bare();
        if e.place.is_some() {
            return r;
        }
        let num = |id: u32, f: fn(&Names, u32) -> String| match self.names {
            Some(n) => f(n, id),
            None => id.to_string(),
        };
        (r.owner, r.group) = match self.ids {
            Ids::Stat if self.local => (owner_name(e.uid), group_name(e.gid)),
            Ids::Stat => (num(e.uid, Names::user), num(e.gid, Names::group)),
            Ids::Backend => match self.dir.and_then(|d| d.get(&e.name)) {
                Some(o) => (
                    Some(o.user.clone())
                        .filter(|u| !u.is_empty())
                        .or_else(|| o.uid.map(|u| num(u, Names::user)))
                        .unwrap_or_default(),
                    Some(o.group.clone())
                        .filter(|g| !g.is_empty())
                        .or_else(|| o.gid.map(|g| num(g, Names::group)))
                        .unwrap_or_default(),
                ),
                None => Default::default(),
            },
            Ids::None => Default::default(),
        };
        r
    }
}

impl Manager {
    fn owner_source(&self, dir: &Path) -> Source {
        let local = Source {
            ids: Ids::Stat,
            server: None,
        };
        if let Some(r) = self.env.sudo.as_deref()
            && let Some(i) = remote::info(r, dir)
        {
            // `sudo:///` is this computer.
            let server = (i.scheme != "sudo")
                .then(|| remote::mount_of(r, dir))
                .flatten();
            return Source {
                ids: Ids::Stat,
                server,
            };
        }
        let Some(r) = self.env.gvfs.as_deref() else {
            return local;
        };
        let Some(i) = remote::info(r, dir) else {
            return local;
        };
        let (ids, named) = match i.scheme.as_str() {
            "sftp" => (Ids::Backend, true),
            "nfs" | "ftp" | "ftps" | "afp" => (Ids::Backend, false),
            _ => (Ids::None, false),
        };
        Source {
            ids,
            server: named.then(|| remote::mount_of(r, dir)).flatten(),
        }
    }

    /// The rows of `dir` with their owners.
    pub fn owner_view(&self, dir: &Path) -> OwnerView<'_> {
        let s = self.owner_source(dir);
        OwnerView {
            local: s.server.is_none(),
            ids: s.ids,
            dir: self.owners.dirs.get(dir),
            names: s
                .server
                .as_ref()
                .and_then(|r| self.owners.hosts.get(r))
                .and_then(Option::as_ref),
        }
    }

    /// After every input: the backend's owners of folders read new, and
    /// the names of servers shown and not looked up yet.
    pub fn owners_out(&mut self) -> OwnersOut {
        let mut out = OwnersOut::default();
        let fresh = self.folders.take_fresh();
        let mut shown: Vec<PathBuf> = self
            .sessions
            .values()
            .map(|s| s.tab().cwd.clone())
            .collect();
        for d in &fresh {
            if self.owner_source(d).ids == Ids::Backend {
                out.mounts.push(MountCmd::Owners { dir: d.clone() });
            }
        }
        shown.extend(fresh);
        for d in shown {
            let Some(root) = self.owner_source(&d).server else {
                continue;
            };
            if self.owners.hosts.contains_key(&root) {
                continue;
            }
            let Some(u) = self.known.get(&root).and_then(|u| Uri::parse(u)) else {
                continue;
            };
            self.owners.hosts.insert(root.clone(), None);
            out.lookups.push((root, u.without_sudo()));
        }
        out
    }

    /// A folder's owners came: its rows again.
    pub fn owners_came(&mut self, dir: PathBuf, owners: HashMap<String, Owner>) {
        if self.owners.dirs.get(&dir) == Some(&owners) {
            return;
        }
        self.owners.dirs.insert(dir.clone(), owners);
        self.owners_changed(|cwd| cwd == dir);
    }

    /// A server's names came (None: not to be had; its ids stay numbers).
    pub fn names_came(&mut self, root: PathBuf, names: Option<Names>) {
        if !self.owners.hosts.contains_key(&root) {
            return;
        }
        self.owners
            .hosts
            .insert(root.clone(), Some(names.unwrap_or_default()));
        self.owners_changed(|cwd| cwd.starts_with(&root));
    }

    fn owners_changed(&mut self, shows: impl Fn(&Path) -> bool) {
        for s in self.sessions.values_mut() {
            let t = s.tab_mut();
            if shows(&t.cwd) {
                t.rev += 1;
            }
        }
        self.out.dirty.extend(self.sessions.keys().cloned());
    }

    /// Only for folders still cached; a server's names only while it is
    /// connected (a reconnect looks them up again).
    pub fn owners_retain(&mut self) {
        let cached = self.folders.cached();
        self.owners.dirs.retain(|d, _| cached.contains(d));
        let known = &self.known;
        self.owners.hosts.retain(|r, _| known.contains_key(r));
    }
}
