//! "Don't sync this folder…" and "Sync this folder again…" (180, FM1 and
//! NS1) on a subfolder of a pair of Spectra's sync service: each asks
//! first with what the service says (the copy here that goes to the trash,
//! the files only here that stay; the size on the server), then sends
//! `skip_folder` or `unskip_folder`. The service moves the copy to the
//! trash, never Files. A config skip is never un-skipped from here.

use std::path::Path;

use spectra_files_core::model::Ask;
use spectra_nextcloud_core::model::FolderState;
use spectra_nextcloud_core::protocol::{ClientMsg, ServerMsg};

use super::super::act::plural;
use super::super::{Manager, Then};
use super::Asked;
use crate::nextcloud::Want;
use crate::preview::size;

/// The folders directly in `rel` (a pair's path) that the config skips.
pub(super) fn config_skips(f: &FolderState, rel: &Path) -> Vec<String> {
    f.skipped_folders
        .iter()
        .filter(|s| s.source == "config")
        .filter_map(|s| {
            let p = Path::new(s.path.trim_matches('/'));
            (p.parent() == Some(rel)).then(|| p.file_name())?
        })
        .map(|n| n.to_string_lossy().into_owned())
        .collect()
}

/// The hovered folder in a pair: its pair's id, its path there, its path
/// on the server and whether (and how) it is skipped.
struct Hovered {
    folder: String,
    path: String,
    remote: String,
    name: String,
    /// `Some(source)` when it is a skipped folder itself; `inside`: in one.
    skipped: Option<String>,
    inside: bool,
}

impl Manager {
    fn nc_skip_hovered(&mut self, sid: &str) -> Option<Hovered> {
        if !self.nc.up {
            self.notice(sid, "warn", "Nextcloud isn't running");
            return None;
        }
        let t = self.tab(sid)?;
        let e = t.hovered().filter(|e| e.dir);
        let path = e.map(|e| t.path_of(e));
        let h = path.as_deref().and_then(|p| {
            let place = self.nc.place(p).filter(|p| !p.rel.as_os_str().is_empty())?;
            let at = self.nc.skipped_at(&place);
            Some(Hovered {
                folder: place.folder.id.clone(),
                path: place.rel.to_string_lossy().into_owned(),
                remote: place.remote.clone(),
                name: p.file_name()?.to_string_lossy().into_owned(),
                skipped: at.filter(|(_, own)| *own).map(|(s, _)| s.source.clone()),
                inside: at.is_some_and(|(_, own)| !own),
            })
        });
        if h.is_none() {
            self.notice(sid, "warn", "Not a folder inside a synced Nextcloud folder");
        }
        h
    }

    /// `nc_skip_folder`: asks the service what it would do, then confirms.
    pub(super) fn nc_skip_folder(&mut self, sid: &str) {
        let Some(h) = self.nc_skip_hovered(sid) else {
            return;
        };
        if h.skipped.is_some() || h.inside {
            self.notice(sid, "warn", "This folder doesn't sync already");
            return;
        }
        let (folder, path) = (h.folder.clone(), h.path.clone());
        let what = Want::SkipPreview {
            folder: h.folder,
            path: h.path,
            remote: h.remote,
        };
        self.nc.request(sid, what, |seq| ClientMsg::SkipPreview {
            seq,
            folder,
            path,
        });
    }

    /// `nc_unskip_folder`: asks the server's size, then confirms.
    pub(super) fn nc_unskip_folder(&mut self, sid: &str) {
        let Some(h) = self.nc_skip_hovered(sid) else {
            return;
        };
        match h.skipped.as_deref() {
            None => {
                let why = if h.inside {
                    "Its parent folder doesn't sync: sync that again"
                } else {
                    "This folder syncs already"
                };
                self.notice(sid, "warn", why);
                return;
            }
            Some("config") => {
                self.notice(
                    sid,
                    "warn",
                    format!("{} is skipped in nextcloud.toml: change it there", h.name),
                );
                return;
            }
            Some(_) => {}
        }
        let parent = match h.remote.rsplit_once('/') {
            Some(("", _)) | None => "/".to_string(),
            Some((p, _)) => p.to_string(),
        };
        let what = Want::UnskipSize {
            folder: h.folder,
            path: h.path,
            remote: h.remote,
        };
        self.nc.request(sid, what, |seq| ClientMsg::Subfolders {
            seq,
            remote: parent,
        });
    }

    /// The service's answers to the four requests above.
    pub(super) fn nc_skip_answer(&mut self, sid: &str, what: Want, m: ServerMsg) {
        match (what, m) {
            (
                Want::SkipPreview {
                    folder,
                    path,
                    remote,
                },
                ServerMsg::SkipPreview {
                    files,
                    bytes,
                    only_here,
                    ..
                },
            ) => {
                let name = leaf(&path);
                let mut lines = vec![if files == 0 {
                    "Nothing here goes to the trash".to_string()
                } else {
                    let n = files as usize;
                    format!(
                        "The copy here ({n} file{}, {}) goes to the trash",
                        plural(n),
                        size(bytes)
                    )
                }];
                if only_here > 0 {
                    let n = only_here as usize;
                    lines.push(format!(
                        "{n} file{} changed or new only here stay{}, not synced",
                        plural(n),
                        if n == 1 { "s" } else { "" }
                    ));
                }
                let title = format!("Stop syncing {name}?");
                let body = format!(
                    "{remote} stays on the server; changes there no longer come here, and changes here no longer go up."
                );
                self.nc_skip_ask(sid, folder, path, false, title, body, lines);
            }
            (
                Want::UnskipSize {
                    folder,
                    path,
                    remote,
                },
                ServerMsg::Subfolders { names, sizes, .. },
            ) => {
                let name = leaf(&path);
                let bytes = names
                    .iter()
                    .position(|n| *n == name)
                    .and_then(|i| sizes.get(i));
                let what = bytes.map_or("It".to_string(), |b| size(*b));
                let title = format!("Sync {name} again?");
                let body = format!(
                    "{what} downloads from {remote} on the next sync; files here that differ from the server's become conflict copies."
                );
                self.nc_skip_ask(sid, folder, path, true, title, body, Vec::new());
            }
            (Want::SkipFolder, ServerMsg::Done { .. }) => self.notice(
                sid,
                "info",
                "Not synced any more: the copy here goes to the trash on the next sync",
            ),
            (Want::UnskipFolder, ServerMsg::Done { .. }) => {
                self.notice(sid, "info", "Syncs again from the next sync")
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn nc_skip_ask(
        &mut self,
        sid: &str,
        folder: String,
        path: String,
        unskip: bool,
        title: String,
        body: String,
        lines: Vec<String>,
    ) {
        let id = self.ask_id();
        let then = Then::Nextcloud(Asked::Skip {
            folder,
            path,
            unskip,
        });
        self.ask(sid, id, then, |id| Ask::Confirm {
            id,
            title,
            body,
            lines,
            danger: false,
            icon: if unskip {
                "cloud_download"
            } else {
                "cloud_off"
            }
            .into(),
            accept: if unskip { "Sync again" } else { "Don't sync" }.into(),
            cancel: String::new(),
        });
    }

    /// The confirmation said yes.
    pub(super) fn nc_skip_confirmed(
        &mut self,
        sid: &str,
        folder: String,
        path: String,
        unskip: bool,
    ) {
        if unskip {
            self.nc
                .request(sid, Want::UnskipFolder, |seq| ClientMsg::UnskipFolder {
                    seq,
                    folder,
                    path,
                });
        } else {
            self.nc
                .request(sid, Want::SkipFolder, |seq| ClientMsg::SkipFolder {
                    seq,
                    folder,
                    path,
                });
        }
    }
}

fn leaf(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests;
