//! Phones straight from kdeconnectd (179): the connect repo's fake
//! kdeconnectd on a private bus (no service dirs), never the session bus.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use spectra_kdeconnect::fake::bus::{PrivateBus, private_bus};
use spectra_kdeconnect::fake::{Fake, FakeDevice};

use super::fake::{self, FakeConnect};
use super::*;
use crate::places::Device;

const T: Duration = Duration::from_secs(5);
const FAST: Duration = Duration::from_millis(100);

/// A private bus with the fake kdeconnectd and one phone on it.
fn kdeconnectd() -> Option<(PrivateBus, Fake)> {
    let Some(bus) = private_bus() else {
        eprintln!("no dbus-daemon on PATH: skipped");
        return None;
    };
    let fake = spectra_rt::block_on(async {
        let f = Fake::start(&bus.address).await;
        f.add(FakeDevice::phone("a1", "Pixel 8")).await;
        f
    });
    Some((bus, fake))
}

fn adapter(socket: PathBuf, bus: &PrivateBus) -> (ConnectMounts, Receiver<MountEvent>) {
    let (tx, rx) = channel();
    let m = ConnectMounts::start(
        socket,
        kde::Bus::At(bus.address.clone()),
        Box::new(move |e| {
            let _ = tx.send(e);
        }),
        FAST,
    );
    (m, rx)
}

fn until<R>(rx: &Receiver<MountEvent>, mut pick: impl FnMut(MountEvent) -> Option<R>) -> R {
    let end = std::time::Instant::now() + T;
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        let e = rx.recv_timeout(left).expect("an event in time");
        if let Some(r) = pick(e) {
            return r;
        }
    }
}

fn devices(rx: &Receiver<MountEvent>, n: usize) -> Vec<Device> {
    until(rx, |e| match e {
        MountEvent::Devices(d) if d.len() == n => Some(d),
        _ => None,
    })
}

#[test]
fn without_the_app_places_and_mounts_come_from_kdeconnectd() {
    let Some((bus, fake)) = kdeconnectd() else {
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let (mut m, rx) = adapter(t.path().join("s-connect"), &bus);
    let d = devices(&rx, 1);
    assert_eq!(
        (d[0].id.as_str(), d[0].name.as_str()),
        ("phone:a1:0", "Pixel 8")
    );
    let phones = until(&rx, |e| match e {
        MountEvent::Phones(p) if !p.is_empty() => Some(p),
        _ => None,
    });
    assert_eq!(phones[0].id, "a1");

    m.send(MountCmd::Mount {
        op: 7,
        id: "phone:a1:0".into(),
    });
    let d = devices(&rx, 2);
    // By path: the SD card first.
    assert_eq!(d[0].name, "Pixel 8 · SD card");
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 7, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Ok(Some("/run/user/test/a1/storage/0000-0000".into())));
    m.send(MountCmd::Unmount {
        op: 8,
        id: "phone:a1:1".into(),
    });
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 8, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Ok(None));
    let calls = fake.world.lock().unwrap().calls.clone();
    assert!(calls.contains(&"mount a1".to_string()), "{calls:?}");
    assert!(calls.contains(&"unmount a1".to_string()), "{calls:?}");

    // Out of reach: the row goes.
    spectra_rt::block_on(fake.reachable("a1", false));
    devices(&rx, 0);
}

#[test]
fn the_app_takes_over_once_it_answers() {
    let Some((bus, _fake)) = kdeconnectd() else {
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-connect");
    let (_m, rx) = adapter(sock.clone(), &bus);
    assert_eq!(devices(&rx, 1)[0].name, "Pixel 8");
    let _app = FakeConnect::start(
        sock,
        fake::state(vec![fake::device(
            "b2",
            "Via the app",
            &t.path().join("b2"),
        )]),
    );
    let d = until(&rx, |e| match e {
        MountEvent::Devices(d) if d.iter().any(|d| d.name == "Via the app") => Some(d),
        _ => None,
    });
    assert_eq!(d.len(), 1);
}

#[test]
fn send_goes_to_kdeconnectd_without_the_app() {
    let Some((bus, fake)) = kdeconnectd() else {
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("IMG 1.jpg");
    let ctl = crate::ops::Ctl::default();
    let on = kde::Bus::At(bus.address.clone());
    send::run(
        &t.path().join("none"),
        &on,
        "a1",
        std::slice::from_ref(&a),
        &ctl,
    )
    .unwrap();
    assert_eq!(ctl.files.load(Ordering::Relaxed), 1);
    let calls = fake.world.lock().unwrap().calls.clone();
    let want = format!("share a1 file://{}/IMG%201.jpg", t.path().display());
    assert!(calls.contains(&want), "{calls:?}");

    // Neither there: the task says so.
    let ctl = crate::ops::Ctl::default();
    let e = send::run(&t.path().join("none"), &kde::Bus::Off, "a1", &[a], &ctl).unwrap_err();
    assert_eq!(e, link::NOT_RUNNING);
}
