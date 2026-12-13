//! Phones straight from kdeconnectd (decision 179), while the connect app
//! does not answer: e.g. KDE Plasma, which runs kdeconnectd already.
//! The connect repo's adapter (`spectra-kdeconnect`) in this process; its
//! devices become the same `wire::Device`s, so Places and "Send to" work
//! as with the connect app. SMS and the Connect window stay the app's.
//! kdeconnectd is never started: the adapter asks `NameHasOwner` first.

use std::path::{Path, PathBuf};
use std::time::Duration;

use spectra_kdeconnect::watch::Signal;
use spectra_kdeconnect::{Kdc, model};
use spectra_rt::stream::StreamExt;
use spectra_rt::sync::mpsc::UnboundedReceiver;
use spectra_rt::time::Instant;
use spectra_servicekit::link::Link;

use super::link::{Cmd, NOT_RUNNING, Shown, ended};
use super::{send, wire};
use crate::ops::Ctl;
use crate::places::MountEvent;

/// Which bus kdeconnectd is looked for on. `Off` in tests unless they
/// start a private bus: never the session bus from a test.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Bus {
    #[default]
    Off,
    Session,
    At(String),
}

impl Bus {
    /// A connection to the bus, `None` when off or unreachable.
    pub async fn connect(&self) -> Option<Kdc> {
        match self {
            Bus::Off => None,
            Bus::Session => Kdc::session().await.ok(),
            Bus::At(a) => Kdc::at(a).await.ok(),
        }
    }

    /// kdeconnectd, when it runs now.
    pub async fn running(&self) -> Option<Kdc> {
        let k = self.connect().await?;
        k.running().await.then_some(k)
    }
}

/// How a kdeconnectd session ended.
pub enum Ended {
    /// The adapter went away (the service stops).
    Stop,
    /// kdeconnectd left the bus.
    Gone,
    /// The connect app answers now: it takes over.
    Socket(Box<Link>),
}

/// Follows kdeconnectd: every signal reads its devices again (kdeconnectd
/// sends no PropertiesChanged), runs `mount` and `unmount`, and every
/// `retry` looks whether the connect app answers on `socket`.
pub async fn session(
    kdc: &Kdc,
    socket: &Path,
    rx: &mut UnboundedReceiver<Cmd>,
    say: &impl Fn(MountEvent),
    shown: &mut Shown,
    retry: Duration,
) -> Ended {
    let Ok(mut signals) = kdc.signals().await else {
        return Ended::Gone;
    };
    if !kdc.running().await {
        return Ended::Gone;
    }
    let mut state = devices(kdc).await;
    shown.show(&state, say);
    let mut next = Instant::now() + retry;
    loop {
        spectra_rt::select! {
            s = signals.next() => match s {
                None => return Ended::Gone,
                // A message: nothing Files shows.
                Some(Signal::Sms { .. }) => {}
                Some(_) => {
                    if !kdc.running().await {
                        return Ended::Gone;
                    }
                    state = devices(kdc).await;
                    shown.show(&state, say);
                }
            },
            c = rx.recv() => {
                let Some(c) = c else { return Ended::Stop };
                let error = run(kdc, &c).await;
                state = devices(kdc).await;
                shown.show(&state, say);
                say(MountEvent::Done { op: c.op(), result: ended(&c, &state, error) });
            },
            () = spectra_rt::time::sleep_until(next) => {
                if let Ok(link) = Link::connect(socket).await {
                    return Ended::Socket(Box::new(link));
                }
                next = Instant::now() + retry;
            },
        }
    }
}

/// A command's error, empty when it worked.
async fn run(kdc: &Kdc, c: &Cmd) -> String {
    match c {
        Cmd::Mount { phone, .. } => match kdc.mount(phone).await {
            Ok(true) => String::new(),
            Ok(false) => match kdc.mount_error(phone).await {
                e if e.is_empty() => "the phone's storage did not mount".into(),
                e => e,
            },
            Err(e) => e.to_string(),
        },
        Cmd::Unmount { phone, .. } => kdc
            .unmount(phone)
            .await
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default(),
    }
}

async fn devices(kdc: &Kdc) -> Vec<wire::Device> {
    kdc.snapshot().await.devices.iter().map(device).collect()
}

/// The adapter's device as the connect app would send it to a host.
pub fn device(d: &model::Device) -> wire::Device {
    wire::Device {
        id: d.id.clone(),
        name: d.name.clone(),
        kind: d.kind.clone(),
        reachable: d.reachable,
        paired: d.paired,
        can: wire::Can {
            share: d.can.share,
            browse: d.can.browse,
        },
        storage: d.storage.as_ref().map(|s| wire::Storage {
            mounted: s.mounted,
            mount_point: s.mount_point.clone(),
            dirs: s
                .dirs
                .iter()
                .map(|x| wire::Dir {
                    path: x.path.clone(),
                    name: x.name.clone(),
                })
                .collect(),
            error: s.error.clone(),
        }),
    }
}

/// "Send to <phone>" without the connect app: each file's URL to the share
/// plugin (kdeconnectd takes it at once; the phone's progress is not told).
pub async fn share(bus: &Bus, device: &str, paths: &[PathBuf], ctl: &Ctl) -> Result<(), String> {
    let kdc = bus.running().await.ok_or_else(|| NOT_RUNNING.to_string())?;
    for p in paths {
        ctl.cancelled().map_err(|e| e.to_string())?;
        kdc.share_url(device, &send::url(p))
            .await
            .map_err(|e| format!("{}: {e}", send::name(p)))?;
        ctl.files.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}
