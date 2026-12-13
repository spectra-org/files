//! "Send to <phone>" and phones in Places (shell decision 170, PF1).

use spectra_files_core::model::{Ask, Phone};
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::places::connect::map;
use crate::places::{Device, MountCmd, MountEvent};
use crate::tasks::Job;

fn phone(id: &str, name: &str) -> Phone {
    Phone {
        id: id.into(),
        name: name.into(),
        kind: "phone".into(),
    }
}

fn phone_mgr() -> (tempfile::TempDir, PathBuf, Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.connect_socket = Some(t.path().join("s-connect"));
    (t, h, m)
}

fn jobs(m: &mut Manager) -> Vec<Job> {
    std::mem::take(&mut m.out.jobs)
}

#[test]
fn the_view_names_the_phones_in_reach() {
    let (_t, _h, mut m) = phone_mgr();
    assert!(m.view(MAIN, 0, 0.0).unwrap().phones.is_empty());
    m.mount_event(MountEvent::Phones(vec![phone("a1", "Pixel 8")]));
    assert!(m.out.dirty.contains(MAIN));
    assert_eq!(m.view(MAIN, 0, 0.0).unwrap().phones[0].name, "Pixel 8");
}

#[test]
fn one_phone_gets_the_selection_as_a_task_without_folders() {
    let (_t, h, mut m) = phone_mgr();
    run(&mut m, MAIN, &["phone_send"]);
    assert!(jobs(&mut m).is_empty(), "no phone: nothing");
    assert!(m.out.take().notices[0].1.text.contains("No phone"));
    m.mount_event(MountEvent::Phones(vec![phone("a1", "Pixel 8")]));
    // docs, pics, notes.txt, z.json: a folder and two files selected.
    run(
        &mut m,
        MAIN,
        &[
            "toggle",
            "arrow 2",
            "toggle",
            "arrow 1",
            "toggle",
            "phone_send",
        ],
    );
    let j = jobs(&mut m);
    let Job::PhoneSend {
        device,
        name,
        paths,
        socket,
        ..
    } = &j[0]
    else {
        panic!("a phone task: {j:?}");
    };
    assert_eq!((device.as_str(), name.as_str()), ("a1", "Pixel 8"));
    assert_eq!(paths, &[h.join("notes.txt"), h.join("z.json")]);
    assert!(socket.ends_with("s-connect"));
    assert_eq!(j[0].title(), "Send 2 files to Pixel 8");
    assert_eq!(j[0].kind(), "phone");
    assert!(m.out.take().notices[0].1.text.contains("1 folder left out"));

    run(&mut m, MAIN, &["escape", "arrow top", "phone_send"]);
    assert!(jobs(&mut m).is_empty(), "a folder alone");
}

#[test]
fn several_phones_ask_unless_one_is_named() {
    let (_t, h, mut m) = phone_mgr();
    m.mount_event(MountEvent::Phones(vec![
        phone("a1", "Pixel 8"),
        phone("t2", "Tab S9"),
    ]));
    run(&mut m, MAIN, &["arrow 2", "phone_send t2"]);
    let j = jobs(&mut m);
    assert!(matches!(&j[0], Job::PhoneSend { device, .. } if device == "t2"));

    run(&mut m, MAIN, &["phone_send"]);
    let Ask::Pick {
        id,
        title,
        options,
        icon,
    } = last_ask(&mut m)
    else {
        panic!("a pick");
    };
    assert_eq!((title.as_str(), icon.as_str()), ("Send to:", "smartphone"));
    assert_eq!(options, ["Pixel 8", "Tab S9"]);
    m.answer(id, true, "1");
    let j = jobs(&mut m);
    assert!(
        matches!(&j[0], Job::PhoneSend { device, paths, .. } if device == "t2" && paths == &[h.join("notes.txt")])
    );

    run(&mut m, MAIN, &["phone_send gone"]);
    assert!(jobs(&mut m).is_empty());
}

#[test]
fn places_opens_a_phone_by_mounting_it_and_unmounts_it() {
    let (t, _h, mut m) = phone_mgr();
    let internal = t.path().join("run/a1/storage/emulated/0");
    std::fs::create_dir_all(&internal).unwrap();
    let row = |path: Option<PathBuf>| Device {
        id: map::id("a1", 0),
        name: "Pixel 8".into(),
        kind: "phone".into(),
        detail: "KDE Connect".into(),
        fs: "sftp".into(),
        can_mount: path.is_none(),
        can_unmount: path.is_some(),
        path,
        ..Default::default()
    };
    m.mount_event(MountEvent::Devices(vec![row(None)]));
    run(&mut m, MAIN, &["places"]);
    let i = names(&m, MAIN).iter().position(|n| n == "Pixel 8").unwrap();
    let r = m.rows(MAIN).unwrap().rows[i].clone();
    assert_eq!((r.kind.as_str(), r.section.as_str()), ("phone", "devices"));
    assert_eq!(r.sub, "not mounted");
    run(&mut m, MAIN, &[&format!("arrow {i}"), "enter"]);
    let MountCmd::Mount { op, id } = m.out.mounts.remove(0) else {
        panic!("a mount");
    };
    assert_eq!(id, "phone:a1:0");
    m.mount_event(MountEvent::Devices(vec![row(Some(internal.clone()))]));
    assert!(m.out.notes.is_empty(), "asked for: no mounted notification");
    m.mount_event(MountEvent::Done {
        op,
        result: Ok(Some(internal.clone())),
    });
    assert_eq!(m.tab(MAIN).unwrap().cwd, internal, "in its storage");

    run(&mut m, MAIN, &["unmount"]);
    assert!(matches!(
        m.out.mounts.pop(),
        Some(MountCmd::Unmount { id, .. }) if id == "phone:a1:0"
    ));
    // Out of reach: the row goes, the tab goes back to Places.
    m.mount_event(MountEvent::Devices(vec![]));
    assert!(crate::manager::places::is_places(&m.tab(MAIN).unwrap().cwd));
    assert!(!names(&m, MAIN).contains(&"Pixel 8".to_string()));
}

#[test]
fn a_failed_phone_mount_is_an_error_like_a_drives() {
    let (_t, _h, mut m) = phone_mgr();
    m.mount_event(MountEvent::Devices(vec![Device {
        id: map::id("b", 0),
        name: "Broken".into(),
        kind: "phone".into(),
        can_mount: true,
        ..Default::default()
    }]));
    run(&mut m, MAIN, &["places", "places Broken"]);
    let MountCmd::Mount { op, .. } = m.out.mounts.remove(0) else {
        panic!("a mount");
    };
    m.out.take();
    m.mount_event(MountEvent::Done {
        op,
        result: Err("sshfs: connection refused".into()),
    });
    let n = m.out.take().notices;
    assert_eq!(n[0].1.level, "error");
    assert_eq!(n[0].1.text, "Broken: sshfs: connection refused");
}
