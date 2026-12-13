use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::fake::{self, FakeConnect};
use super::*;
use crate::places::Device;

const T: Duration = Duration::from_secs(5);

fn adapter(socket: PathBuf, retry: Duration) -> (ConnectMounts, Receiver<MountEvent>) {
    let (tx, rx) = channel();
    let m = ConnectMounts::start(
        socket,
        kde::Bus::Off,
        Box::new(move |e| {
            let _ = tx.send(e);
        }),
        retry,
    );
    (m, rx)
}

/// The first event `pick` takes.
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
fn places_mount_and_unmount_through_the_phone_app() {
    let t = tempfile::tempdir().unwrap();
    let mp = t.path().join("run/a1b2");
    let phone = FakeConnect::start(
        t.path().join("s-connect"),
        fake::state(vec![fake::device("a1b2", "Pixel 8", &mp)]),
    );
    let (mut m, rx) = adapter(phone.socket.clone(), RETRY);
    let d = devices(&rx, 1);
    assert_eq!(
        (d[0].id.as_str(), d[0].name.as_str()),
        ("phone:a1b2:0", "Pixel 8")
    );
    let phones = until(&rx, |e| match e {
        MountEvent::Phones(p) => Some(p),
        _ => None,
    });
    assert_eq!(phones[0].id, "a1b2");

    m.send(MountCmd::Mount {
        op: 7,
        id: "phone:a1b2:0".into(),
    });
    let d = devices(&rx, 2);
    assert_eq!(d[1].name, "Pixel 8 · SD card");
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 7, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Ok(Some(mp.join("storage/emulated/0"))));

    m.send(MountCmd::Unmount {
        op: 8,
        id: "phone:a1b2:1".into(),
    });
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 8, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Ok(None));
    let got: Vec<String> = phone
        .got()
        .iter()
        .map(|v| {
            format!(
                "{} {}",
                v["type"].as_str().unwrap(),
                v["device"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(got, ["mount a1b2", "unmount a1b2"]);
}

#[test]
fn a_failed_mount_says_why() {
    let t = tempfile::tempdir().unwrap();
    let phone = FakeConnect::start(
        t.path().join("s-connect"),
        fake::state(vec![fake::device("b", "Broken", &t.path().join("b"))]),
    );
    let (mut m, rx) = adapter(phone.socket.clone(), RETRY);
    devices(&rx, 1);
    m.send(MountCmd::Mount {
        op: 1,
        id: "phone:b:0".into(),
    });
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 1, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Err("sshfs: connection refused".into()));
}

#[test]
fn without_the_phone_app_nothing_shows_and_it_comes_later() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("s-connect");
    let (mut m, rx) = adapter(sock.clone(), Duration::from_millis(50));
    m.send(MountCmd::Mount {
        op: 3,
        id: "phone:x:0".into(),
    });
    let done = until(&rx, |e| match e {
        MountEvent::Done { op: 3, result } => Some(result),
        _ => None,
    });
    assert_eq!(done, Err(link::NOT_RUNNING.into()));
    let phone = FakeConnect::start(
        sock,
        fake::state(vec![fake::device("a1", "Pixel", &t.path().join("a1"))]),
    );
    assert_eq!(devices(&rx, 1)[0].id, "phone:a1:0");
    until(&rx, |e| matches!(e, MountEvent::Phones(_)).then_some(()));
    // A battery tick changes nothing Files shows: no event.
    let mut tick = fake::device("a1", "Pixel", &t.path().join("a1"));
    tick["battery"] = serde_json::json!({"charge": 70, "charging": false});
    phone.set(fake::state(vec![tick]));
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    // Out of reach: the row goes.
    let mut away = fake::device("a1", "Pixel", &t.path().join("a1"));
    away["reachable"] = false.into();
    phone.set(fake::state(vec![away]));
    devices(&rx, 0);
}

#[test]
fn send_hands_each_file_over_and_counts_it() {
    let t = tempfile::tempdir().unwrap();
    let phone = FakeConnect::start(
        t.path().join("s-connect"),
        fake::state(vec![fake::device("a1", "Pixel", &t.path().join("a1"))]),
    );
    let a = t.path().join("IMG 1.jpg");
    let b = t.path().join("refuse.pdf");
    let ctl = crate::ops::Ctl::default();
    send::run(
        &phone.socket,
        &kde::Bus::Off,
        "a1",
        std::slice::from_ref(&a),
        &ctl,
    )
    .unwrap();
    assert_eq!(ctl.files.load(Ordering::Relaxed), 1);
    assert!(ctl.log.lock().unwrap()[0].contains("does not say when the phone has them"));
    let url = phone.got()[0]["url"].as_str().unwrap().to_string();
    assert_eq!(url, format!("file://{}/IMG%201.jpg", t.path().display()));

    let ctl = crate::ops::Ctl::default();
    let e = send::run(&phone.socket, &kde::Bus::Off, "a1", &[a, b], &ctl).unwrap_err();
    assert_eq!(e, "refuse.pdf: kdeconnectd refused it");
    assert_eq!(ctl.files.load(Ordering::Relaxed), 1);

    let gone = send::run(&t.path().join("none"), &kde::Bus::Off, "a1", &[], &ctl).unwrap_err();
    assert_eq!(gone, link::NOT_RUNNING);
}
