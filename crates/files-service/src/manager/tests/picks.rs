use spectra_files_core::model::{Ask, Filter, PickKind, PickSpec};

use super::*;

fn spec(kind: PickKind) -> PickSpec {
    PickSpec {
        kind,
        ..Default::default()
    }
}

#[test]
fn open_picks_a_file_and_enters_folders() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(spec(PickKind::Open));
    assert_eq!(m.tab(&sid).unwrap().cwd, h, "opens at home");
    run(&mut m, &sid, &["open"]);
    assert_eq!(m.tab(&sid).unwrap().cwd, h.join("docs"));
    run(&mut m, &sid, &["arrow next", "open"]);
    let out = m.out.take();
    assert_eq!(out.picked.len(), 1);
    assert_eq!(
        out.picked[0].1.paths,
        [h.join("docs/b.md").to_string_lossy()]
    );
    assert_eq!(out.close, std::slice::from_ref(&sid));
    assert!(!m.sessions.contains_key(&sid), "the session ends");
    let next = m.start_pick(spec(PickKind::Open));
    assert_eq!(
        m.tab(&next).unwrap().cwd,
        h.join("docs"),
        "the next pick opens there"
    );
}

#[test]
fn several_with_visual_mode_only_when_multiple() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(PickSpec {
        multiple: true,
        folder: Some(h.join("docs").to_string_lossy().into()),
        ..spec(PickKind::Open)
    });
    run(&mut m, &sid, &["visual_mode", "arrow next", "open"]);
    let p = &m.out.take().picked[0].1;
    assert_eq!(p.paths.len(), 2);
    assert!(!p.cancelled);
    let sid = m.start_pick(spec(PickKind::Open));
    run(
        &mut m,
        &sid,
        &["cd ~/docs", "toggle_all --state=on", "open"],
    );
    let out = m.out.take();
    assert!(out.picked.is_empty());
    assert!(out.notices[0].1.text.contains("takes one"));
    run(&mut m, &sid, &["quit"]);
    let p = &m.out.take().picked[0].1;
    assert!(p.cancelled && p.paths.is_empty(), "q cancels");
}

#[test]
fn folder_picks_choose_the_folder_you_are_in() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(PickSpec {
        directory: true,
        ..spec(PickKind::Open)
    });
    run(&mut m, &sid, &["arrow 2", "open"]);
    assert!(m.out.take().picked.is_empty(), "a file is no folder");
    run(&mut m, &sid, &["arrow top", "open", "pick_accept"]);
    assert_eq!(
        m.out.take().picked[0].1.paths,
        [h.join("docs").to_string_lossy()]
    );
}

#[test]
fn filters_hide_other_files_and_cycle() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(PickSpec {
        filters: vec![
            Filter {
                name: "JSON".into(),
                globs: vec!["*.json".into()],
                mimes: vec![],
            },
            Filter {
                name: "Text".into(),
                globs: vec![],
                mimes: vec!["text/*".into()],
            },
        ],
        ..spec(PickKind::Open)
    });
    assert_eq!(names(&m, &sid), ["docs", "pics", "z.json"]);
    run(&mut m, &sid, &["pick_filter"]);
    assert_eq!(names(&m, &sid), ["docs", "pics", "notes.txt"]);
    let v = m.view(&sid, 0, 0.0).unwrap();
    assert_eq!(v.pick.unwrap().filter, Some(1));
}

#[test]
fn an_apps_choices_change_and_go_back_with_the_pick() {
    use spectra_files_core::model::Choice;
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let id = m.start_pick(PickSpec {
        kind: PickKind::Open,
        choices: vec![
            Choice {
                id: "ro".into(),
                label: "Read-only".into(),
                options: vec![],
                value: "false".into(),
            },
            Choice {
                id: "enc".into(),
                label: "Encoding".into(),
                options: vec![
                    ("utf8".into(), "UTF-8".into()),
                    ("l1".into(), "Latin-1".into()),
                ],
                value: "utf8".into(),
            },
        ],
        ..Default::default()
    });
    m.out.take();
    m.run(&id, "pick_choice ro");
    m.run(&id, "pick_choice enc l1");
    let v = m.view(&id, 0, 0.0).unwrap();
    let shown: Vec<String> = v.pick.unwrap().choices.iter().map(|c| c.shown()).collect();
    assert_eq!(shown, ["on", "Latin-1"]);
    // C: the list; Enter moves the one under the cursor on.
    m.run(&id, "pick_choice");
    let Ask::Pick { id: a, options, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(options, ["Read-only: on", "Encoding: Latin-1"]);
    m.answer(a, true, "1");
    let Ask::Pick { options, .. } = last_ask(&mut m) else {
        panic!("listed again")
    };
    assert_eq!(options[1], "Encoding: UTF-8");
    run(&mut m, &id, &["cd docs", "arrow top", "open"]);
    let (_, r) = m.out.take().picked.pop().unwrap();
    assert_eq!(
        r.choices,
        [
            ("ro".to_string(), "true".to_string()),
            ("enc".into(), "utf8".into())
        ]
    );
}

#[test]
fn escape_with_nothing_to_escape_cancels_and_counts_the_selection() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let sid = m.start_pick(PickSpec {
        multiple: true,
        folder: Some(h.join("docs").to_string_lossy().into()),
        ..spec(PickKind::Open)
    });
    run(&mut m, &sid, &["toggle", "arrow next", "toggle"]);
    assert_eq!(m.view(&sid, 0, 0.0).unwrap().selected_count, 2);
    run(&mut m, &sid, &["escape"]);
    assert!(
        m.out.take().picked.is_empty(),
        "Esc clears the selection first"
    );
    run(&mut m, &sid, &["escape"]);
    let p = &m.out.take().picked[0].1;
    assert!(p.cancelled, "then cancels");
}

#[test]
fn mime_filters_match_every_type_a_name_may_have() {
    let (_t, h) = tree();
    std::fs::write(h.join("Termine.ICS"), "BEGIN:VCALENDAR").unwrap();
    std::fs::write(h.join("card.vcf"), "BEGIN:VCARD").unwrap();
    let only = |mime: &str| PickSpec {
        filters: vec![Filter {
            name: "x".into(),
            globs: vec![],
            mimes: vec![mime.into()],
        }],
        ..spec(PickKind::Open)
    };
    let mut m = mgr(&h);
    // An alias of the type mime_guess knows, with parameters, any case.
    for mime in [
        "text/calendar",
        "TEXT/x-vcalendar",
        "application/ics; charset=utf-8",
    ] {
        let sid = m.start_pick(only(mime));
        assert_eq!(names(&m, &sid), ["docs", "pics", "Termine.ICS"], "{mime}");
    }
    for mime in ["text/vcard", "text/x-vcard", "text/directory"] {
        let sid = m.start_pick(only(mime));
        assert_eq!(names(&m, &sid), ["docs", "pics", "card.vcf"], "{mime}");
    }
}
