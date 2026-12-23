use std::path::{Path, PathBuf};

use spectra_files_core::Config;
use spectra_files_core::model::{Ask, Mode, PickKind, PickSpec};
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::tasks::Job;

mod clip;
mod extract;
mod mouse;
mod network;
mod owners;
mod phone;
mod picks;
mod places;
mod recent;
mod saving;
mod search;
mod sorting;
mod toolbar;
mod undo;

/// home/{docs/{a.txt,b.md},pics/{x.png},.hidden,notes.txt,z.json}
pub(super) fn tree() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().join("home");
    std::fs::create_dir_all(h.join("docs")).unwrap();
    std::fs::create_dir_all(h.join("pics")).unwrap();
    std::fs::write(h.join("docs/a.txt"), "a").unwrap();
    std::fs::write(h.join("docs/b.md"), "b").unwrap();
    std::fs::write(h.join("pics/x.png"), "png").unwrap();
    std::fs::write(h.join(".hidden"), "").unwrap();
    std::fs::write(h.join("notes.txt"), "n").unwrap();
    std::fs::write(h.join("z.json"), "{}").unwrap();
    (t, h)
}

pub(super) fn mgr(h: &Path) -> Manager {
    Manager::new(Config::default(), h.to_path_buf())
}

pub(super) fn names(m: &Manager, sid: &str) -> Vec<String> {
    m.tab(sid)
        .unwrap()
        .items
        .iter()
        .map(|e| e.name.clone())
        .collect()
}

pub(super) fn hovered(m: &Manager, sid: &str) -> String {
    m.tab(sid).unwrap().hovered().unwrap().name.clone()
}

pub(super) fn run(m: &mut Manager, sid: &str, cmds: &[&str]) {
    for c in cmds {
        m.run(sid, c);
    }
}

/// The last ask's id and the ask.
pub(super) fn last_ask(m: &mut Manager) -> Ask {
    m.out.take().asks.pop().expect("an ask").1
}

#[test]
fn lists_and_moves_like_yazi() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    assert_eq!(names(&m, MAIN), ["docs", "pics", "notes.txt", "z.json"]);
    run(&mut m, MAIN, &["arrow next", "arrow next"]);
    assert_eq!(hovered(&m, MAIN), "notes.txt");
    run(&mut m, MAIN, &["arrow prev", "arrow prev", "arrow prev"]);
    assert_eq!(hovered(&m, MAIN), "z.json", "prev wraps");
    run(&mut m, MAIN, &["arrow top", "arrow 2"]);
    assert_eq!(hovered(&m, MAIN), "notes.txt");
    run(&mut m, MAIN, &["arrow 99"]);
    assert_eq!(hovered(&m, MAIN), "z.json", "numbers stop at the end");
    run(&mut m, MAIN, &["arrow -50%"]);
    assert_eq!(hovered(&m, MAIN), "docs", "half of 20 rows, clamped");
    run(&mut m, MAIN, &["hidden toggle"]);
    assert_eq!(names(&m, MAIN)[2], ".hidden");
    run(&mut m, MAIN, &["hidden hide", "sort size --reverse=yes"]);
    assert_eq!(names(&m, MAIN), ["pics", "docs", "z.json", "notes.txt"]);
}

#[test]
fn enters_leaves_and_keeps_history() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow next", "enter"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("pics"));
    run(&mut m, MAIN, &["leave"]);
    assert_eq!(hovered(&m, MAIN), "pics", "back on the folder it came from");
    run(&mut m, MAIN, &["back"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("pics"));
    run(&mut m, MAIN, &["forward"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h);
    run(&mut m, MAIN, &["cd ~/docs"]);
    assert_eq!(names(&m, MAIN), ["a.txt", "b.md"]);
    run(&mut m, MAIN, &["cd ~/notes.txt"]);
    assert_eq!(hovered(&m, MAIN), "notes.txt", "cd to a file hovers it");
    run(&mut m, MAIN, &["arrow top", "open"]);
    assert_eq!(
        m.tab(MAIN).unwrap().cwd,
        h.join("docs"),
        "open on a folder enters"
    );
}

#[test]
fn selection_visual_mode_and_escape() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["toggle", "arrow 1"]);
    assert_eq!(m.tab(MAIN).unwrap().selected.len(), 1);
    run(&mut m, MAIN, &["visual_mode", "arrow next", "arrow next"]);
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert_eq!(v.mode, Mode::Select);
    assert_eq!(v.selected, [0, 1, 2, 3]);
    assert_eq!(v.selected_count, 4);
    run(&mut m, MAIN, &["escape"]);
    assert_eq!(
        m.tab(MAIN).unwrap().selected.len(),
        4,
        "escape applies the range"
    );
    run(
        &mut m,
        MAIN,
        &["visual_mode --unset", "arrow prev", "escape"],
    );
    assert_eq!(m.tab(MAIN).unwrap().selected.len(), 2);
    run(&mut m, MAIN, &["toggle_all"]);
    assert_eq!(m.tab(MAIN).unwrap().selected.len(), 2, "inverted");
    run(&mut m, MAIN, &["toggle_all --state=on"]);
    assert_eq!(m.tab(MAIN).unwrap().selected.len(), 4);
    run(&mut m, MAIN, &["escape"]);
    assert!(m.tab(MAIN).unwrap().selected.is_empty());
}

#[test]
fn yank_paste_link_and_remove_become_tasks() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "yank", "cd ~/docs", "paste"]);
    let out = m.out.take();
    assert_eq!(
        out.jobs,
        [Job::Paste {
            srcs: vec![h.join("notes.txt")],
            dir: h.join("docs"),
            cut: false,
            force: false
        }]
    );
    assert_eq!(
        m.view(MAIN, 0, 0.0).unwrap().yanked_count,
        1,
        "a copy stays yanked"
    );
    run(&mut m, MAIN, &["yank --cut", "paste --force"]);
    assert!(matches!(
        &m.out.take().jobs[0],
        Job::Paste {
            cut: true,
            force: true,
            ..
        }
    ));
    assert!(m.yank.is_none(), "a cut paste ends the yank");
    run(&mut m, MAIN, &["toggle", "arrow 1", "toggle", "remove"]);
    match last_ask(&mut m) {
        Ask::Confirm {
            id,
            title,
            lines,
            accept,
            ..
        } => {
            assert_eq!(title, "Trash 2 selected files?");
            assert_eq!(accept, "Move to trash", "the button says what it does");
            assert_eq!(lines, ["a.txt", "b.md"]);
            m.answer(id, true, "");
        }
        a => panic!("{a:?}"),
    }
    assert!(matches!(&m.out.take().jobs[0], Job::Trash { paths } if paths.len() == 2));
    run(&mut m, MAIN, &["remove --permanently"]);
    match last_ask(&mut m) {
        Ask::Confirm {
            title,
            danger,
            accept,
            ..
        } => {
            assert_eq!(title, "Permanently delete 1 selected file?");
            assert!(danger);
            assert_eq!(accept, "Delete");
        }
        a => panic!("{a:?}"),
    }
}

#[test]
fn create_and_rename_with_yazis_prompts() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["create"]);
    let Ask::Input { id, title, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(title, "Create:");
    m.answer(id, true, "new/deep.txt");
    assert!(h.join("new/deep.txt").is_file());
    assert_eq!(hovered(&m, MAIN), "new");
    run(&mut m, MAIN, &["create"]);
    let Ask::Input { id, .. } = last_ask(&mut m) else {
        panic!()
    };
    m.answer(id, true, "fresh/");
    assert!(h.join("fresh").is_dir());
    run(&mut m, MAIN, &["create"]);
    let Ask::Input { id, .. } = last_ask(&mut m) else {
        panic!()
    };
    m.answer(id, true, "notes.txt");
    let Ask::Confirm {
        id, title, body, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(
        (title.as_str(), body.as_str()),
        (
            "Overwrite file?",
            "Will overwrite the following file (the old one goes to the trash; u brings it back):"
        )
    );
    m.answer(id, false, "");
    assert_eq!(std::fs::read_to_string(h.join("notes.txt")).unwrap(), "n");
    run(
        &mut m,
        MAIN,
        &["cd ~/notes.txt", "rename --cursor=before_ext"],
    );
    let Ask::Input {
        id,
        value,
        cursor,
        origin,
        ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(
        (value.as_str(), cursor, origin.as_str()),
        ("notes.txt", 5, "hovered")
    );
    m.answer(id, true, "renamed.txt");
    assert!(h.join("renamed.txt").exists() && !h.join("notes.txt").exists());
    assert_eq!(hovered(&m, MAIN), "renamed.txt");
}

#[test]
fn filter_and_find_as_typed() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["filter --smart"]);
    let Ask::Input { id, live, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(live);
    m.typing(id, "TX");
    assert!(names(&m, MAIN).is_empty(), "upper case is exact");
    m.typing(id, "tx");
    assert_eq!(names(&m, MAIN), ["notes.txt"]);
    m.answer(id, true, "tx");
    run(&mut m, MAIN, &["escape"]);
    assert_eq!(names(&m, MAIN).len(), 4, "escape clears the filter");
    run(&mut m, MAIN, &["find --smart"]);
    let Ask::Input { id, .. } = last_ask(&mut m) else {
        panic!()
    };
    m.typing(id, "o");
    assert_eq!(
        hovered(&m, MAIN),
        "notes.txt",
        "the hovered row counts while typing"
    );
    m.answer(id, true, "o");
    run(&mut m, MAIN, &["find_arrow"]);
    assert_eq!(hovered(&m, MAIN), "z.json");
    run(&mut m, MAIN, &["find_arrow", "find_arrow --previous"]);
    assert_eq!(hovered(&m, MAIN), "z.json", "wraps to docs and back");
}

#[test]
fn tabs_and_quit() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(
        &mut m,
        MAIN,
        &["tab_create --current", "cd ~/docs", "tab_switch 0"],
    );
    assert_eq!(m.sessions[MAIN].tabs.len(), 2);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h);
    run(&mut m, MAIN, &["tab_switch 1 --relative", "tab_swap -1"]);
    assert_eq!(m.sessions[MAIN].tab, 0);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
    run(&mut m, MAIN, &["close"]);
    assert_eq!(m.sessions[MAIN].tabs.len(), 1);
    m.out.take();
    run(&mut m, MAIN, &["close"]);
    assert_eq!(m.out.take().close, [MAIN]);
}

#[test]
fn open_uses_the_rules_and_never_runs_anything_itself() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2", "open"]);
    let s = m.out.take().spawns;
    assert_eq!(s.len(), 1);
    assert_eq!(
        s[0].argv[0], "xdg-terminal-exec",
        "text: $EDITOR in a terminal"
    );
    run(&mut m, MAIN, &["open --interactive"]);
    let Ask::Pick {
        id, options, title, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert_eq!(title, "Open with:");
    assert_eq!(options, ["$EDITOR", "Reveal"]);
    m.answer(id, true, "1");
    assert_eq!(
        m.out.take().spawns[0].argv[2],
        format!("xdg-open '{}'", h.display())
    );
    run(&mut m, MAIN, &["copy path", "copy name_without_ext"]);
    let c = m.out.take().clipboard;
    assert_eq!(c[0].1, h.join("notes.txt").to_string_lossy());
    assert_eq!(c[1].1, "notes");
}

#[test]
fn unknown_commands_say_so() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["plugin smart-enter"]);
    let n = m.out.take().notices;
    assert!(n[0].1.text.contains("not supported"));
    let _ = PickKind::Open;
    let _ = PickSpec::default();
}
