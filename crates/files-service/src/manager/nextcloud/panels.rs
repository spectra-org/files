//! The overlays the Nextcloud menu opens (174, "What the menu opens" and
//! NC): Share options (the links and people, a new link, a password or an
//! expiry, a person added, a share removed), Versions (open a copy,
//! restore), Activity, and a conflict (keep mine, theirs or both, open
//! both, later; the next or previous conflict). The window shows the
//! session's panel; its buttons and keys run these commands again with an
//! option, on the panel's file.

use std::path::{Path, PathBuf};

use spectra_files_core::model::{Ask, NcConflict, NcPanel, NcSide};
use spectra_nextcloud_core::conflict;
use spectra_nextcloud_core::protocol::{ClientMsg, Keep, ShareAction, VersionAction};

use super::super::cmd::Cmd;
use super::super::{Manager, Then};
use super::{Asked, Item};
use crate::nextcloud::Want;

/// The session's open panel: what it shows and which file.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelCtx {
    pub item: Item,
    pub panel: NcPanel,
    /// A conflict: the conflict copy shown.
    pub copy: Option<PathBuf>,
}

/// The first lines of a small text file (the conflict's compare).
fn first_lines(p: &Path) -> Vec<String> {
    use std::io::Read;
    let mut buf = Vec::new();
    let Ok(f) = std::fs::File::open(p) else {
        return Vec::new();
    };
    if f.take(4096).read_to_end(&mut buf).is_err() || buf.contains(&0) {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    text.lines().take(8).map(str::to_string).collect()
}

impl Manager {
    /// The open panel's file (its buttons act on it).
    pub(super) fn nc_panel_item(&self, sid: &str) -> Option<super::Item> {
        self.nc_panels.get(sid).map(|p| p.item.clone())
    }

    /// Opens (or shows again) a panel of `kind` for `item`, busy until the
    /// answer.
    fn nc_open(&mut self, sid: &str, kind: &str, item: Item) {
        let host = self
            .nc
            .state
            .as_ref()
            .and_then(|s| s.account.as_ref())
            .map(|a| a.view.host.clone())
            .unwrap_or_default();
        let panel = NcPanel {
            kind: kind.into(),
            name: item.name.clone(),
            remote: item.remote.clone(),
            host,
            busy: true,
            ..Default::default()
        };
        self.nc_panels.insert(
            sid.into(),
            PanelCtx {
                item,
                panel: panel.clone(),
                copy: None,
            },
        );
        self.out.nc_panels.push((sid.into(), panel));
    }

    /// The panel's file if one of `kind` is open, else the hovered file's.
    fn nc_target(&mut self, sid: &str, kind: &str) -> Option<Item> {
        match self.nc_panels.get(sid) {
            Some(p) if p.panel.kind == kind => Some(p.item.clone()),
            _ => self.nc_hovered(sid),
        }
    }

    pub(super) fn nc_share_cmd(&mut self, sid: &str, c: &Cmd) {
        let Some(item) = self.nc_target(sid, "share") else {
            return;
        };
        let open = self
            .nc_panels
            .get(sid)
            .is_some_and(|p| p.panel.kind == "share");
        let ask = |m: &mut Manager, title: &str, then: Asked, secret: bool| {
            let id = m.ask_id();
            m.ask(sid, id, Then::Nextcloud(then), |id| {
                let mut a = Ask::input(id, title, String::new(), 0, "top", false);
                if let Ask::Input {
                    secret: s, body, ..
                } = &mut a
                {
                    *s = secret;
                    if title.starts_with("Expires") {
                        *body = "YYYY-MM-DD; empty: never".into();
                    }
                }
                a
            });
        };
        if let Some(id) = c.opt("password") {
            ask(
                self,
                "Password for the link:",
                Asked::SharePassword { id: id.into() },
                true,
            );
        } else if let Some(id) = c.opt("expires") {
            ask(
                self,
                "Expires:",
                Asked::ShareExpiry { id: id.into() },
                false,
            );
        } else if c.flag("add") {
            ask(
                self,
                "Share with (a user on your server):",
                Asked::ShareUser,
                false,
            );
        } else if let Some(id) = c.opt("remove") {
            self.nc_share_action(sid, ShareAction::Remove { id: id.into() });
        } else if c.flag("link") {
            self.nc_share_action(
                sid,
                ShareAction::CreateLink {
                    password: None,
                    expires: None,
                },
            );
        } else {
            if !open {
                self.nc_open(sid, "share", item);
            }
            self.nc_share_action(sid, ShareAction::List);
        }
    }

    pub(super) fn nc_share_action(&mut self, sid: &str, action: ShareAction) {
        let Some(item) = self.nc_panel_item(sid) else {
            return;
        };
        self.nc
            .request(sid, Want::Shares, |seq| ClientMsg::ShareOptions {
                seq,
                target: item.target,
                action,
            });
    }

    pub(super) fn nc_versions_cmd(&mut self, sid: &str, c: &Cmd) {
        let Some(item) = self.nc_target(sid, "versions") else {
            return;
        };
        let (want, action) = if let Some(id) = c.opt("open") {
            (Want::VersionOpen, VersionAction::Open { id: id.into() })
        } else if let Some(id) = c.opt("restore") {
            (
                Want::VersionRestore,
                VersionAction::Restore { id: id.into() },
            )
        } else {
            self.nc_open(sid, "versions", item.clone());
            (Want::Versions, VersionAction::List)
        };
        self.nc.request(sid, want, |seq| ClientMsg::Versions {
            seq,
            target: item.target,
            action,
        });
    }

    pub(super) fn nc_activity_cmd(&mut self, sid: &str) {
        let Some(item) = self.nc_hovered(sid) else {
            return;
        };
        self.nc_open(sid, "activity", item.clone());
        self.nc
            .request(sid, Want::Activity, |seq| ClientMsg::Activity {
                seq,
                target: item.target,
            });
    }

    /// Every conflict copy of the hovered file's synced folder, absolute.
    pub(super) fn nc_conflicts(&self, path: &Path) -> (PathBuf, Vec<PathBuf>) {
        match self.nc.place(path) {
            Some(p) => {
                let root = PathBuf::from(&p.folder.id);
                let all = p.folder.conflicts.iter().map(|c| root.join(c)).collect();
                (root, all)
            }
            None => (PathBuf::new(), Vec::new()),
        }
    }

    pub(super) fn nc_conflict_cmd(&mut self, sid: &str, c: &Cmd) {
        if let Some(keep) = c.opt("keep") {
            let keep = match keep {
                "mine" => Keep::Mine,
                "theirs" => Keep::Theirs,
                _ => Keep::Both,
            };
            let Some(copy) = self.nc_panels.get(sid).and_then(|p| p.copy.clone()) else {
                return;
            };
            self.nc.request(sid, Want::Resolve { next: true }, |seq| {
                ClientMsg::ResolveConflict {
                    seq,
                    path: copy.to_string_lossy().into_owned(),
                    keep,
                }
            });
            return;
        }
        if c.flag("open") {
            let Some(p) = self
                .nc_panels
                .get(sid)
                .and_then(|p| p.panel.conflict.clone())
            else {
                return;
            };
            for side in [&p.mine, &p.theirs] {
                self.nc_open_file(sid, Path::new(&side.path));
            }
            return;
        }
        let step: isize = if c.flag("next") {
            1
        } else if c.flag("prev") {
            -1
        } else {
            0
        };
        let start = if step != 0 {
            self.nc_panels.get(sid).and_then(|p| p.copy.clone())
        } else {
            None
        };
        let start = match start {
            Some(s) => s,
            None => {
                if !self.nc.up {
                    self.notice(sid, "warn", "Nextcloud isn't running");
                    return;
                }
                match self.tab(sid).and_then(|t| t.hovered_path()) {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        let (_, all) = self.nc_conflicts(&start);
        // The copy: the file itself, or the copy of the hovered original.
        let copy = all.iter().position(|c| *c == start).or_else(|| {
            let name = start.file_name()?.to_string_lossy().into_owned();
            all.iter().position(|c| {
                c.parent() == start.parent()
                    && c.file_name()
                        .and_then(|n| conflict::parse(&n.to_string_lossy()))
                        .is_some_and(|x| x.original == name)
            })
        });
        let Some(mut i) = copy else {
            self.notice(sid, "warn", "No conflict here");
            return;
        };
        if step != 0 && !all.is_empty() {
            i = (i as isize + step).rem_euclid(all.len() as isize) as usize;
        }
        self.nc_show_conflict(sid, &all, i);
    }

    /// The conflict panel on the `i`th copy of `all`.
    pub(super) fn nc_show_conflict(&mut self, sid: &str, all: &[PathBuf], i: usize) {
        let Some(copy) = all.get(i).cloned() else {
            self.nc_panels.remove(sid);
            self.out.nc_panels.push((
                sid.into(),
                NcPanel {
                    kind: "none".into(),
                    ..Default::default()
                },
            ));
            return;
        };
        let name = copy
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parsed = conflict::parse(&name);
        let original = copy.parent().unwrap_or(Path::new("/")).join(
            parsed
                .as_ref()
                .map_or(name.as_str(), |p| p.original.as_str()),
        );
        let hide =
            self.sharing && self.cfg.modes.sharing == spectra_files_core::config::Sharing::Hide;
        let side = |p: &Path| {
            let e = crate::fs::stat(p).ok();
            NcSide {
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path: p.to_string_lossy().into_owned(),
                size: e.as_ref().map_or(0, |e| e.size),
                mtime: e.as_ref().map_or(0, |e| e.mtime),
                lines: if hide { Vec::new() } else { first_lines(p) },
                kind: e.map(|e| e.row().kind).unwrap_or_default(),
            }
        };
        let Some(item) = self.nc_item(&original) else {
            return;
        };
        let folder = self
            .nc
            .place(&copy)
            .map(|p| p.folder.local.clone())
            .unwrap_or_default();
        let panel = NcPanel {
            kind: "conflict".into(),
            name: item.name.clone(),
            remote: item.remote.clone(),
            conflict: Some(NcConflict {
                mine: side(&copy),
                theirs: side(&original),
                index: i + 1,
                total: all.len(),
                folder,
                kind: parsed.map_or("conflict", |p| p.kind).into(),
            }),
            ..Default::default()
        };
        self.nc_panels.insert(
            sid.into(),
            PanelCtx {
                item,
                panel: panel.clone(),
                copy: Some(copy),
            },
        );
        self.out.nc_panels.push((sid.into(), panel));
    }

    /// A file opened with its first opener (a version's copy, Open both).
    pub(super) fn nc_open_file(&mut self, sid: &str, path: &Path) {
        let Ok(e) = crate::fs::stat(path) else {
            return;
        };
        let mime = crate::fs::mime_of(path, &e);
        let rules = self.cfg.open.effective();
        let names = crate::open::matching(&rules, &e.name, &mime, e.dir).to_vec();
        let openers = crate::open::openers(&self.cfg.openers(), &names);
        match openers.first() {
            Some(o) => self.start_opener(sid, &o.clone(), &[path.to_path_buf()]),
            None => self.notice(sid, "warn", format!("No opener for {mime}")),
        }
    }
}
