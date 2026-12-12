//! A drive's coming and going reaches the window at once (155 round 3):
//! the port's device list is pushed to a window in Places without any
//! command of its, and is current when it opens Places later; desktop
//! notifications follow `[notify]`, the window's focus and screen shares.

use super::*;
use crate::notify::FakeNotifier;
use crate::places::{Device, FakeMounts, MountCmd, MountEvent};

fn usb(mounted: bool, free: u64) -> Device {
    Device {
        id: "vol:1234".into(),
        name: "KINGSTON".into(),
        kind: "usb".into(),
        path: mounted.then(|| PathBuf::from("/run/media/me/KINGSTON")),
        size: 64_000_000_000,
        free,
        can_unmount: mounted,
        can_eject: true,
        removable: true,
        ..Default::default()
    }
}

/// An internal drive mounted from fstab (`/mnt/games`): never news.
fn fixed() -> Device {
    Device {
        id: "vol:games".into(),
        name: "games".into(),
        kind: "drive".into(),
        path: Some(PathBuf::from("/mnt/games")),
        size: 1_000_000_000_000,
        can_unmount: true,
        ..Default::default()
    }
}

/// A window's rows of Places once they show `want`.
async fn places_rows(
    w: &mut Link,
    want: impl Fn(&[spectra_files_core::model::Row]) -> bool,
) -> Vec<spectra_files_core::model::Row> {
    w.within(T, |m: ServerMsg| match m {
        ServerMsg::Rows { which, rows }
            if which == "current" && rows.path == "places:" && want(&rows.rows) =>
        {
            Some(rows.rows)
        }
        _ => None,
    })
    .await
    .expect("Places' rows")
}

#[spectra_rt::test]
async fn drives_reach_the_window_and_notify() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    let fake = FakeMounts::default();
    let sent = fake.sent.clone();
    let slot: Slot = Arc::default();
    let s2 = slot.clone();
    o.mounts = Some(Box::new(move |emit| {
        *s2.lock().unwrap() = Some(emit);
        Box::new(fake)
    }));
    let notes = FakeNotifier::default();
    o.notifier = Some(Arc::new(notes.clone()));
    let emit = move |ev: MountEvent| (slot.lock().unwrap().as_ref().unwrap())(ev);
    with_service(o, |sock| async move {
        emit(MountEvent::Devices(vec![]));
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Focus {
            shown: false,
            focused: false,
        })
        .await
        .unwrap();
        // Not in Places: the list still comes in, Places opens with it.
        emit(MountEvent::Devices(vec![usb(true, 40_000_000_000)]));
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["places".into()],
        })
        .await
        .unwrap();
        places_rows(&mut w, |r| r.iter().any(|x| x.name == "KINGSTON")).await;
        // In Places: a capacity change and a removal arrive with no command.
        let t0 = std::time::Instant::now();
        emit(MountEvent::Devices(vec![usb(true, 10_000_000_000)]));
        let rows = places_rows(&mut w, |r| {
            r.iter()
                .any(|x| x.name == "KINGSTON" && x.used.is_some_and(|u| u > 0.8))
        })
        .await;
        assert!(rows.iter().any(|x| x.section == "devices"));
        emit(MountEvent::Devices(vec![]));
        places_rows(&mut w, |r| !r.iter().any(|x| x.name == "KINGSTON")).await;
        assert!(t0.elapsed() < Duration::from_secs(1), "within a second");

        // Mounted again while the window looked away: notified each time.
        // An internal drive showing up mounted (fstab, late at start): no news.
        emit(MountEvent::Devices(vec![usb(true, 1), fixed()]));
        let rows = places_rows(&mut w, |r| r.iter().any(|x| x.name == "KINGSTON")).await;
        // U on it: safe to remove once the port says it is done.
        let i = rows.iter().position(|x| x.name == "KINGSTON").unwrap();
        w.send(&ClientMsg::Run {
            seq: 2,
            run: vec!["arrow top".into(), format!("arrow {i}"), "unmount".into()],
        })
        .await
        .unwrap();
        let op = match next_cmd(&sent).await {
            MountCmd::Unmount { op, .. } => op,
            c => panic!("{c:?}"),
        };
        emit(MountEvent::Done {
            op,
            result: Ok(None),
        });
        emit(MountEvent::Devices(vec![usb(false, 0)]));
        for _ in 0..100 {
            if notes.sent.lock().unwrap().len() >= 3 {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        let got = notes.sent.lock().unwrap().clone();
        let s: Vec<&str> = got.iter().map(|n| n.summary.as_str()).collect();
        assert_eq!(
            s,
            [
                "KINGSTON mounted",
                "KINGSTON mounted",
                "KINGSTON can be removed"
            ],
            "in, out and in again, then U"
        );

        // During a share: no names.
        let mut host = hello(&sock, "spectra").await;
        host.send(&ClientMsg::Host { sharing: true }).await.unwrap();
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        emit(MountEvent::Devices(vec![usb(true, 1)]));
        for _ in 0..100 {
            if notes.sent.lock().unwrap().len() >= 4 {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        let last = notes.sent.lock().unwrap().last().cloned().unwrap();
        assert_eq!(last.summary, "A drive was mounted");
        assert!(!format!("{last:?}").contains("KINGSTON"));
    })
    .await;
}
