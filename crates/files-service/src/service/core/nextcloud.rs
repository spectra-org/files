//! The core's side of the Nextcloud sync service (174): the link's events
//! into the manager, its commands out, the folders on screen followed, the
//! menu's overlays and browser addresses to the windows, and the shared
//! account's app password handed to GVfs for Places' account row.

use std::path::PathBuf;

use spectra_files_core::protocol::ServerMsg;

use super::{Core, In};
use crate::nextcloud::{Event, link::Link};
use crate::places::{MountCmd, PasswordAsk, Reply, Secret};

/// Where the sync service is and the shared accounts file.
pub struct NcIo {
    pub link: Link,
    pub accounts: Option<PathBuf>,
    /// The official desktop client (179).
    pub client: crate::nextcloud::client::link::Link,
}

impl NcIo {
    pub fn none() -> NcIo {
        NcIo {
            link: Link::none(),
            accounts: None,
            client: crate::nextcloud::client::link::Link::none(),
        }
    }
}

impl Core {
    /// Connects to the sync service's socket (when it is there).
    pub fn with_nextcloud(
        mut self,
        socket: Option<PathBuf>,
        accounts: Option<PathBuf>,
        runtime: Option<PathBuf>,
    ) -> Core {
        self = self.with_nc_client(runtime);
        if let (Some(sock), Some(tx)) = (socket, self.io.tx.clone()) {
            self.nc.link = crate::nextcloud::link::spawn(sock, move |ev| {
                let _ = tx.send(In::Nc(ev));
            });
        }
        self.nc.accounts = accounts;
        self
    }

    pub(super) fn nc_event(&mut self, ev: Event) {
        let was = self.m.nc.up;
        let down = ev == Event::Down;
        let state = matches!(&ev, Event::Msg(m) if matches!(**m, spectra_nextcloud_core::protocol::ServerMsg::State { .. }));
        if let Some(answer) = self.m.nc.event(ev) {
            self.m.nc_answer(answer);
        }
        if down && was {
            self.m.nc_down();
        }
        if state {
            self.m.nc_state_came();
        }
        self.epoch += 1;
        self.m.refresh_places();
    }

    /// After every input: the folders on screen followed, commands out.
    pub(super) fn nc_out(
        &mut self,
        panels: Vec<(String, spectra_files_core::model::NcPanel)>,
        urls: Vec<(String, String)>,
    ) {
        let dirs: Vec<PathBuf> = self
            .m
            .sessions
            .values()
            .map(|s| s.tab().cwd.clone())
            .collect();
        self.m.nc.follow(&dirs);
        self.ncc_out();
        for m in std::mem::take(&mut self.m.nc.outbox) {
            self.nc.link.send(m);
        }
        for (sid, p) in panels {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::Nextcloud(Box::new(p.clone())));
            }
        }
        for (sid, url) in urls {
            for c in self.of(&sid) {
                self.send(c, &ServerMsg::OpenUrl { url: url.clone() });
            }
        }
    }

    /// A connect operation to the Nextcloud account's WebDAV.
    fn nc_op(&self, op: u64) -> bool {
        match self.m.ops.get(&op).map(|o| &o.kind) {
            Some(crate::manager::mounts::OpKind::Connect { uri, .. }) => {
                self.m.nc.up && self.m.nc_is_account(uri)
            }
            _ => false,
        }
    }

    /// GVfs asks for the account's WebDAV: the shared account's app
    /// password, read now and not kept. True when it was handled here.
    pub(super) fn nc_password(&mut self, op: u64, ask: &PasswordAsk) -> bool {
        if !self.nc_op(op) {
            return false;
        }
        let sid = self
            .m
            .ops
            .get(&op)
            .map(|o| o.sid.clone())
            .unwrap_or_default();
        if !self.io.auth.first_try(op) {
            // The one it read was refused: sign in again, never typed here.
            self.io.mounts.send(MountCmd::Reply {
                op,
                reply: Reply::Abort,
            });
            self.m.notice(
                &sid,
                "error",
                "Nextcloud refused the account's app password: sign in again in the Nextcloud app",
            );
            return true;
        }
        let name = self
            .m
            .nc
            .state
            .as_ref()
            .and_then(|s| s.account.as_ref())
            .map(|a| a.view.name.clone())
            .unwrap_or_default();
        let account = self
            .nc
            .accounts
            .as_deref()
            .and_then(|f| crate::nextcloud::secret::account(f, &name));
        let (Some(a), Some(store), Some(tx)) =
            (account, self.io.auth.store.clone(), self.io.tx.clone())
        else {
            self.nc_no_password(op, &sid);
            return true;
        };
        let ask = ask.clone();
        spectra_rt::spawn(async move {
            let pw = crate::nextcloud::secret::password(&a, &store).await;
            let found = pw.map(|p| (a.user.clone(), Secret(p)));
            let _ = tx.send(In::NcSecret { op, ask, found });
        });
        true
    }

    pub(super) fn nc_secret(&mut self, op: u64, ask: PasswordAsk, found: Option<(String, Secret)>) {
        match found {
            Some((user, password)) => self.io.mounts.send(MountCmd::Reply {
                op,
                reply: Reply::Password {
                    user: ask.need_user.then_some(user),
                    domain: None,
                    password,
                    anonymous: false,
                },
            }),
            None => {
                let sid = self
                    .m
                    .ops
                    .get(&op)
                    .map(|o| o.sid.clone())
                    .unwrap_or_default();
                self.nc_no_password(op, &sid);
            }
        }
    }

    fn nc_no_password(&mut self, op: u64, sid: &str) {
        self.io.mounts.send(MountCmd::Reply {
            op,
            reply: Reply::Abort,
        });
        self.m.notice(
            sid,
            "error",
            "No app password for your Nextcloud account here (the keyring is locked, or sign in in the Nextcloud app)",
        );
    }
}

/// The shared accounts file of this environment.
pub fn accounts_file() -> Option<PathBuf> {
    crate::nextcloud::secret::shared_file(&|k: &str| std::env::var_os(k))
}

/// The sync service's socket (`$XDG_RUNTIME_DIR/spectra-nextcloud.sock`,
/// or `<SPECTRA_SOCKET>-nextcloud`).
pub fn socket() -> Option<PathBuf> {
    spectra_nextcloud_core::paths::socket(&spectra_nextcloud_core::paths::env)
}
