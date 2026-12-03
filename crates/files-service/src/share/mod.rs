//! Whether the screen is shared, without Spectra's shell (153): Hyprland's
//! screencast events (`hypr`) and, because Hyprland says "stopped" for a
//! share that sent no frame for 500 ms, xdg-desktop-portal-hyprland's
//! PipeWire streams (`pw_dump`), as the shell's `crates/sharing` does. A
//! stop alone never ends a share: after it the streams are counted, again
//! every second while any is left; none left ends every share. A host
//! (Spectra's daemon, `host {sharing}`) may say so too; either one blurs.

pub mod hypr;
pub mod pw_dump;

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use spectra_rt::io::{AsyncBufReadExt, BufReader};
use spectra_rt::time::Instant;

use hypr::Cast;

/// How often the streams are counted while a stopped share may still run.
const EVERY: Duration = Duration::from_secs(1);
/// How often a missing Hyprland socket is tried again.
const RETRY: Duration = Duration::from_secs(5);

/// What the watch knows: `known` while Hyprland's socket answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub known: bool,
    pub on: bool,
}

/// Where to look.
#[derive(Clone, Debug)]
pub struct Env {
    pub runtime: PathBuf,
    pub signature: Option<String>,
    pub pw_dump: OsString,
}

impl Env {
    pub fn from_process() -> Option<Env> {
        Some(Env {
            runtime: std::env::var_os("XDG_RUNTIME_DIR")
                .map(PathBuf::from)
                .filter(|d| d.is_dir())?,
            signature: std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
            pw_dump: "pw-dump".into(),
        })
    }
}

/// The shares by key, and xdph's stream count.
#[derive(Debug, Default)]
pub struct Tracker {
    live: HashSet<u64>,
    streams: u32,
    /// pw-dump answered once: a failed count after that is "none left".
    counted: bool,
}

impl Tracker {
    pub fn on(&self) -> bool {
        !self.live.is_empty() || self.streams > 0
    }

    /// A screencast event; true: count the streams now (after a stop).
    pub fn cast(&mut self, c: Cast) -> bool {
        if c.on {
            self.live.insert(c.key);
            false
        } else {
            self.live.remove(&c.key);
            true
        }
    }

    /// A stream count; none left ends every share (a stop whose key did
    /// not match its start, say a window retitled, ends here too).
    pub fn counted(&mut self, n: Option<u32>) {
        let n = match n {
            Some(n) => {
                self.counted = true;
                n
            }
            None if self.counted => 0,
            None => return,
        };
        self.streams = n;
        if n == 0 {
            self.live.clear();
        }
    }

    /// Count again in a second: streams left and no share says it runs.
    pub fn again(&self) -> bool {
        self.streams > 0 && self.live.is_empty()
    }
}

/// Watches until the end; `send` gets every change.
pub async fn watch(env: Env, send: impl Fn(Seen)) {
    let mut t = Tracker::default();
    let mut last: Option<Seen> = None;
    let mut publish = |s: Seen| {
        if last != Some(s) {
            last = Some(s);
            send(s);
        }
    };
    let probe = || pw_dump::probe(&env.pw_dump, &env.runtime);
    // A share may already run.
    t.counted(probe().await);
    loop {
        let path = hypr::socket(&env.runtime, env.signature.as_deref());
        let stream = match path {
            Some(p) => spectra_rt::net::UnixStream::connect(&p).await.ok(),
            None => None,
        };
        let Some(stream) = stream else {
            publish(Seen {
                known: false,
                on: t.on(),
            });
            spectra_rt::time::sleep(RETRY).await;
            if t.again() {
                t.counted(probe().await);
            }
            continue;
        };
        publish(Seen {
            known: true,
            on: t.on(),
        });
        let mut r = BufReader::new(stream);
        // Kept when the timer fires mid-line; taken once a line is whole.
        let mut buf = Vec::new();
        let mut next = t.again().then(|| Instant::now() + EVERY);
        loop {
            let ended = spectra_rt::select! {
                n = r.read_until(b'\n', &mut buf) => match n {
                    Ok(0) | Err(_) => true,
                    Ok(_) => {
                        let line = std::mem::take(&mut buf);
                        if let Some(c) = hypr::parse(&line) {
                            if t.cast(c) {
                                t.counted(probe().await);
                            }
                            next = t.again().then(|| Instant::now() + EVERY);
                        }
                        false
                    }
                },
                () = until(next) => {
                    t.counted(probe().await);
                    next = t.again().then(|| Instant::now() + EVERY);
                    false
                },
            };
            if ended {
                break;
            }
            publish(Seen {
                known: true,
                on: t.on(),
            });
        }
        publish(Seen {
            known: false,
            on: t.on(),
        });
        spectra_rt::time::sleep(RETRY).await;
    }
}

async fn until(at: Option<Instant>) {
    match at {
        Some(t) => spectra_rt::time::sleep_until(t).await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;
