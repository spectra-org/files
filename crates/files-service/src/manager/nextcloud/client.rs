//! The official desktop client in the manager (179): used only while
//! Spectra's sync service does not answer. Rows get its statuses through
//! the sync port, the view says `client` (no chip, no overlays, no
//! NEXTCLOUD section), and the "Nextcloud ▸" submenu is the client's own
//! items verbatim (OM1): `nc_client <COMMAND>` sends one back for the
//! hovered file and the client opens its own dialog.

use std::path::{Path, PathBuf};

use spectra_files_core::model::NcView;

use super::super::Manager;
use super::super::cmd::Cmd;
use super::super::tab::Tab;
use crate::nextcloud::port::SyncStates;

impl Manager {
    /// The provider rows ask now: Spectra's service, else the client.
    pub fn sync(&self) -> Option<&dyn SyncStates> {
        if self.nc.up {
            Some(&self.nc)
        } else if self.ncc.up {
            Some(&self.ncc)
        } else {
            None
        }
    }

    /// The client syncs and Spectra's service does not answer.
    pub fn client_mode(&self) -> bool {
        !self.nc.up && self.ncc.up
    }

    /// The view's part with the client: the root, its state, the hovered
    /// row's menu.
    pub fn ncc_view(&self, t: &Tab) -> Option<NcView> {
        if !self.client_mode() {
            return None;
        }
        let root = self.ncc.root_of(&t.cwd)?;
        let hovered = t.hovered_path();
        let menu = hovered.as_deref().and_then(|p| self.ncc.menu(p));
        Some(NcView {
            folder: root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            state: self.ncc.root_state(root).unwrap_or_default().into(),
            emblems: self.cfg.nextcloud.emblems.as_str().into(),
            client: true,
            menu: menu.map(<[_]>::to_vec).unwrap_or_default(),
            menu_for: match (menu, &hovered) {
                (Some(_), Some(p)) => p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                _ => String::new(),
            },
            ..Default::default()
        })
    }

    /// The hovered rows inside the client's folders: their menus wanted.
    pub fn ncc_hovered(&self) -> Vec<PathBuf> {
        if !self.client_mode() {
            return Vec::new();
        }
        self.sessions
            .values()
            .filter_map(|s| s.tab().hovered_path())
            .filter(|p| self.ncc.root_of(p).is_some())
            .collect()
    }

    /// `nc_client <COMMAND>`: a client menu item on the hovered file.
    pub(crate) fn ncc_run(&mut self, sid: &str, c: &Cmd) {
        if !self.client_mode() {
            self.notice(sid, "warn", "The Nextcloud client isn't running");
            return;
        }
        let path = self.tab(sid).and_then(|t| t.hovered_path());
        let (Some(cmd), Some(path)) = (c.arg(0), path) else {
            return;
        };
        if !self.ncc.run(cmd, &path) {
            self.notice(sid, "warn", "Not in a synced Nextcloud folder");
        }
    }

    /// A place that is one of the client's synced folders carries its state.
    pub(crate) fn ncc_mark_places(&self, out: &mut [spectra_files_core::model::Place]) {
        if !self.client_mode() {
            return;
        }
        for p in out.iter_mut().filter(|p| p.section == "places") {
            if let Some(s) = self.ncc.root_state(Path::new(&p.path)) {
                p.nc = s.into();
            }
        }
    }
}
