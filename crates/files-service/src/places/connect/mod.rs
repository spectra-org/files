//! Phones in Places and "Send to <phone>" (shell decision 170, PF1): the
//! `Mounts` adapter for the connect app (`spectra-connect`), reached only over
//! its socket as a `host`, or kdeconnectd itself while that does not answer
//! (`kde`, 179). Its devices are a
//! phone's storage folders (ids `phone:<id>:<n>`, `map`); mounting asks
//! the connect app's `mount` (kdeconnectd's SFTP plugin with sshfs).
//! `Phones` events name the phones files can be sent to (`send`, a task).

#[cfg(test)]
pub mod fake;
pub mod kde;
pub mod link;
pub mod map;
pub mod send;
pub mod wire;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_rt::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::{Emit, MountCmd, MountEvent, Mounts};
pub use map::PREFIX;

/// How often Files looks for spectra-connect while it does not answer.
pub const RETRY: Duration = Duration::from_secs(5);

pub struct ConnectMounts {
    tx: UnboundedSender<link::Cmd>,
    emit: Arc<Mutex<Emit>>,
}

impl ConnectMounts {
    /// Connects to `socket` on its own thread (ends with the adapter).
    /// `bus`: where kdeconnectd is looked for while the connect app does not answer.
    pub fn start(socket: PathBuf, bus: kde::Bus, emit: Emit, retry: Duration) -> ConnectMounts {
        let (tx, rx) = unbounded_channel();
        let emit = Arc::new(Mutex::new(emit));
        let e = emit.clone();
        std::thread::Builder::new()
            .name("files-connect".into())
            .spawn(move || spectra_rt::block_on(link::run(socket, bus, rx, e, retry)))
            .expect("a thread for the phone link");
        ConnectMounts { tx, emit }
    }

    fn fail(&self, op: u64, why: &str) {
        (self.emit.lock().unwrap())(MountEvent::Done {
            op,
            result: Err(why.into()),
        });
    }
}

impl Mounts for ConnectMounts {
    fn send(&mut self, cmd: MountCmd) {
        let (op, id, mount) = match cmd {
            MountCmd::Mount { op, id } => (op, id, true),
            MountCmd::Unmount { op, id } | MountCmd::Eject { op, id } => (op, id, false),
            MountCmd::Connect { op, .. } => return self.fail(op, "not a phone"),
            _ => return,
        };
        let Some((phone, n)) = map::parse(&id) else {
            return self.fail(op, "not a phone");
        };
        let phone = phone.to_string();
        let c = if mount {
            link::Cmd::Mount { op, phone, n }
        } else {
            link::Cmd::Unmount { op, phone }
        };
        if self.tx.send(c).is_err() {
            self.fail(op, link::NOT_RUNNING);
        }
    }
}

#[cfg(test)]
mod kde_tests;
#[cfg(test)]
mod tests;
