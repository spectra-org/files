//! The Nextcloud menu's commands (174, NF1's "Nextcloud ▸" submenu): Files
//! commands a keymap can bind, each one call to the sync service for the
//! hovered file (a local path inside a synced folder, or a path on the
//! account's WebDAV in Places). No default keys. Their answers come back
//! through `answers`; the overlays they open are `panels`; Places' NEXTCLOUD
//! section is `places`. Without the service: nothing ("Nextcloud isn't
//! running").

mod answers;
mod client;
mod panels;
mod places;
mod skip;

use std::path::{Path, PathBuf};

use spectra_files_core::model::{Ask, NcRoot, NcView};
use spectra_files_core::uri::Uri;
use spectra_nextcloud_core::protocol::{ClientMsg, Target};

use super::cmd::Cmd;
use super::{Manager, Then};
use crate::nextcloud::{Want, pair_state_str};

pub use panels::PanelCtx;

/// What an input asked for the Nextcloud menu is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    SharePassword {
        id: String,
    },
    ShareExpiry {
        id: String,
    },
    ShareUser,
    /// "Sync this folder…": where (`remote` on the server).
    AddFolder {
        remote: String,
    },
    /// "Don't sync this folder…" (`unskip`: "Sync this folder again…")
    /// confirmed: the pair's id and the path in it.
    Skip {
        folder: String,
        path: String,
        unskip: bool,
    },
}

/// A file the menu acts on.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub target: Target,
    pub name: String,
    pub remote: String,
    pub local: Option<PathBuf>,
}

impl Manager {
    /// The account's WebDAV address and where a folder is on it: `None`
    /// unless `dir` is in a GVfs mount of that address.
    pub fn nc_server_path(&self, dir: &Path) -> Option<String> {
        let browse = Uri::parse(self.nc.browse.as_deref()?)?.normal();
        let here = self.location_of(dir)?.normal();
        if here.server() != browse.server() {
            return None;
        }
        let rest = here.path.strip_prefix(&browse.path)?;
        if !(rest.is_empty() || rest.starts_with('/')) {
            return None;
        }
        Some(if rest.is_empty() {
            "/".into()
        } else {
            rest.into()
        })
    }

    /// A path as the menu sees it: in a synced folder (local), else on the
    /// account's WebDAV (remote).
    pub(crate) fn nc_item(&self, path: &Path) -> Option<Item> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Some(p) = self.nc.place(path) {
            return Some(Item {
                target: Target::local(path.to_string_lossy()),
                name,
                remote: p.remote,
                local: Some(path.to_path_buf()),
            });
        }
        let dir = path.parent()?;
        let base = self.nc_server_path(dir)?;
        let remote = format!("{}/{name}", base.trim_end_matches('/'));
        Some(Item {
            target: Target::remote(remote.clone()),
            name,
            remote,
            local: None,
        })
    }

    /// The hovered file's item, else says why not.
    fn nc_hovered(&mut self, sid: &str) -> Option<Item> {
        if !self.nc.up {
            self.notice(sid, "warn", "Nextcloud isn't running");
            return None;
        }
        let path = self.tab(sid).and_then(|t| t.hovered_path());
        match path.and_then(|p| self.nc_item(&p)) {
            Some(i) => Some(i),
            None => {
                self.notice(sid, "warn", "Not in a synced Nextcloud folder");
                None
            }
        }
    }

    /// The view's part (174): the folder's pair and state, or the server.
    pub fn nc_view(&self, dir: &Path) -> Option<NcView> {
        if !self.nc.up {
            return None;
        }
        let emblems = self.cfg.nextcloud.emblems.as_str().to_string();
        if let Some(p) = self.nc.place(dir) {
            let f = p.folder;
            let skipped = self.nc.skipped_at(&p).is_some();
            let config_skips = skip::config_skips(f, &p.rel);
            return Some(NcView {
                skipped,
                config_skips,
                folder: f.name.clone(),
                remote: p.remote,
                state: if f.paused {
                    "paused".into()
                } else {
                    pair_state_str(f.state).into()
                },
                last_sync: f.last_sync,
                reason: if f.paused {
                    String::new()
                } else {
                    f.reason
                        .clone()
                        .or_else(|| f.warning.as_ref().map(|w| w.reason.clone()))
                        .unwrap_or_default()
                },
                conflicts: f.conflicts.len(),
                emblems,
                activity: self.nc.activity(),
                server: false,
                synced: Vec::new(),
                client: false,
                menu: Vec::new(),
                menu_for: String::new(),
            });
        }
        let remote = self.nc_server_path(dir)?;
        let synced = self
            .nc
            .folders()
            .iter()
            .map(|f| (f.remote.clone(), f.local.clone()))
            .collect();
        Some(NcView {
            remote,
            emblems,
            activity: self.nc.activity(),
            server: true,
            synced,
            ..Default::default()
        })
    }

    /// A row's state in `dir` (`Row::nc`, `Row::nc_shared`).
    pub fn nc_decorate(&self, dir: &Path, r: &mut spectra_files_core::model::Row) {
        if r.name.contains('/') {
            return;
        }
        if let Some((s, shared)) = self.sync().and_then(|p| p.state_of(dir, &r.name)) {
            r.nc = s;
            r.nc_shared = shared;
            return;
        }
        // On the server: a folder that is synced somewhere says its state.
        if r.dir
            && let Some(base) = self.nc_server_path(dir)
        {
            let remote = format!("{}/{}", base.trim_end_matches('/'), r.name);
            if let Some(f) = self
                .nc
                .folders()
                .iter()
                .find(|f| f.remote.trim_end_matches('/') == remote)
                && let Some((s, _)) = self
                    .nc
                    .state_of(Path::new(&f.id).parent().unwrap_or(Path::new("/")), &f.name)
            {
                r.nc = s;
            }
        }
    }

    /// `show <file>`: a Nextcloud conflict copy (by its name) opens its
    /// overlay, now or once the sync service's state came (a service just
    /// started by `spectra-files open`).
    pub(crate) fn nc_show(&mut self, sid: &str, path: &Path) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if spectra_nextcloud_core::conflict::parse(&name).is_none() {
            return;
        }
        if self.nc.place(path).is_some() {
            self.nc_conflict_cmd(sid, &Cmd::default());
        } else {
            self.nc_waiting_show = Some((sid.to_string(), path.to_path_buf()));
        }
    }

    /// The state came: a conflict `show` asked for before it.
    pub fn nc_state_came(&mut self) {
        let Some((sid, path)) = self.nc_waiting_show.take() else {
            return;
        };
        let hovered = self.tab(&sid).and_then(|t| t.hovered_path());
        if hovered.as_deref() == Some(path.as_path()) && self.nc.place(&path).is_some() {
            self.nc_conflict_cmd(&sid, &Cmd::default());
        }
    }

    /// One of `COMMANDS`.
    pub(crate) fn nc_cmd(&mut self, sid: &str, name: &str, c: &Cmd) {
        match name {
            "nc_client" => self.ncc_run(sid, c),
            "nc_close" => {
                self.nc_panels.remove(sid);
            }
            "nc_sync" => {
                // Plain outside every pair: all of them.
                let Some(folder) = self.nc_pair(sid, c, true) else {
                    return;
                };
                self.nc
                    .request(sid, Want::SyncNow, |seq| ClientMsg::SyncNow { seq, folder });
            }
            "nc_pause" | "nc_resume" => {
                let Some(Some(id)) = self.nc_pair(sid, c, false) else {
                    return;
                };
                let folder = Some(id);
                let resume = name == "nc_resume";
                self.nc.request(sid, Want::Pause { resume }, |seq| {
                    if resume {
                        ClientMsg::Resume { seq, folder }
                    } else {
                        ClientMsg::Pause { seq, folder }
                    }
                });
            }
            "nc_share" => {
                let Some(i) = self.nc_hovered(sid) else {
                    return;
                };
                let name = i.name.clone();
                self.nc
                    .request(sid, Want::ShareLink { name }, |seq| ClientMsg::ShareLink {
                        seq,
                        target: i.target,
                    });
            }
            "nc_internal_link" | "nc_browser" => {
                let i = match self.nc_panel_item(sid) {
                    Some(i) => i,
                    None => match self.nc_hovered(sid) {
                        Some(i) => i,
                        None => return,
                    },
                };
                let want = if name == "nc_browser" {
                    Want::Browser
                } else {
                    Want::InternalLink
                };
                self.nc.request(sid, want, |seq| ClientMsg::InternalLink {
                    seq,
                    target: i.target,
                });
            }
            "nc_share_options" => self.nc_share_cmd(sid, c),
            "nc_versions" => self.nc_versions_cmd(sid, c),
            "nc_activity" => self.nc_activity_cmd(sid),
            "nc_conflict" => self.nc_conflict_cmd(sid, c),
            "nc_add_folder" => self.nc_add_folder(sid),
            "nc_skip_folder" => self.nc_skip_folder(sid),
            "nc_unskip_folder" => self.nc_unskip_folder(sid),
            _ => {}
        }
    }

    /// The pair a pair command acts on: with `--hovered` the hovered row's
    /// own synced folder (its row in the parent), else the tab's pair; outside
    /// one `Some(None)` (every pair) when `all`, else says why. `None`: not
    /// to run.
    fn nc_pair(&mut self, sid: &str, c: &Cmd, all: bool) -> Option<Option<String>> {
        if !self.nc.up {
            self.notice(sid, "warn", "Nextcloud isn't running");
            return None;
        }
        let t = self.tab(sid)?;
        let id = if c.flag("hovered") {
            let p = t.hovered_path()?;
            self.nc.folders().iter().find(|f| Path::new(&f.id) == p)
        } else {
            self.nc.place(&t.cwd).map(|p| p.folder)
        }
        .map(|f| f.id.clone());
        match id {
            Some(id) => Some(Some(id)),
            None if all && !c.flag("hovered") => Some(None),
            None => {
                self.notice(sid, "warn", "Not a synced Nextcloud folder");
                None
            }
        }
    }

    /// The synced folders whose own rows are in `dir` (outside their pair).
    pub fn nc_roots(&self, dir: &Path) -> Vec<NcRoot> {
        if !self.nc.up {
            return Vec::new();
        }
        let activity = self.nc.activity();
        self.nc
            .folders()
            .iter()
            .filter(|f| Path::new(&f.id).parent() == Some(dir))
            .filter_map(|f| {
                Some(NcRoot {
                    name: Path::new(&f.id).file_name()?.to_string_lossy().into_owned(),
                    paused: f.paused,
                    activity,
                })
            })
            .collect()
    }

    /// "Sync this folder…" on a folder on the server: asks where.
    fn nc_add_folder(&mut self, sid: &str) {
        if !self.nc.up {
            self.notice(sid, "warn", "Nextcloud isn't running");
            return;
        }
        let Some(t) = self.tab(sid) else { return };
        let hovered = t.hovered().filter(|e| e.dir).map(|e| t.path_of(e));
        let cwd = t.cwd.clone();
        let item = hovered
            .and_then(|p| self.nc_item(&p))
            .filter(|i| i.local.is_none())
            .or_else(|| {
                let remote = self.nc_server_path(&cwd).filter(|r| r != "/")?;
                Some(Item {
                    target: Target::remote(remote.clone()),
                    name: remote.rsplit('/').next().unwrap_or_default().into(),
                    remote,
                    local: None,
                })
            });
        let Some(i) = item else {
            self.notice(
                sid,
                "warn",
                "Sync this folder: open a folder on your Nextcloud (Places)",
            );
            return;
        };
        let id = self.ask_id();
        let value = format!("~/Nextcloud/{}", i.name);
        let n = value.chars().count();
        let title = format!("Sync {} to:", i.remote);
        self.ask(
            sid,
            id,
            Then::Nextcloud(Asked::AddFolder { remote: i.remote }),
            |id| {
                let mut a = Ask::input(id, &title, value, n, "top", false);
                if let Ask::Input { body, .. } = &mut a {
                    *body =
                        "A folder here; kept in sync from now on (added here, not in your config)"
                            .into();
                }
                a
            },
        );
    }

    /// An input the menu asked was answered.
    pub(crate) fn nc_answered(&mut self, sid: &str, asked: Asked, value: &str) {
        let v = value.trim().to_string();
        match asked {
            Asked::Skip {
                folder,
                path,
                unskip,
            } => self.nc_skip_confirmed(sid, folder, path, unskip),
            Asked::AddFolder { remote } => {
                let local = (!v.is_empty()).then_some(v);
                self.nc
                    .request(sid, Want::AddFolder, |seq| ClientMsg::AddFolder {
                        seq,
                        remote,
                        local,
                    });
            }
            Asked::SharePassword { id } => self.nc_share_action(
                sid,
                spectra_nextcloud_core::protocol::ShareAction::Update {
                    id,
                    password: Some(value.to_string()),
                    expires: None,
                },
            ),
            Asked::ShareExpiry { id } => self.nc_share_action(
                sid,
                spectra_nextcloud_core::protocol::ShareAction::Update {
                    id,
                    password: None,
                    expires: Some(v),
                },
            ),
            Asked::ShareUser if !v.is_empty() => self.nc_share_action(
                sid,
                spectra_nextcloud_core::protocol::ShareAction::AddUser {
                    user: v,
                    edit: false,
                },
            ),
            Asked::ShareUser => {}
        }
    }
}

#[cfg(test)]
mod tests;
