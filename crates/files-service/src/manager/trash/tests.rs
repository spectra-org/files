use std::path::PathBuf;

use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;

use crate::manager::tests::{hovered, last_ask, mgr, names, run, tree};
use crate::places::{Device, MountEvent};
use crate::tasks::Job;
use crate::trash::Trash;

/// The home trash (`<home>/.local/share/Trash`, Places' env) with
/// notes.txt and docs/a.txt in it, and a stick whose own trash has one.
fn trashed() -> (tempfile::TempDir, PathBuf, crate::manager::Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    let home_trash = Trash {
        home: h.join(".local/share/Trash"),
        uid: crate::trash::rustix_uid(),
    };
    home_trash
        .put(&h.join("notes.txt"), &crate::roots::Roots::all())
        .unwrap();
    home_trash
        .put(&h.join("docs/a.txt"), &crate::roots::Roots::all())
        .unwrap();
    let stick = t.path().join("media/STICK");
    let st = stick.join(format!(".Trash-{}", crate::trash::rustix_uid()));
    std::fs::create_dir_all(st.join("files")).unwrap();
    std::fs::create_dir_all(st.join("info")).unwrap();
    std::fs::write(st.join("files/notes.txt"), "stick").unwrap();
    std::fs::write(
        st.join("info/notes.txt.trashinfo"),
        "[Trash Info]\nPath=notes.txt\nDeletionDate=2026-12-01T09:30:00\n",
    )
    .unwrap();
    m.mount_event(MountEvent::Devices(vec![Device {
        id: "stick".into(),
        name: "STICK".into(),
        kind: "usb".into(),
        path: Some(stick),
        ..Default::default()
    }]));
    m.out.take();
    (t, h, m)
}

#[test]
fn g_t_lists_every_trash_with_where_it_came_from() {
    let (_t, h, mut m) = trashed();
    run(&mut m, MAIN, &["plugin trash"]);
    assert!(super::is_trash(&m.tab(MAIN).unwrap().cwd));
    assert_eq!(names(&m, MAIN), ["a.txt", "notes.txt", "notes.txt (2)"]);
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(v.trash && !v.places);
    assert_eq!(v.tabs[0].name, "Trash");
    let rows = m.rows(MAIN).unwrap().rows;
    assert!(rows[0].sub.starts_with("~/docs · 20"), "{}", rows[0].sub);
    assert!(
        rows[2].sub.ends_with("STICK · 2026-12-01 09:30"),
        "{}",
        rows[2].sub
    );
    // The hovered file is where the trash keeps it.
    assert!(
        m.tab(MAIN)
            .unwrap()
            .hovered_path()
            .unwrap()
            .ends_with("Trash/files/a.txt")
    );
    // h: Places, where its Trash row opens it again.
    run(&mut m, MAIN, &["leave"]);
    assert!(crate::manager::places::is_places(&m.tab(MAIN).unwrap().cwd));
    run(&mut m, MAIN, &["places \"Trash\""]);
    assert!(super::is_trash(&m.tab(MAIN).unwrap().cwd));
    let _ = h;
}

#[test]
fn restore_puts_files_back_and_refuses_to_overwrite() {
    let (_t, h, mut m) = trashed();
    run(
        &mut m,
        MAIN,
        &["plugin trash", "arrow top", "trash_restore"],
    );
    assert!(h.join("docs/a.txt").is_file());
    assert_eq!(names(&m, MAIN), ["notes.txt", "notes.txt (2)"]);
    let n = m.out.take().notices;
    assert!(n.last().unwrap().1.text.starts_with("Restored to"));
    std::fs::write(h.join("notes.txt"), "a new one").unwrap();
    run(&mut m, MAIN, &["trash_restore"]);
    let n = m.out.take().notices;
    assert!(n.last().unwrap().1.text.contains("there already"), "{n:?}");
    assert_eq!(
        std::fs::read_to_string(h.join("notes.txt")).unwrap(),
        "a new one"
    );
}

#[test]
fn delete_and_empty_ask_first_and_go_for_good() {
    let (_t, _h, mut m) = trashed();
    run(&mut m, MAIN, &["plugin trash", "arrow top", "remove"]);
    let Ask::Confirm {
        id, title, danger, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(title, "Permanently delete 1 selected file?");
    assert!(danger);
    m.answer(id, true, "");
    let jobs = m.out.take().jobs;
    let [Job::Delete { paths }] = jobs.as_slice() else {
        panic!("{jobs:?}")
    };
    assert_eq!(paths.len(), 2, "the file and its info");
    run(&mut m, MAIN, &["trash_empty"]);
    let Ask::Confirm {
        id, title, body, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(title, "Empty trash?");
    assert_eq!(body, "All items in the trash will be permanently deleted.");
    m.answer(id, true, "");
    let jobs = m.out.take().jobs;
    let [Job::Delete { paths }] = jobs.as_slice() else {
        panic!()
    };
    assert_eq!(paths.len(), 6, "three files and three infos, both trashes");
}

#[test]
fn o_offers_restore_and_empty_and_nothing_is_made_here() {
    let (_t, h, mut m) = trashed();
    run(
        &mut m,
        MAIN,
        &["plugin trash", "arrow top", "open --interactive"],
    );
    let Ask::Pick { id, options, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(
        &options[options.len() - 2..],
        ["Restore selected files", "Empty trash bin"]
    );
    m.answer(id, true, &(options.len() - 2).to_string());
    assert!(h.join("docs/a.txt").is_file(), "Restore ran");
    m.out.take();
    run(&mut m, MAIN, &["create", "yank --cut", "paste"]);
    let out = m.out.take();
    assert!(out.asks.is_empty() && out.jobs.is_empty());
    assert_eq!(out.notices.len(), 3);
    assert_eq!(hovered(&m, MAIN), "notes.txt");
}

/// A live check sees the host's mounts: limited to its own folders, a
/// drive outside them (the stick here) is neither listed nor touched.
#[test]
fn a_limited_check_never_sees_or_touches_a_host_trash() {
    let (t, h, mut m) = trashed();
    m.roots = crate::roots::Roots::only([h.clone()]);
    let stick = t.path().join("media/STICK");
    let host = stick.join(format!(".Trash-{}", crate::trash::rustix_uid()));
    m.mount_event(MountEvent::Devices(vec![Device {
        id: "stick".into(),
        name: "STICK".into(),
        kind: "usb".into(),
        path: Some(stick.clone()),
        can_unmount: true,
        can_eject: true,
        ..Default::default()
    }]));
    assert!(m.devices.is_empty());
    let places: Vec<String> = m.places_entries().iter().map(|e| e.name.clone()).collect();
    assert!(
        !places.iter().any(|n| n == "STICK" || n == "File system"),
        "{places:?}"
    );
    // Even with the stick still known (a list from before), its trash is not read.
    m.devices.push(Device {
        id: "stick".into(),
        path: Some(stick.clone()),
        ..Default::default()
    });
    assert_eq!(m.trash_dirs(), [h.join(".local/share/Trash")]);
    run(&mut m, MAIN, &["plugin trash"]);
    assert_eq!(names(&m, MAIN), ["a.txt", "notes.txt"]);
    // Empty: only the home trash's files.
    m.out.take();
    m.trash_emptied();
    let jobs = m.out.take().jobs;
    let [Job::Delete { paths }] = jobs.as_slice() else {
        panic!("{jobs:?}")
    };
    assert!(paths.iter().all(|p| p.starts_with(&h)), "{paths:?}");
    // A restore aimed at the host trash anyway is refused, nothing moved.
    let aimed = crate::trash::list::list(&host, false);
    let e = crate::trash::list::restore(&aimed[0], &m.roots).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(host.join("files/notes.txt").is_file());
    assert!(host.join("info/notes.txt.trashinfo").is_file());
    assert!(!stick.join("notes.txt").exists());
    // Nor is it unmounted or ejected.
    m.devices.clear();
    m.unmount(
        MAIN,
        &Device {
            id: "stick".into(),
            path: Some(stick),
            ..Default::default()
        },
        true,
    );
    assert!(m.out.mounts.is_empty());
}
