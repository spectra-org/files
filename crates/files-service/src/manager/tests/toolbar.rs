//! The header's toolbar (156): the Places popup, "Move to…" and "Copy
//! to…", a terminal here, the settings page.

use std::path::Path;

use spectra_files_core::protocol::MAIN;

use super::*;
use crate::places::{Device, MountCmd, MountEvent};

fn q(p: &Path) -> String {
    format!("\"{}\"", p.display())
}

fn usb(path: Option<&Path>) -> Device {
    Device {
        id: "vol:1".into(),
        name: "KINGSTON".into(),
        kind: "usb".into(),
        path: path.map(Path::to_path_buf),
        can_mount: path.is_none(),
        can_unmount: path.is_some(),
        can_eject: true,
        removable: true,
        ..Default::default()
    }
}

#[test]
fn move_to_carries_the_selection_until_a_folder_is_chosen() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    // notes.txt and z.json selected (rows: docs, pics, notes.txt, z.json).
    run(&mut m, MAIN, &["arrow 2", "toggle", "arrow 1", "toggle"]);
    run(&mut m, MAIN, &["move_to"]);
    let carry = m.view(MAIN, 0, 0.0).unwrap().carry.expect("carrying");
    assert_eq!((carry.copy, carry.count), (false, 2));
    assert!(m.out.take().jobs.is_empty(), "nothing moves yet");
    // Off to docs, then "Move here".
    let docs = h.join("docs");
    run(&mut m, MAIN, &["arrow top", "enter"]);
    m.run(MAIN, &format!("move_to {}", q(&docs)));
    assert_eq!(
        m.out.take().jobs,
        [Job::Paste {
            srcs: vec![h.join("notes.txt"), h.join("z.json")],
            dir: docs.clone(),
            cut: true,
            force: false
        }]
    );
    assert!(m.view(MAIN, 0, 0.0).unwrap().carry.is_none(), "done");
}

#[test]
fn copy_to_carries_the_hovered_file_and_cancel_drops_it() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "copy_to"]);
    let carry = m.view(MAIN, 0, 0.0).unwrap().carry.unwrap();
    assert_eq!(
        (carry.copy, carry.count, carry.name.as_str()),
        (true, 1, "notes.txt")
    );
    run(&mut m, MAIN, &["move_to --cancel"]);
    assert!(m.view(MAIN, 0, 0.0).unwrap().carry.is_none());
    // Without a carry, a folder given at once takes the targets.
    let pics = h.join("pics");
    m.run(MAIN, &format!("copy_to {}", q(&pics)));
    assert!(matches!(
        m.out.take().jobs.as_slice(),
        [Job::Paste { cut: false, srcs, .. }] if srcs == &[h.join("notes.txt")]
    ));
    // In Places there is nothing to carry.
    run(&mut m, MAIN, &["places", "move_to"]);
    assert!(m.view(MAIN, 0, 0.0).unwrap().carry.is_none());
}

#[test]
fn terminal_opens_the_configured_one_here() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow top", "enter", "terminal"]);
    let s = m.out.take().spawns;
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].argv[0], "xdg-terminal-exec");
    assert_eq!(s[0].argv.len(), 2, "the shell as its command");
    assert_eq!(s[0].cwd, h.join("docs"));
    run(&mut m, MAIN, &["places", "terminal"]);
    let out = m.out.take();
    assert!(out.spawns.is_empty() && out.notices.len() == 1);
}

#[test]
fn the_places_popup_lists_opens_and_ejects_by_name() {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.mount_event(MountEvent::Devices(vec![usb(None)]));
    m.out.take();
    run(&mut m, MAIN, &["places --list"]);
    assert_eq!(m.out.take().places, [MAIN]);
    let rows = m.places_rows();
    assert_eq!(rows[0].name, "Home");
    assert!(
        rows.iter()
            .any(|r| r.name == "KINGSTON" && r.out == "eject")
    );
    assert!(m.tab(MAIN).unwrap().cwd == h, "the tab stays");
    // A row by its name: a folder is gone to (the trash: its view), a drive mounted.
    run(&mut m, MAIN, &["places \"Trash\""]);
    assert!(crate::manager::trash::is_trash(&m.tab(MAIN).unwrap().cwd));
    run(&mut m, MAIN, &["places \"KINGSTON\""]);
    assert!(matches!(
        std::mem::take(&mut m.out.mounts).as_slice(),
        [MountCmd::Mount { .. }]
    ));
    let at = t.path().join("media/KINGSTON");
    std::fs::create_dir_all(&at).unwrap();
    m.mount_event(MountEvent::Devices(vec![usb(Some(&at))]));
    run(&mut m, MAIN, &["cd ~", "eject \"KINGSTON\""]);
    assert!(matches!(
        std::mem::take(&mut m.out.mounts).as_slice(),
        [MountCmd::Eject { .. }]
    ));
    m.out.take();
    run(&mut m, MAIN, &["places \"Nowhere\""]);
    assert_eq!(m.out.take().notices.len(), 1);
}

#[test]
fn settings_is_asked_of_the_service() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["settings"]);
    assert_eq!(m.out.take().settings, [MAIN]);
}

#[test]
fn the_view_says_folders_first() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    assert!(m.view(MAIN, 0, 0.0).unwrap().sort_dir_first);
    run(&mut m, MAIN, &["sort natural --reverse=no --dir-first=no"]);
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(!v.sort_dir_first);
    assert_eq!(v.sort, "natural");
}

#[test]
fn the_view_says_where_back_and_forward_go() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(!v.can_back && !v.can_forward);
    run(&mut m, MAIN, &["arrow top", "enter"]);
    assert!(m.view(MAIN, 0, 0.0).unwrap().can_back);
    run(&mut m, MAIN, &["back"]);
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(!v.can_back && v.can_forward);
}
