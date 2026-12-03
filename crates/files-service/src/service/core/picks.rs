//! The picks' side of the core: a client that goes away ends its picks,
//! a pick starts for the portal, and what a host may see (counts only).

use spectra_files_core::model::{FilesInfo, PickSpec};
use spectra_files_core::protocol::{MAIN, ServerMsg};

use super::{Core, Role};

impl Core {
    pub(super) fn gone(&mut self, cid: u64) {
        let Some(c) = self.clients.remove(&cid) else {
            return;
        };
        // The asker of a pick went away, or the pick's last window: it ends.
        let owned: Vec<String> = self
            .owners
            .iter()
            .filter(|(_, o)| **o == cid)
            .map(|(s, _)| s.clone())
            .collect();
        for sid in owned {
            self.m.end_pick(&sid, Vec::new());
        }
        if c.role == Some(Role::Window) && c.session != MAIN && self.of(&c.session).is_empty() {
            self.m.end_pick(&c.session, Vec::new());
        }
    }

    pub(super) fn pick_start(&mut self, cid: u64, spec: PickSpec) {
        let sid = self.m.start_pick(spec);
        self.owners.insert(sid.clone(), cid);
        self.send(cid, &ServerMsg::Picking { session: sid });
    }

    pub fn info(&self) -> FilesInfo {
        let picks = self
            .m
            .sessions
            .values()
            .filter(|s| s.pick.is_some())
            .count();
        FilesInfo::for_host(&self.tasks.infos(), picks)
    }
}
