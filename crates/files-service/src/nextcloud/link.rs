//! The adapter to the sync service's socket (174): connects when it is
//! there (never starts it: no service, no Nextcloud in Files), reads its
//! lines into `Event`s and writes the core's commands. Tries again every
//! `RETRY` while it is away.

use std::path::PathBuf;
use std::time::Duration;

use spectra_nextcloud_core::protocol::{ClientMsg, ServerMsg};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::Event;

const RETRY: Duration = Duration::from_secs(3);

/// The core's end: commands go out through it.
#[derive(Clone)]
pub struct Link {
    tx: UnboundedSender<ClientMsg>,
}

impl Link {
    pub fn send(&self, m: ClientMsg) {
        let _ = self.tx.send(m);
    }

    /// A link that goes nowhere (no socket path).
    pub fn none() -> Link {
        let (tx, _) = mpsc::unbounded_channel();
        Link { tx }
    }
}

/// Starts the loop on the runtime; `emit` gets every event.
pub fn spawn(socket: PathBuf, emit: impl Fn(Event) + Send + Sync + 'static) -> Link {
    let (tx, rx) = mpsc::unbounded_channel();
    spectra_rt::spawn(run(socket, rx, emit));
    Link { tx }
}

async fn run(socket: PathBuf, mut rx: UnboundedReceiver<ClientMsg>, emit: impl Fn(Event)) {
    loop {
        if let Ok(s) = UnixStream::connect(&socket).await {
            session(s, &mut rx, &emit).await;
            emit(Event::Down);
        }
        // Commands sent while it was away are dropped (the core said so).
        spectra_rt::time::sleep(RETRY).await;
        while rx.try_recv().is_ok() {}
    }
}

async fn session(s: UnixStream, rx: &mut UnboundedReceiver<ClientMsg>, emit: &impl Fn(Event)) {
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    let mut up = false;
    loop {
        let out = spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    let Ok(m) = serde_json::from_str::<ServerMsg>(&l) else { continue };
                    if let ServerMsg::Hello { version, .. } = &m {
                        if *version != spectra_nextcloud_core::protocol::VERSION {
                            eprintln!("files: the Nextcloud service speaks version {version}; not used");
                            return;
                        }
                        up = true;
                        emit(Event::Up);
                        continue;
                    }
                    if up {
                        emit(Event::Msg(Box::new(m)));
                    }
                    continue;
                }
                _ => return,
            },
            m = rx.recv() => match m {
                Some(m) => m,
                None => return,
            },
        };
        let mut l = serde_json::to_string(&out).unwrap_or_default();
        l.push('\n');
        if w.write_all(l.as_bytes()).await.is_err() {
            return;
        }
    }
}
