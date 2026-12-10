//! Places' NEXTCLOUD section (NP1, `[places] nextcloud`): the shared
//! account's row (browses the whole account over WebDAV through GVfs, as
//! Files' servers do; the app password comes from the shared account when
//! GVfs asks, `nextcloud::secret`) and the synced folders with their state
//! (each opens its local folder). Only while the sync service answers and
//! has a signed-in account.

use spectra_files_core::model::Place;
use spectra_files_core::uri::Uri;

use super::super::Manager;
use crate::nextcloud::{pair_state_str, path_state_str};

/// A synced folder's state in words (Places' caption).
fn words(state: &str) -> &'static str {
    match state {
        "idle" => "synced",
        "paused" => "paused",
        "pending" => "changes waiting",
        "syncing" => "syncing",
        "conflict" => "conflicts",
        "error" => "error",
        _ => "sign in needed",
    }
}

impl Manager {
    /// Whether a GVfs mount is the account's WebDAV (shown in NEXTCLOUD,
    /// not under Network).
    pub(crate) fn nc_is_account(&self, uri: &str) -> bool {
        let (Some(b), Some(u)) = (
            self.nc.browse.as_deref().and_then(Uri::parse),
            Uri::parse(uri),
        ) else {
            return false;
        };
        let (b, u) = (b.normal(), u.normal());
        b.server() == u.server()
            && (u.path.is_empty() || b.path.starts_with(&u.path) || u.path.starts_with(&b.path))
    }

    /// The section's rows, after Places'.
    pub(crate) fn nc_places(&self, out: &mut Vec<Place>) {
        if !self.cfg.places.nextcloud || !self.nc.signed_in() {
            return;
        }
        let Some(browse) = self.nc.browse.clone() else {
            return;
        };
        let account = self.nc.state.as_ref().and_then(|s| s.account.as_ref());
        let mounted = self
            .devices
            .iter()
            .find(|d| d.network && self.nc_is_account(&d.uri));
        let (size, free) = match account.and_then(|a| a.quota_used.zip(a.quota_total)) {
            Some((used, total)) if total > 0 => (total, total.saturating_sub(used)),
            _ => (0, 0),
        };
        out.push(Place {
            id: mounted.map(|d| d.id.clone()).unwrap_or_default(),
            section: "nextcloud".into(),
            kind: "nextcloud".into(),
            name: self.nc.account_name().unwrap_or_else(|| "Nextcloud".into()),
            detail: if mounted.is_some() {
                "davs · connected".into()
            } else {
                "davs".into()
            },
            path: mounted
                .and_then(|d| d.path.as_ref())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            uri: browse,
            fs: "davs".into(),
            size,
            free,
            mounted: mounted.is_some(),
            can_mount: mounted.is_none(),
            can_unmount: mounted.is_some_and(|d| d.can_unmount),
            ..Default::default()
        });
        for f in self.nc.folders() {
            let state = if f.paused {
                "paused"
            } else {
                pair_state_str(f.state)
            };
            let nc = match state {
                "idle" => path_state_str(spectra_nextcloud_core::model::PathState::Synced),
                "signin" => "error",
                s => s,
            };
            let path = std::path::Path::new(&f.id);
            if !self.roots.allows(path) {
                continue;
            }
            out.push(Place {
                section: "nextcloud".into(),
                kind: "ncfolder".into(),
                name: f.name.clone(),
                detail: format!("{} · {}", f.local, words(state)),
                path: f.id.clone(),
                mounted: true,
                nc: nc.into(),
                ..Default::default()
            });
        }
    }
}
