//! A save pick's file is a row (158): listed first, renamed with `r`,
//! moved with `x` and `p` or a drop, saved where it is; nothing on disk
//! until the app saves.

use spectra_files_core::config::PickRemember;
use spectra_files_core::model::{Ask, Filter, PickKind, PickSpec};

use super::*;

fn save(name: &str, folder: &Path) -> PickSpec {
    PickSpec {
        kind: PickKind::Save,
        name: name.into(),
        folder: Some(folder.to_string_lossy().into()),
        ..Default::default()
    }
}

fn picked(m: &mut Manager) -> Vec<String> {
    m.out.take().picked.pop().expect("picked").1.paths
}

fn notices(m: &mut Manager) -> Vec<String> {
    m.out
        .take()
        .notices
        .into_iter()
        .map(|(_, n)| n.text)
        .collect()
}

#[test]
fn the_row_comes_first_and_enter_saves_it_there_without_writing() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h.join("docs")));
    assert_eq!(names(&m, &sid), ["report.pdf", "a.txt", "b.md"]);
    let t = m.tab(&sid).unwrap();
    assert!(t.items[0].save && t.cursor == 0, "under the cursor");
    let rows = m.rows(&sid).unwrap();
    assert!(rows.rows[0].save && !rows.rows[1].save);
    let v = m.view(&sid, 0, 0.0).unwrap().pick.unwrap();
    assert_eq!(v.saving, ["report.pdf"]);
    assert_eq!(v.save_dir, h.join("docs").to_string_lossy());
    assert!(m.out.take().asks.is_empty(), "no name field");
    assert!(!h.join("docs/report.pdf").exists(), "nothing on disk");
    run(&mut m, &sid, &["open"]);
    assert_eq!(
        picked(&mut m),
        [h.join("docs/report.pdf").to_string_lossy()]
    );
    assert!(!h.join("docs/report.pdf").exists(), "the app writes it");
}

#[test]
fn rename_then_cut_and_paste_into_another_folder() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h.join("docs")));
    m.out.take();
    run(&mut m, &sid, &["rename --cursor=before_ext"]);
    let Ask::Input {
        id,
        title,
        value,
        cursor,
        ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(
        (title.as_str(), value.as_str(), cursor),
        ("Rename:", "report.pdf", 6)
    );
    m.answer(id, true, "final.pdf");
    assert_eq!(names(&m, &sid)[0], "final.pdf");
    run(&mut m, &sid, &["yank --cut"]);
    let v = m.view(&sid, 0, 0.0).unwrap();
    assert!(v.cut && v.yanked == [0] && v.pick.unwrap().save_cut);
    assert!(m.yank.is_none(), "not Files' own yank");
    run(&mut m, &sid, &[&format!("cd {}", h.join("pics").display())]);
    assert_eq!(names(&m, &sid), ["x.png"], "it stays where it was cut");
    run(&mut m, &sid, &["paste"]);
    assert_eq!(names(&m, &sid), ["final.pdf", "x.png"]);
    assert_eq!(hovered(&m, &sid), "final.pdf");
    assert!(m.out.take().jobs.is_empty(), "no file operation");
    run(&mut m, &sid, &["pick_accept"]);
    assert_eq!(picked(&mut m), [h.join("pics/final.pdf").to_string_lossy()]);
}

#[test]
fn a_rename_takes_a_name_not_a_path() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h));
    m.out.take();
    run(&mut m, &sid, &["rename"]);
    let id = last_ask(&mut m).id();
    m.answer(id, true, "docs/x.pdf");
    assert!(notices(&mut m)[0].contains("A name, not a path"));
    assert_eq!(names(&m, &sid)[0], "report.pdf");
}

#[test]
fn a_drop_on_a_folder_moves_it_there() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h.join("docs")));
    let line = format!(
        "drop {} -- {}",
        h.join("pics").display(),
        h.join("docs/report.pdf").display()
    );
    m.out.take();
    m.run(&sid, &line);
    assert_eq!(m.tab(&sid).unwrap().cwd, h.join("pics"));
    assert_eq!(names(&m, &sid)[0], "report.pdf");
    assert!(m.out.take().jobs.is_empty());
}

#[test]
fn saving_over_asks_and_trashes_the_old_file_first() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("a.txt", &h.join("docs")));
    let rows = m.rows(&sid).unwrap();
    assert_eq!(rows.rows[0].sub, "replaces the file of this name");
    m.out.take();
    run(&mut m, &sid, &["open"]);
    let Ask::Confirm { id, title, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(title, "Save over this file?");
    m.answer(id, false, "");
    assert!(m.sessions.contains_key(&sid), "no: back to the list");
    assert!(h.join("docs/a.txt").exists());
    // Enter on another existing file: its name and place.
    run(&mut m, &sid, &["arrow 2", "open"]);
    let id = last_ask(&mut m).id();
    m.answer(id, true, "");
    assert_eq!(picked(&mut m), [h.join("docs/b.md").to_string_lossy()]);
    assert!(!h.join("docs/b.md").exists(), "in the trash");
    assert!(h.join(".local/share/Trash/files/b.md").exists());
    assert_eq!(m.journal.labels().0, "overwrite of b.md");
}

#[test]
fn commands_that_need_a_file_say_not_saved_yet() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h.join("docs")));
    for c in [
        "remove",
        "yank",
        "spot",
        "copy path",
        "open --interactive",
        "move_to",
    ] {
        m.out.take();
        m.run(&sid, c);
        let out = m.out.take();
        assert!(out.asks.is_empty() && out.jobs.is_empty(), "{c}");
        assert!(
            out.notices
                .iter()
                .any(|(_, n)| n.text.starts_with("Not saved yet")),
            "{c}"
        );
    }
    assert!(m.out.take().clipboard.is_empty());
    // The other rows are files as always.
    run(&mut m, &sid, &["arrow next", "remove"]);
    assert!(matches!(last_ask(&mut m), Ask::Confirm { .. }));
}

#[test]
fn escape_drops_a_cut_then_cancels() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(save("report.pdf", &h));
    run(&mut m, &sid, &["yank --cut", "escape"]);
    assert!(!m.view(&sid, 0, 0.0).unwrap().pick.unwrap().save_cut);
    assert!(m.out.take().picked.is_empty());
    run(&mut m, &sid, &["escape"]);
    assert!(m.out.take().picked[0].1.cancelled);
}

#[test]
fn save_files_are_rows_that_move_and_save_together() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(PickSpec {
        kind: PickKind::SaveFiles,
        files: vec!["a.txt".into(), "c.txt".into()],
        folder: Some(h.to_string_lossy().into()),
        ..Default::default()
    });
    assert_eq!(names(&m, &sid)[..2], ["a.txt", "c.txt"]);
    run(
        &mut m,
        &sid,
        &[
            "yank --cut",
            &format!("cd {}", h.join("docs").display()),
            "paste",
        ],
    );
    assert_eq!(names(&m, &sid)[..2], ["a.txt", "c.txt"]);
    m.out.take();
    run(&mut m, &sid, &["pick_accept"]);
    let Ask::Confirm {
        id, title, lines, ..
    } = last_ask(&mut m)
    else {
        panic!("a.txt is there")
    };
    assert_eq!(title, "Save over these files?");
    assert_eq!(lines, [h.join("docs/a.txt").to_string_lossy()]);
    m.answer(id, true, "");
    let p = picked(&mut m);
    assert_eq!(p.len(), 2);
    assert!(p[1].ends_with("docs/c.txt"));
}

#[test]
fn the_type_follows_the_name_and_saves_list_every_file() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let f = |n: &str, g: &[&str]| Filter {
        name: n.into(),
        globs: g.iter().map(|s| s.to_string()).collect(),
        mimes: vec![],
    };
    let sid = m.start_pick(PickSpec {
        filters: vec![
            f("PNG", &["*.png"]),
            f("JPEG", &["*.jpg", "*.jpeg"]),
            f("All", &["*"]),
        ],
        filter: Some(0),
        ..save("photo.JPEG", &h)
    });
    assert!(
        names(&m, &sid).contains(&"notes.txt".to_string()),
        "no filter"
    );
    assert_eq!(m.view(&sid, 0, 0.0).unwrap().pick.unwrap().filter, Some(1));
    run(&mut m, &sid, &["pick_filter"]);
    assert_eq!(
        m.view(&sid, 0, 0.0).unwrap().pick.unwrap().filter,
        Some(1),
        "F: nothing"
    );
    run(&mut m, &sid, &["open"]);
    assert_eq!(m.out.take().picked[0].1.filter, Some(1));
    let sid = m.start_pick(PickSpec {
        filters: vec![f("PNG", &["*.png"])],
        filter: Some(0),
        ..save("notes.md", &h)
    });
    run(&mut m, &sid, &["open"]);
    assert_eq!(
        m.out.take().picked[0].1.filter,
        Some(0),
        "none matches: the app's"
    );
}

#[test]
fn pickers_open_where_the_same_app_last_picked() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let app = |id: &str| PickSpec {
        app_id: id.into(),
        ..save("x.txt", &h)
    };
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..app("org.mozilla.firefox")
    });
    let pics = format!("cd {}", h.join("pics").display());
    let docs = format!("cd {}", h.join("docs").display());
    run(&mut m, &sid, &["yank --cut", &pics, "paste", "pick_accept"]);
    assert!(m.out.take().picks, "kept in state");
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..app("org.gimp.GIMP")
    });
    assert_eq!(
        m.tab(&sid).unwrap().cwd,
        h.join("pics"),
        "a new app: any app's last"
    );
    run(&mut m, &sid, &["yank --cut", &docs, "paste", "pick_accept"]);
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..app("org.mozilla.firefox")
    });
    assert_eq!(m.tab(&sid).unwrap().cwd, h.join("pics"), "its own");
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..app("org.gimp.GIMP")
    });
    assert_eq!(m.tab(&sid).unwrap().cwd, h.join("docs"));
    // The app's own folder wins.
    let sid = m.start_pick(app("org.gimp.GIMP"));
    assert_eq!(m.tab(&sid).unwrap().cwd, h);
    m.cfg.picker.remember = PickRemember::Off;
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..app("org.gimp.GIMP")
    });
    assert_eq!(m.tab(&sid).unwrap().cwd, h, "off: home");
}

#[test]
fn an_app_without_an_id_is_known_by_its_window_class() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.picks
        .dirs
        .insert("firefox".into(), h.join("pics").to_string_lossy().into());
    let sid = m.start_pick(PickSpec {
        folder: None,
        ..save("x.txt", &h)
    });
    run(&mut m, &sid, &["pick_app firefox"]);
    assert_eq!(m.tab(&sid).unwrap().cwd, h.join("pics"));
    assert_eq!(names(&m, &sid)[0], "x.txt", "the row went along");
    let docs = format!("cd {}", h.join("docs").display());
    run(&mut m, &sid, &["yank --cut", &docs, "paste", "pick_accept"]);
    m.out.take();
    assert_eq!(m.picks.dirs["firefox"], h.join("docs").to_string_lossy());
}
