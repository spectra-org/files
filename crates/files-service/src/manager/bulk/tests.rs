use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;

use crate::manager::tests::{last_ask, mgr, names, run, tree};
use crate::tasks::Job;

/// The editor's task: its token and the list file it edits.
fn editor(m: &mut crate::manager::Manager) -> (u64, std::path::PathBuf, Vec<String>) {
    let jobs = m.out.take().jobs;
    let [
        Job::Process {
            spawn,
            capture: false,
            kind: "edit",
            token: Some(t),
            ..
        },
    ] = jobs.as_slice()
    else {
        panic!("an editor task: {jobs:?}");
    };
    let file = std::path::PathBuf::from(spawn.argv.last().unwrap().rsplit(' ').next().unwrap());
    let file = std::path::PathBuf::from(file.to_string_lossy().trim_matches('\''));
    (*t, file, spawn.argv.clone())
}

#[test]
fn r_on_several_files_edits_their_names_then_confirms() {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.tmp = t.path().join("tmp");
    run(
        &mut m,
        MAIN,
        &[
            "cd docs",
            "toggle_all --state=on",
            "rename --cursor=before_ext",
        ],
    );
    let (token, file, argv) = editor(&mut m);
    assert_eq!(argv[0], "xdg-terminal-exec", "in the terminal");
    assert!(
        argv.iter()
            .any(|a| a.contains("${EDITOR:-vi}") || a.contains("$EDITOR")),
        "{argv:?}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a.txt\nb.md");
    std::fs::write(&file, "a.txt\nnotes.md\n").unwrap();
    m.edit_done(token, true);
    assert!(!file.exists(), "the list goes");
    let Ask::Confirm {
        id, title, lines, ..
    } = last_ask(&mut m)
    else {
        panic!("a confirm")
    };
    assert_eq!(
        (title.as_str(), lines.as_slice()),
        ("Rename 1 file?", ["b.md → notes.md".to_string()].as_slice())
    );
    m.answer(id, true, "");
    assert_eq!(names(&m, MAIN), ["a.txt", "notes.md"]);
}

#[test]
fn a_conflict_or_an_editor_error_renames_nothing() {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.tmp = t.path().join("tmp");
    run(
        &mut m,
        MAIN,
        &["cd docs", "toggle_all --state=on", "rename"],
    );
    let (token, file, _) = editor(&mut m);
    std::fs::write(&file, "same\nsame\n").unwrap();
    m.edit_done(token, true);
    let out = m.out.take();
    assert!(out.asks.is_empty());
    assert!(
        out.notices[0].1.text.contains("two files would be"),
        "{:?}",
        out.notices
    );
    run(&mut m, MAIN, &["rename"]);
    let (token, file, _) = editor(&mut m);
    std::fs::write(&file, "x\ny\n").unwrap();
    m.edit_done(token, false);
    let out = m.out.take();
    assert!(out.asks.is_empty() && out.notices[0].1.text.contains("quit with an error"));
    assert_eq!(names(&m, MAIN), ["a.txt", "b.md"]);
}

#[test]
fn a_creates_files_and_folders_from_lines() {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.tmp = t.path().join("tmp");
    run(&mut m, MAIN, &["bulk_create"]);
    let (token, file, _) = editor(&mut m);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
    std::fs::write(&file, "todo.md\nsrc/\nsrc/main.rs\n\n").unwrap();
    m.edit_done(token, true);
    let Ask::Confirm {
        id, title, lines, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(title, "Create 3 files?");
    assert_eq!(lines, ["todo.md", "src/", "src/main.rs"]);
    m.answer(id, true, "");
    assert!(h.join("todo.md").is_file() && h.join("src/main.rs").is_file());
    // A name taken refuses all of it.
    run(&mut m, MAIN, &["bulk_create"]);
    let (token, file, _) = editor(&mut m);
    std::fs::write(&file, "new.txt\nnotes.txt\n").unwrap();
    m.edit_done(token, true);
    assert!(m.out.take().notices[0].1.text.contains("there already"));
    assert!(!h.join("new.txt").exists());
}

#[test]
fn no_terminal_no_bulk_edit() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.cfg.terminal.clear();
    run(&mut m, MAIN, &["bulk_create"]);
    let out = m.out.take();
    assert!(out.jobs.is_empty() && out.notices.len() == 1);
}
