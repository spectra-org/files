//! The sync service's answers to the menu's commands, back to the session
//! that ran them: a link to the clipboard (and a toast) or to the browser,
//! a panel filled, a version's copy opened, a conflict resolved (then the
//! next one), errors said in words.

use std::path::PathBuf;

use spectra_files_core::model::{NcActivity, NcShare, NcVersion};
use spectra_nextcloud_core::protocol::ServerMsg;

use super::super::Manager;
use crate::nextcloud::{Waiting, Want};

/// An error kind of the service in words.
fn words(kind: &str) -> &str {
    match kind {
        "signin" => "Sign in to Nextcloud first (the Nextcloud app)",
        "not_synced" => "Not in a synced folder",
        "offline" => "Your Nextcloud can't be reached",
        "auth" => "Nextcloud refused the sign-in",
        "not_found" => "Not on the server (yet)",
        "no_conflict" => "That conflict is gone",
        "overlap" => "That folder overlaps one already synced",
        "bad_path" => "Not a folder for syncing",
        "no_account" => "No Nextcloud account",
        "trash" => "Could not move it to the trash",
        "rename" => "Could not rename the copy",
        "in_config" => "Set in nextcloud.toml: change it there",
        _ => "Nextcloud: something went wrong",
    }
}

impl Manager {
    /// One answer of the service (a `seq` it was waiting for).
    pub fn nc_answer(&mut self, m: ServerMsg) {
        let seq = match &m {
            ServerMsg::Done { seq, .. }
            | ServerMsg::Link { seq, .. }
            | ServerMsg::Shares { seq, .. }
            | ServerMsg::Versions { seq, .. }
            | ServerMsg::Activity { seq, .. }
            | ServerMsg::File { seq, .. }
            | ServerMsg::SkipPreview { seq, .. }
            | ServerMsg::Subfolders { seq, .. } => *seq,
            _ => return,
        };
        let Some(Waiting { sid, what }) = self.nc.waiting.remove(&seq) else {
            return;
        };
        if what == Want::Browse {
            if let ServerMsg::Link { url, .. } = m {
                self.nc.browse = Some(url);
                self.nc.rev += 1;
            }
            return;
        }
        if !self.sessions.contains_key(&sid) {
            return;
        }
        self.out.dirty.insert(sid.clone());
        if let ServerMsg::Done { error, .. } = &m
            && !error.is_empty()
        {
            let text = words(error).to_string();
            self.nc_failed(&sid, &what, text);
            return;
        }
        match (what, m) {
            (Want::ShareLink { .. }, ServerMsg::Link { url, .. }) => {
                self.out.clipboard.push((sid.clone(), url));
                self.notice(&sid, "info", "Share link copied");
            }
            (Want::InternalLink, ServerMsg::Link { url, .. }) => {
                self.out.clipboard.push((sid.clone(), url));
                self.notice(&sid, "info", "Internal link copied");
            }
            // Only ever the answer to the user's own press in this window.
            (Want::Browser, ServerMsg::Link { url, .. }) => self.out.urls.push((sid, url)),
            (Want::Shares, ServerMsg::Shares { shares, .. }) => {
                let list = shares
                    .into_iter()
                    .map(|s| NcShare {
                        edit: s.can_edit(),
                        id: s.id,
                        kind: s.kind,
                        with: if s.with_name.is_empty() {
                            s.with
                        } else {
                            s.with_name
                        },
                        url: s.url,
                        expires: s.expires.unwrap_or_default(),
                        password: s.password,
                    })
                    .collect();
                self.nc_fill(&sid, "share", |p| p.shares = list);
            }
            (Want::Versions, ServerMsg::Versions { versions, .. }) => {
                let list = versions
                    .into_iter()
                    .map(|v| NcVersion {
                        id: v.id,
                        mtime: v.mtime,
                        size: v.size,
                        author: v.author,
                        current: v.current,
                    })
                    .collect();
                self.nc_fill(&sid, "versions", |p| p.versions = list);
            }
            (Want::VersionOpen, ServerMsg::File { path, .. }) => {
                self.nc_open_file(&sid, &PathBuf::from(path));
            }
            (Want::VersionRestore, ServerMsg::Done { .. }) => {
                self.notice(
                    &sid,
                    "info",
                    "Restored on the server; the next sync brings it here",
                );
            }
            (
                Want::Activity,
                ServerMsg::Activity {
                    available, items, ..
                },
            ) => {
                let list = items
                    .into_iter()
                    .map(|a| NcActivity {
                        kind: a.kind,
                        subject: a.subject,
                        user: a.user,
                        time: a.time,
                    })
                    .collect();
                self.nc_fill(&sid, "activity", |p| {
                    p.activity = list;
                    if !available {
                        p.error = "Your server has no activity app".into();
                    }
                });
            }
            (Want::Resolve { .. }, ServerMsg::Done { .. }) => {
                self.notice(&sid, "info", "Conflict resolved");
                let copy = self.nc_panels.get(&sid).and_then(|p| p.copy.clone());
                // The next one in the same folder pair (the state comes
                // later: the resolved one is left out here).
                let (_, all) = copy
                    .as_deref()
                    .map(|c| self.nc_conflicts(c))
                    .unwrap_or_default();
                let rest: Vec<PathBuf> = all
                    .into_iter()
                    .filter(|c| Some(c) != copy.as_ref())
                    .collect();
                self.nc_show_conflict(&sid, &rest, 0);
            }
            (Want::SyncNow, ServerMsg::Done { .. }) => self.notice(&sid, "info", "Syncing now"),
            (Want::Pause { resume }, ServerMsg::Done { .. }) => {
                let s = if resume {
                    "Sync resumed"
                } else {
                    "Sync paused"
                };
                self.notice(&sid, "info", s);
            }
            (
                w @ (Want::SkipPreview { .. }
                | Want::SkipFolder
                | Want::UnskipSize { .. }
                | Want::UnskipFolder),
                m,
            ) => {
                self.nc_skip_answer(&sid, w, m);
            }
            (Want::AddFolder, ServerMsg::Done { .. }) => {
                self.notice(&sid, "info", "Added: it syncs from now on");
            }
            _ => {}
        }
    }

    /// The panel of `kind`, if still open, filled and sent again.
    fn nc_fill(
        &mut self,
        sid: &str,
        kind: &str,
        f: impl FnOnce(&mut spectra_files_core::model::NcPanel),
    ) {
        let Some(ctx) = self.nc_panels.get_mut(sid).filter(|p| p.panel.kind == kind) else {
            return;
        };
        ctx.panel.busy = false;
        ctx.panel.error.clear();
        f(&mut ctx.panel);
        let p = ctx.panel.clone();
        self.out.nc_panels.push((sid.into(), p));
    }

    /// A command failed: in its panel when one is open for it, else a toast.
    fn nc_failed(&mut self, sid: &str, what: &Want, text: String) {
        let kind = match what {
            Want::Shares => "share",
            Want::Versions => "versions",
            Want::Activity => "activity",
            _ => "",
        };
        if let Some(ctx) = self
            .nc_panels
            .get_mut(sid)
            .filter(|p| !kind.is_empty() && p.panel.kind == kind)
        {
            ctx.panel.busy = false;
            ctx.panel.error = text;
            let p = ctx.panel.clone();
            self.out.nc_panels.push((sid.into(), p));
            return;
        }
        self.notice(sid, "error", text);
    }

    /// The service went away: open panels close, waiting commands fail.
    pub fn nc_down(&mut self) {
        let waiting: Vec<String> = self.nc.waiting.drain().map(|(_, w)| w.sid).collect();
        for sid in waiting {
            if self.sessions.contains_key(&sid) {
                self.notice(&sid, "warn", "Nextcloud stopped");
            }
        }
        let open: Vec<String> = self.nc_panels.keys().cloned().collect();
        self.nc_panels.clear();
        for sid in open {
            self.out.nc_panels.push((
                sid,
                spectra_files_core::model::NcPanel {
                    kind: "none".into(),
                    ..Default::default()
                },
            ));
        }
    }
}
