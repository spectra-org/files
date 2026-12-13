//! The connection to the connect app's socket, on the adapter's own thread:
//! hello as a `host`, every `state` turned into Places' devices and the
//! phones to send to, `mount` and `unmount` sent and their `done` turned
//! into the operation's end. While spectra-connect does not answer, Files
//! shows no phone and tries again every `retry`; it never starts it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_rt::io::NextLine;
use spectra_rt::sync::mpsc::UnboundedReceiver;
use spectra_rt::time::Instant;
use spectra_servicekit::link::Link;

use super::{kde, map, wire};
use crate::places::{Emit, MountEvent};

/// From the adapter: an operation on phone `phone` (`n`: the row's folder).
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Mount { op: u64, phone: String, n: usize },
    Unmount { op: u64, phone: String },
}

impl Cmd {
    pub fn op(&self) -> u64 {
        match self {
            Cmd::Mount { op, .. } | Cmd::Unmount { op, .. } => *op,
        }
    }
}

/// Neither the connect app nor kdeconnectd answers.
pub const NOT_RUNNING: &str = "neither spectra-connect nor kdeconnectd is running";

/// Whether the adapter went away (the service stops).
enum End {
    Lost,
    Stop,
}

/// What Places and "Send to" were last told: a state comes on every
/// battery tick, only changes go on.
#[derive(Default)]
pub struct Shown {
    shown: bool,
    last: (
        Vec<crate::places::Device>,
        Vec<spectra_files_core::model::Phone>,
    ),
}

impl Shown {
    pub fn show(&mut self, state: &[wire::Device], say: &impl Fn(MountEvent)) {
        let now = (map::devices(state), map::phones(state));
        if !self.shown || now != self.last {
            say(MountEvent::Devices(now.0.clone()));
            say(MountEvent::Phones(now.1.clone()));
            self.last = now;
        }
        self.shown = true;
    }

    fn clear(&mut self, say: &impl Fn(MountEvent)) {
        if self.shown {
            say(MountEvent::Devices(Vec::new()));
            say(MountEvent::Phones(Vec::new()));
            self.shown = false;
        }
    }
}

/// The connect app while it answers; else kdeconnectd on `bus` while it
/// runs (179); else no phone, and both are looked for again every `retry`.
pub async fn run(
    socket: PathBuf,
    bus: kde::Bus,
    mut rx: UnboundedReceiver<Cmd>,
    emit: Arc<Mutex<Emit>>,
    retry: Duration,
) {
    let say = |ev: MountEvent| (emit.lock().unwrap())(ev);
    let mut shown = Shown::default();
    let mut warned = false;
    // One connection to the bus, kept: each look is one NameHasOwner.
    let mut kdc = None;
    loop {
        let mut link = Link::connect(&socket).await.ok();
        if link.is_none() {
            if kdc.is_none() {
                kdc = bus.connect().await;
            }
            if let Some(k) = kdc.as_ref()
                && k.running().await
            {
                match kde::session(k, &socket, &mut rx, &say, &mut shown, retry).await {
                    kde::Ended::Stop => return,
                    kde::Ended::Gone => {}
                    kde::Ended::Socket(l) => link = Some(*l),
                }
            }
        }
        if let Some(link) = link {
            match session(link, &mut rx, &say, &mut shown, &mut warned).await {
                End::Stop => return,
                End::Lost => {}
            }
        }
        shown.clear(&say);
        let until = Instant::now() + retry;
        loop {
            spectra_rt::select! {
                c = rx.recv() => match c {
                    Some(c) => say(MountEvent::Done { op: c.op(), result: Err(NOT_RUNNING.into()) }),
                    None => return,
                },
                () = spectra_rt::time::sleep_until(until) => break,
            }
        }
    }
}

async fn session(
    mut link: Link,
    rx: &mut UnboundedReceiver<Cmd>,
    say: &impl Fn(MountEvent),
    shown: &mut Shown,
    warned: &mut bool,
) -> End {
    let mut pending: HashMap<u64, Cmd> = HashMap::new();
    let mut state: Vec<wire::Device> = Vec::new();
    let mut seq = 0u64;
    let end = 'run: {
        if link.send(&wire::ClientMsg::hello()).await.is_err() {
            break 'run End::Lost;
        }
        loop {
            spectra_rt::select! {
                l = link.lines.next_line() => {
                    let Ok(Some(l)) = l else { break 'run End::Lost };
                    let Ok(m) = serde_json::from_str::<wire::ServerMsg>(&l) else { continue };
                    match m {
                        wire::ServerMsg::Hello { version } if version != wire::VERSION => {
                            if !*warned {
                                eprintln!("files: spectra-connect speaks protocol {version}, Files {}: no phone shown", wire::VERSION);
                                *warned = true;
                            }
                            break 'run End::Lost;
                        }
                        wire::ServerMsg::State { state: s } => {
                            state = s.devices;
                            shown.show(&state, say);
                        }
                        wire::ServerMsg::Done { seq, error } => {
                            if let Some(c) = pending.remove(&seq) {
                                say(MountEvent::Done { op: c.op(), result: ended(&c, &state, error) });
                            }
                        }
                        wire::ServerMsg::Bye => break 'run End::Lost,
                        _ => {}
                    }
                },
                c = rx.recv() => {
                    let Some(c) = c else { break 'run End::Stop };
                    seq += 1;
                    let msg = match &c {
                        Cmd::Mount { phone, .. } => wire::ClientMsg::Mount { seq, device: phone.clone() },
                        Cmd::Unmount { phone, .. } => wire::ClientMsg::Unmount { seq, device: phone.clone() },
                    };
                    pending.insert(seq, c);
                    if link.send(&msg).await.is_err() {
                        break 'run End::Lost;
                    }
                },
            }
        }
    };
    for c in pending.into_values() {
        say(MountEvent::Done {
            op: c.op(),
            result: Err("spectra-connect went away".into()),
        });
    }
    end
}

/// An operation's end: a mount opens the row's folder (the state with the
/// storage came before the `done`).
pub fn ended(c: &Cmd, state: &[wire::Device], error: String) -> Result<Option<PathBuf>, String> {
    if !error.is_empty() {
        return Err(error);
    }
    Ok(match c {
        Cmd::Mount { phone, n, .. } => state
            .iter()
            .find(|d| d.id == *phone)
            .and_then(|d| map::path_of(d, *n)),
        Cmd::Unmount { .. } => None,
    })
}
