//! Nextcloud sync as Files sees it. Spectra's sync service (174): its
//! socket (`link`, the adapter), what it last said (`Nc`: the folder pairs,
//! the per-path states of the folders on screen, the account), and the
//! shared account's app password for GVfs (`secret`). The official desktop
//! client (179) is the second adapter (`client`); `port` is what both
//! answer. Pure and sync except the links and `secret`. Nothing at all
//! while neither answers.

pub mod client;
pub mod link;
pub mod port;
pub mod secret;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use spectra_files_core::config::Emblems;
use spectra_nextcloud_core::model::{
    FolderState, NextcloudState, PairState, PathState, SkippedFolder,
};
use spectra_nextcloud_core::protocol::{ClientMsg, ServerMsg};

/// What the link says to the core.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Connected (the service's `hello` came).
    Up,
    Msg(Box<ServerMsg>),
    /// Gone (or never there).
    Down,
}

/// Where a local path is: its folder pair and the path on the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Place<'a> {
    pub folder: &'a FolderState,
    /// From the user's root on the server (`/Documents/a.txt`).
    pub remote: String,
    /// Relative to the pair (`a.txt`; empty for the pair itself).
    pub rel: PathBuf,
}

/// What a command's answer is for (by its `seq`).
#[derive(Clone, Debug, PartialEq)]
pub struct Waiting {
    pub sid: String,
    pub what: Want,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// A public link to the clipboard (Copy share link).
    ShareLink {
        name: String,
    },
    /// The internal link to the clipboard.
    InternalLink,
    /// The internal link opened in the browser.
    Browser,
    /// The share overlay's list (after an action).
    Shares,
    Versions,
    /// A version's copy, opened when it came.
    VersionOpen,
    VersionRestore,
    Activity,
    Resolve {
        next: bool,
    },
    SyncNow,
    /// Pause (or resume) a pair.
    Pause {
        resume: bool,
    },
    AddFolder,
    /// The account's WebDAV address (Places' account row).
    Browse,
    /// What skipping a folder does here, for its confirmation (180).
    SkipPreview {
        folder: String,
        path: String,
        remote: String,
    },
    SkipFolder,
    /// A skipped folder's size on the server (its parent's `subfolders`),
    /// for "Sync this folder again…"'s confirmation.
    UnskipSize {
        folder: String,
        path: String,
        remote: String,
    },
    UnskipFolder,
}

#[derive(Default)]
pub struct Nc {
    /// The service answers.
    pub up: bool,
    /// Its last `state` (`None`: none yet).
    pub state: Option<NextcloudState>,
    /// The followed folders' entries that are not plainly synced, by name.
    dirs: HashMap<PathBuf, HashMap<String, (PathState, bool)>>,
    /// The folders asked for (`paths`).
    followed: Vec<String>,
    next_seq: u64,
    pub waiting: HashMap<u64, Waiting>,
    /// Commands for the link, sent after every input.
    pub outbox: Vec<ClientMsg>,
    /// Bumped whenever a row's state may have changed.
    pub rev: u64,
    /// The account's WebDAV address (`davs://user@host/remote.php/dav/files/user/`).
    pub browse: Option<String>,
}

/// The worst first, as the service orders a folder's states.
fn path_state_of(p: PairState) -> Option<PathState> {
    match p {
        PairState::Idle => Some(PathState::Synced),
        PairState::Pending => Some(PathState::Pending),
        PairState::Syncing => Some(PathState::Syncing),
        PairState::Conflict => Some(PathState::Conflict),
        PairState::Error | PairState::Signin => Some(PathState::Error),
        PairState::Paused => None,
    }
}

pub fn path_state_str(s: PathState) -> &'static str {
    match s {
        PathState::Synced => "synced",
        PathState::Pending => "pending",
        PathState::Syncing => "syncing",
        PathState::Error => "error",
        PathState::Conflict => "conflict",
    }
}

pub fn pair_state_str(s: PairState) -> &'static str {
    match s {
        PairState::Idle => "idle",
        PairState::Paused => "paused",
        PairState::Pending => "pending",
        PairState::Syncing => "syncing",
        PairState::Conflict => "conflict",
        PairState::Error => "error",
        PairState::Signin => "signin",
    }
}

impl Nc {
    /// A command for the service, its answer kept for `sid`.
    pub fn request(&mut self, sid: &str, what: Want, make: impl FnOnce(u64) -> ClientMsg) {
        self.next_seq += 1;
        let seq = self.next_seq;
        self.waiting.insert(
            seq,
            Waiting {
                sid: sid.into(),
                what,
            },
        );
        self.outbox.push(make(seq));
    }

    pub fn folders(&self) -> &[FolderState] {
        self.state.as_ref().map_or(&[], |s| s.folders.as_slice())
    }

    /// The service answers and has a signed-in account.
    pub fn signed_in(&self) -> bool {
        self.up
            && self
                .state
                .as_ref()
                .and_then(|s| s.account.as_ref())
                .is_some_and(|a| a.view.login == "ok")
    }

    /// The server has the activity app.
    pub fn activity(&self) -> bool {
        self.state
            .as_ref()
            .and_then(|s| s.account.as_ref())
            .is_some_and(|a| a.activity)
    }

    /// The pair `path` is in (the deepest), with its path on the server.
    pub fn place(&self, path: &Path) -> Option<Place<'_>> {
        if !self.up {
            return None;
        }
        let f = self
            .folders()
            .iter()
            .filter(|f| !f.id.is_empty() && path.starts_with(&f.id))
            .max_by_key(|f| f.id.len())?;
        let rel = path.strip_prefix(&f.id).ok()?.to_path_buf();
        let base = f.remote.trim_end_matches('/');
        let remote = if rel.as_os_str().is_empty() {
            if base.is_empty() {
                "/".into()
            } else {
                base.into()
            }
        } else {
            format!("{base}/{}", rel.to_string_lossy())
        };
        Some(Place {
            folder: f,
            remote,
            rel,
        })
    }

    /// The skipped folder (180) `p` is or is inside, with whether it is
    /// `p` itself.
    pub fn skipped_at<'a>(&self, p: &Place<'a>) -> Option<(&'a SkippedFolder, bool)> {
        p.folder.skipped_folders.iter().find_map(|s| {
            let at = Path::new(s.path.trim_matches('/'));
            p.rel.starts_with(at).then(|| (s, p.rel == at))
        })
    }

    /// A pair's own folder's state as a row shows it (`None`: `path` is no
    /// pair's folder).
    pub fn root_state(&self, path: &Path) -> Option<&'static str> {
        if !self.up {
            return None;
        }
        let f = self.folders().iter().find(|f| Path::new(&f.id) == path)?;
        Some(match path_state_of(f.state) {
            _ if f.paused => "paused",
            Some(s) => path_state_str(s),
            None => "paused",
        })
    }

    /// The state of `name` in `dir` as a row shows it: `None` outside every
    /// pair. A pair's own folder (listed in its parent) takes the pair's.
    pub fn state_of(&self, dir: &Path, name: &str) -> Option<(String, bool)> {
        if !self.up {
            return None;
        }
        if let Some(s) = self.root_state(&dir.join(name)) {
            return Some((s.into(), false));
        }
        let p = self.place(dir)?;
        if self.skipped_at(&p).is_some() {
            return None;
        }
        let child = Place {
            rel: p.rel.join(name),
            ..p
        };
        if self.skipped_at(&child).is_some() {
            return Some(("skipped".into(), false));
        }
        let (s, shared) = self
            .dirs
            .get(dir)
            .and_then(|m| m.get(name))
            .copied()
            .unwrap_or((PathState::Synced, false));
        Some((path_state_str(s).into(), shared))
    }

    /// The folders to follow now (those on screen inside a pair); a
    /// `paths` goes out when they changed.
    pub fn follow(&mut self, dirs: &[PathBuf]) {
        if !self.up {
            return;
        }
        let mut want: Vec<String> = dirs
            .iter()
            .filter(|d| self.place(d).is_some())
            .map(|d| d.to_string_lossy().into_owned())
            .collect();
        want.sort();
        want.dedup();
        if want == self.followed {
            return;
        }
        self.dirs
            .retain(|d, _| want.iter().any(|w| Path::new(w) == d));
        self.followed = want.clone();
        self.next_seq += 1;
        self.outbox.push(ClientMsg::Paths {
            seq: self.next_seq,
            dirs: want,
        });
    }

    /// The link's news; the answers to commands go back to the caller.
    pub fn event(&mut self, ev: Event) -> Option<ServerMsg> {
        let ev = match ev {
            Event::Up => Inner::Up,
            Event::Down => Inner::Down,
            Event::Msg(m) => Inner::Msg(*m),
        };
        match ev {
            Inner::Up => {
                *self = Nc {
                    up: true,
                    next_seq: self.next_seq,
                    rev: self.rev + 1,
                    ..Default::default()
                };
                self.next_seq += 1;
                self.outbox.push(ClientMsg::Hello {
                    client: "files".into(),
                });
                None
            }
            Inner::Down => {
                let rev = self.rev + 1;
                let waiting = std::mem::take(&mut self.waiting);
                *self = Nc {
                    rev,
                    next_seq: self.next_seq,
                    waiting,
                    ..Default::default()
                };
                None
            }
            Inner::Msg(ServerMsg::State { state }) => {
                let account = |s: &NextcloudState| {
                    s.account
                        .as_ref()
                        .map(|a| (a.view.url.clone(), a.user.clone(), a.view.login.clone()))
                };
                let changed_account = self.state.as_ref().map(account) != Some(account(&state));
                self.state = Some(state);
                self.rev += 1;
                if changed_account {
                    self.browse = None;
                    if self.signed_in() {
                        self.request("", Want::Browse, |seq| ClientMsg::BrowseUrl { seq });
                    }
                }
                // Pairs may have come or gone: follow again.
                let followed = std::mem::take(&mut self.followed);
                let dirs: Vec<PathBuf> = followed.iter().map(PathBuf::from).collect();
                self.follow(&dirs);
                None
            }
            Inner::Msg(ServerMsg::Paths {
                dir,
                folder,
                entries,
            }) => {
                let m = if folder.is_empty() {
                    HashMap::new()
                } else {
                    entries
                        .into_iter()
                        .map(|e| (e.name, (e.state, e.shared)))
                        .collect()
                };
                self.dirs.insert(PathBuf::from(dir), m);
                self.rev += 1;
                None
            }
            Inner::Msg(ServerMsg::Hello { .. }) => None,
            Inner::Msg(ServerMsg::Bye) => {
                self.event(Event::Down);
                None
            }
            Inner::Msg(m) => Some(m),
        }
    }

    /// The emblems a row gets under `[nextcloud] emblems`.
    pub fn emblems(cfg: Emblems) -> &'static str {
        cfg.as_str()
    }

    /// The account's server and user, for Places' row (`alice@cloud.example.org`).
    pub fn account_name(&self) -> Option<String> {
        let a = self.state.as_ref()?.account.as_ref()?;
        let host = if a.view.host.is_empty() {
            a.view.url.clone()
        } else {
            a.view.host.clone()
        };
        Some(if a.user.is_empty() {
            host
        } else {
            format!("{}@{host}", a.user)
        })
    }
}

#[cfg(test)]
mod tests;

/// `Event` unboxed, for one match (lives only inside `event`).
#[allow(clippy::large_enum_variant)]
enum Inner {
    Up,
    Down,
    Msg(ServerMsg),
}
