//! The core's side of the official Nextcloud desktop client (179): its
//! link's events into the manager; after every input the folders on screen
//! and the hovered rows' menus asked, its lines out.

use std::path::PathBuf;

use super::{Core, In};
use crate::nextcloud::client::{Event, link};

impl Core {
    /// Connects to the client's socket under `runtime` (when it is there).
    pub(super) fn with_nc_client(mut self, runtime: Option<PathBuf>) -> Core {
        if let (Some(dir), Some(tx)) = (runtime, self.io.tx.clone()) {
            let sock = link::socket(&dir, &self.m.cfg.nextcloud.client);
            self.nc.client = link::spawn(sock, move |ev| {
                let _ = tx.send(In::NcClient(ev));
            });
        }
        self
    }

    pub(super) fn ncc_event(&mut self, ev: Event) {
        self.m.ncc.event(ev);
        self.epoch += 1;
        self.m.out.dirty.extend(self.m.sessions.keys().cloned());
        self.m.refresh_places();
    }

    /// The folders on screen and the hovered rows' menus asked; lines out.
    pub(super) fn ncc_out(&mut self) {
        if !self.m.client_mode() {
            return;
        }
        let cwds: Vec<PathBuf> = self
            .m
            .sessions
            .values()
            .map(|s| s.tab().cwd.clone())
            .collect();
        let dirs: Vec<(PathBuf, Vec<String>)> = cwds
            .into_iter()
            .filter(|d| self.m.ncc.root_of(d).is_some())
            .map(|d| {
                let names = self
                    .m
                    .folders
                    .get(&d)
                    .entries
                    .iter()
                    .map(|e| e.name.clone())
                    .collect();
                (d, names)
            })
            .collect();
        self.m.ncc.follow(&dirs);
        let hovered = self.m.ncc_hovered();
        self.m.ncc.want_menus(&hovered);
        for l in std::mem::take(&mut self.m.ncc.outbox) {
            self.nc.client.send(l);
        }
    }
}
