//! The window's mouse: a drop is a task like a paste, never the yank.

use spectra_files_core::protocol::MAIN;

use super::*;

fn q(p: &Path) -> String {
    format!("\"{}\"", p.display())
}

#[test]
fn a_drop_moves_copies_or_links_as_a_task_and_leaves_the_yank() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "yank"]);
    m.out.take();
    let docs = h.join("docs");
    let notes = h.join("notes.txt");
    let z = h.join("z.json");
    m.run(
        MAIN,
        &format!("drop {} -- {} {}", q(&docs), q(&notes), q(&z)),
    );
    assert_eq!(
        m.out.take().jobs,
        [Job::Paste {
            srcs: vec![notes.clone(), z.clone()],
            dir: docs.clone(),
            cut: true,
            force: false
        }],
        "a plain drop moves"
    );
    m.run(MAIN, &format!("drop {} --copy -- {}", q(&docs), q(&notes)));
    assert!(matches!(
        &m.out.take().jobs[0],
        Job::Paste { cut: false, .. }
    ));
    m.run(MAIN, &format!("drop {} --link -- {}", q(&docs), q(&notes)));
    assert!(matches!(
        &m.out.take().jobs[0],
        Job::Link {
            relative: false,
            ..
        }
    ));
    assert_eq!(
        m.yank.as_ref().map(|y| y.paths.clone()),
        Some(vec![notes]),
        "the yank stays"
    );
}

#[test]
fn a_drop_skips_what_cannot_go_there() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let docs = h.join("docs");
    // Moving a file onto its own folder: nothing to do.
    m.run(
        MAIN,
        &format!("drop {} -- {}", q(&h), q(&h.join("notes.txt"))),
    );
    assert!(m.out.take().jobs.is_empty());
    // A folder into itself or below it: refused, said.
    m.run(MAIN, &format!("drop {} -- {}", q(&docs), q(&docs)));
    m.run(
        MAIN,
        &format!("drop {} --copy -- {}", q(&docs.join("x")), q(&docs)),
    );
    let out = m.out.take();
    assert!(out.jobs.is_empty());
    assert!(!out.notices.is_empty());
    // Onto a file, or into Places: no folder to drop in.
    m.run(
        MAIN,
        &format!("drop {} -- {}", q(&h.join("z.json")), q(&docs)),
    );
    m.run(
        MAIN,
        &format!("drop {} -- {}", crate::manager::places::PLACES, q(&docs)),
    );
    assert!(m.out.take().jobs.is_empty());
    // A copy into the same folder: yazi's `name_1`.
    m.run(
        MAIN,
        &format!("drop {} --copy -- {}", q(&h), q(&h.join("notes.txt"))),
    );
    assert_eq!(m.out.take().jobs.len(), 1);
}

#[test]
fn a_device_row_says_which_button_it_has() {
    use crate::places::Device;
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let stick = |path: Option<PathBuf>, eject: bool| Device {
        id: "vol:1".into(),
        name: "STICK".into(),
        kind: "usb".into(),
        can_mount: path.is_none(),
        can_unmount: path.is_some(),
        path,
        can_eject: eject,
        ..Default::default()
    };
    m.mount_event(crate::places::MountEvent::Devices(vec![stick(
        Some(h.join("docs")),
        true,
    )]));
    run(&mut m, MAIN, &["places"]);
    let out_of = |m: &Manager| {
        let rows = m.rows(MAIN).unwrap().rows;
        rows.iter().find(|r| r.name == "STICK").unwrap().out.clone()
    };
    assert_eq!(out_of(&m), "eject");
    m.mount_event(crate::places::MountEvent::Devices(vec![stick(
        Some(h.join("docs")),
        false,
    )]));
    assert_eq!(out_of(&m), "unmount");
    m.mount_event(crate::places::MountEvent::Devices(vec![stick(None, false)]));
    assert_eq!(out_of(&m), "");
    let home = m.rows(MAIN).unwrap().rows[0].clone();
    assert_eq!(home.out, "", "a folder has none");
}

#[test]
fn reveal_goes_to_the_folder_with_the_row_hovered() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["cd ~/docs"]);
    m.run(MAIN, &format!("reveal {}", q(&h.join("pics"))));
    assert_eq!(m.tab(MAIN).unwrap().cwd, h);
    assert_eq!(
        hovered(&m, MAIN),
        "pics",
        "a folder is hovered, not entered"
    );
    m.run(MAIN, &format!("reveal {}", q(&h.join("docs/b.md"))));
    assert_eq!(hovered(&m, MAIN), "b.md");
    run(&mut m, MAIN, &["back"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h, "in the history like cd");
}
