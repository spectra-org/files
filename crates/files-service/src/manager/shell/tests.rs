use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::manager::tests::{last_ask, mgr, run, tree};
use crate::tasks::Job;

#[test]
fn options_and_the_raw_template() {
    let (c, t) = parse("shell --block --interactive");
    assert!(c.flag("block") && c.flag("interactive"));
    assert_eq!(t, "");
    let (c, t) = parse("shell 'zip -r .zip %h' --cursor=7 --interactive");
    assert_eq!((t.as_str(), c.opt("cursor")), ("zip -r .zip %h", Some("7")));
    let (c, t) = parse("shell --orphan -- echo %s | xclip -i -- 'a b'");
    assert!(c.flag("orphan"));
    assert_eq!(t, "echo %s | xclip -i -- 'a b'");
    assert_eq!(parse("shell \"$SHELL\" --block").1, "$SHELL");
    assert_eq!(parse("shell 'a -- b'").1, "a -- b");
    let (c, _) = parse("shell --confirm 'x'");
    assert!(
        c.flag("confirm"),
        "kept, and nothing reads it (yazi 26 has none)"
    );
}

#[test]
fn semicolon_asks_then_runs_a_task_with_its_output() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.login_shell = "/bin/fish".into();
    run(&mut m, MAIN, &["cd docs", "toggle_all --state=on"]);
    run(&mut m, MAIN, &["shell --interactive"]);
    let Ask::Input {
        id,
        title,
        value,
        history,
        body,
        hint_empty,
        hint_percent,
        ..
    } = last_ask(&mut m)
    else {
        panic!("an input");
    };
    assert_eq!((title.as_str(), value.as_str()), ("Shell:", ""));
    assert!(body.is_empty());
    assert_eq!(hint_empty, "Up: earlier commands");
    assert_eq!(hint_percent, "%h → a.txt (hovered) · %s → 2 files");
    assert!(history.is_empty());
    m.answer(id, true, "wc -l %s > out.txt");
    let out = m.out.take();
    assert!(out.history);
    let [
        Job::Process {
            spawn,
            capture: true,
            kind: "shell",
            title,
            token: None,
        },
    ] = out.jobs.as_slice()
    else {
        panic!("one shell task: {:?}", out.jobs);
    };
    assert_eq!(title, "wc -l %s > out.txt");
    assert_eq!(spawn.argv[..2], ["/bin/fish", "-c"]);
    let a = h.join("docs/a.txt").display().to_string();
    let b = h.join("docs/b.md").display().to_string();
    assert_eq!(spawn.argv[2], format!("wc -l {a} {b} > out.txt"));
    assert_eq!(spawn.cwd, h.join("docs"));
    // The prompt remembers it, latest last, once.
    run(&mut m, MAIN, &["shell --interactive"]);
    let Ask::Input { id, history, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(history, ["wc -l %s > out.txt"]);
    m.answer(id, true, "ls");
    run(&mut m, MAIN, &["shell --interactive"]);
    let Ask::Input { id, history, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(history, ["wc -l %s > out.txt", "ls"]);
    m.answer(id, false, "");
    assert!(m.out.take().jobs.is_empty(), "Esc runs nothing");
}

#[test]
fn colon_blocks_in_the_terminal_and_orphans_detach() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.login_shell = "sh".into();
    m.cfg.terminal = vec!["foot".into()];
    run(&mut m, MAIN, &["shell --block --interactive"]);
    let Ask::Input { id, title, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(title, "Shell (block):");
    m.answer(id, true, "htop");
    let jobs = m.out.take().jobs;
    let [
        Job::Process {
            spawn,
            capture: false,
            ..
        },
    ] = jobs.as_slice()
    else {
        panic!("{jobs:?}")
    };
    assert_eq!(spawn.argv, ["foot", "sh", "-c", "htop"]);
    run(&mut m, MAIN, &["shell --orphan -- mpv %h"]);
    let out = m.out.take();
    assert!(out.jobs.is_empty());
    assert_eq!(out.spawns.len(), 1);
    assert!(out.spawns[0].argv[2].starts_with("mpv /"));
    m.cfg.terminal.clear();
    run(&mut m, MAIN, &["shell 'htop' --block"]);
    let out = m.out.take();
    assert!(
        out.jobs.is_empty() && out.notices.len() == 1,
        "no terminal set"
    );
}

#[test]
fn the_template_and_cursor_fill_the_prompt() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(
        &mut m,
        MAIN,
        &["shell 'zip -r .zip %h' --cursor=7 --interactive"],
    );
    let Ask::Input { value, cursor, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!((value.as_str(), cursor), ("zip -r .zip %h", 7));
    run(&mut m, MAIN, &["places", "shell 'ls'"]);
    let out = m.out.take();
    assert!(
        out.jobs.is_empty() && out.notices.len() == 1,
        "Places is no folder"
    );
}

#[test]
fn the_percent_hint_names_the_hovered_file_and_the_selection() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let hint = |m: &mut crate::manager::Manager| {
        run(m, MAIN, &["shell --interactive"]);
        let Ask::Input {
            id, hint_percent, ..
        } = last_ask(m)
        else {
            panic!("an input");
        };
        m.answer(id, false, "");
        hint_percent
    };
    run(&mut m, MAIN, &["cd docs", "arrow top"]);
    assert_eq!(
        hint(&mut m),
        "%h → a.txt (hovered) · %s → a.txt (selection)"
    );
    run(&mut m, MAIN, &["arrow next", "toggle", "arrow prev"]);
    assert_eq!(hint(&mut m), "%h → a.txt (hovered) · %s → b.md (selection)");
}
