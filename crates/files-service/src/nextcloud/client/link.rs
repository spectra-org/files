//! The adapter to the official client's socket (179,
//! `$XDG_RUNTIME_DIR/<client>/socket`): connects when it is there (never
//! starts the client), passes its lines up as `Event`s and writes the
//! core's lines. Tries again every `RETRY` while it is away.

use std::path::{Path, PathBuf};
use std::time::Duration;

use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::UnixStream;
use spectra_rt::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::Event;

const RETRY: Duration = Duration::from_secs(3);

/// The core's end: lines go out through it.
#[derive(Clone)]
pub struct Link {
    tx: UnboundedSender<String>,
}

impl Link {
    pub fn send(&self, line: String) {
        let _ = self.tx.send(line);
    }

    pub fn none() -> Link {
        let (tx, _) = mpsc::unbounded_channel();
        Link { tx }
    }
}

/// The client's socket under the runtime dir.
pub fn socket(runtime: &Path, client: &str) -> PathBuf {
    runtime.join(client).join("socket")
}

/// Starts the loop on the runtime; `emit` gets every event.
pub fn spawn(socket: PathBuf, emit: impl Fn(Event) + Send + Sync + 'static) -> Link {
    let (tx, rx) = mpsc::unbounded_channel();
    spectra_rt::spawn(run(socket, rx, emit));
    Link { tx }
}

async fn run(socket: PathBuf, mut rx: UnboundedReceiver<String>, emit: impl Fn(Event)) {
    loop {
        if let Ok(s) = UnixStream::connect(&socket).await {
            emit(Event::Up);
            session(s, &mut rx, &emit).await;
            emit(Event::Down);
        }
        spectra_rt::time::sleep(RETRY).await;
        while rx.try_recv().is_ok() {}
    }
}

async fn session(s: UnixStream, rx: &mut UnboundedReceiver<String>, emit: &impl Fn(Event)) {
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    loop {
        let out = spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    emit(Event::Line(l));
                    continue;
                }
                _ => return,
            },
            m = rx.recv() => match m {
                Some(m) => m,
                None => return,
            },
        };
        if w.write_all(out.as_bytes()).await.is_err() {
            return;
        }
    }
}
