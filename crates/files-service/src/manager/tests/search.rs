//! Search (`s`, `S`) and jumps (`z`, `Z`), with what fd, rg and zoxide
//! would print handed in (`found`); search/tests.rs runs the real tools.

use std::path::Path;

use spectra_files_core::protocol::MAIN;

use super::*;
use crate::fs;
use crate::search::{Batch, Hit, Parse};

fn hit(h: &Path, rel: &str, line: Option<&str>) -> Hit {
    let mut entry = fs::stat(&h.join(rel)).unwrap();
    entry.name = rel.into();
    Hit {
        entry,
        line: line.map(str::to_string),
    }
}

/// `s` (or `S`) with `subject` typed: the run that starts.
fn search(m: &mut Manager, key: &str, subject: &str) -> crate::search::Run {
    run(m, MAIN, &[key]);
    let Ask::Input { id, title, .. } = last_ask(m) else {
        panic!("an input")
    };
    assert!(title.starts_with("Search via"), "{title}");
    m.answer(id, true, subject);
    m.out.take().runs.pop().expect("a run")
}

#[test]
fn s_streams_fd_hits_into_the_tab_as_a_search_folder() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 2"]);
    let r = search(&mut m, "plugin fd", "a");
    assert_eq!(r.parse, Parse::Fd);
    assert_eq!(r.cwd, h);
    assert!(
        r.argv
            .ends_with(&["--no-hidden".into(), "--".into(), "a".into()])
    );
    let v = m.view(MAIN, 0, 0.0).unwrap();
    let s = v.search.expect("a search");
    assert!((s.via.as_str(), s.subject.as_str(), s.running) == ("fd", "a", true));
    assert!(names(&m, MAIN).is_empty(), "nothing found yet");
    // Two batches, as the run streams them.
    m.found(
        r.id,
        Batch {
            hits: vec![hit(&h, "docs/a.txt", None)],
            ..Default::default()
        },
    );
    m.found(
        r.id,
        Batch {
            hits: vec![hit(&h, "docs", None)],
            done: true,
            ..Default::default()
        },
    );
    assert_eq!(
        names(&m, MAIN),
        ["docs", "docs/a.txt"],
        "sorted, folders first"
    );
    assert!(!m.view(MAIN, 0, 0.0).unwrap().search.unwrap().running);
    assert_eq!(m.view(MAIN, 0, 0.0).unwrap().cwd, h.to_string_lossy());
    // Its rows act like any: yank and trash take the real paths.
    run(&mut m, MAIN, &["arrow bot", "yank"]);
    assert_eq!(m.yank.as_ref().unwrap().paths, [h.join("docs/a.txt")]);
    run(&mut m, MAIN, &["remove"]);
    let Ask::Confirm { id, lines, .. } = last_ask(&mut m) else {
        panic!("a confirm")
    };
    assert_eq!(lines, ["a.txt"]);
    m.answer(id, true, "");
    assert_eq!(m.out.take().jobs.len(), 1);
    // Esc goes back to the folder, the cursor where it was.
    run(&mut m, MAIN, &["escape"]);
    assert!(m.view(MAIN, 0, 0.0).unwrap().search.is_none());
    assert_eq!(hovered(&m, MAIN), "notes.txt");
}

#[test]
fn s_shows_rg_lines_and_h_leaves_while_it_runs() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let r = search(&mut m, "plugin rg", "a");
    assert_eq!(r.parse, Parse::Rg);
    assert_eq!(r.argv[0], "rg");
    m.found(
        r.id,
        Batch {
            hits: vec![hit(&h, "docs/a.txt", Some("1: a"))],
            ..Default::default()
        },
    );
    let rows = m.rows(MAIN).unwrap();
    assert_eq!(
        (rows.rows[0].name.as_str(), rows.rows[0].hit.as_str()),
        ("docs/a.txt", "1: a")
    );
    run(&mut m, MAIN, &["leave"]);
    assert_eq!(names(&m, MAIN), ["docs", "pics", "notes.txt", "z.json"]);
    assert_eq!(m.out.take().stop_runs, [r.id], "the run stops");
    m.found(r.id, Batch::default());
    assert_eq!(names(&m, MAIN).len(), 4, "a late batch is dropped");
}

#[test]
fn entering_a_found_folder_leaves_the_search_and_hidden_runs_it_again() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let r = search(&mut m, "search --via=fd", "o");
    m.found(
        r.id,
        Batch {
            hits: vec![hit(&h, "docs", None), hit(&h, "notes.txt", None)],
            ..Default::default()
        },
    );
    run(&mut m, MAIN, &["hidden show"]);
    let again = m.out.take();
    assert_eq!(again.stop_runs, [r.id]);
    let r2 = &again.runs[0];
    assert!(r2.argv.contains(&"--hidden".to_string()) && r2.argv.ends_with(&["o".into()]));
    m.found(
        r2.id,
        Batch {
            hits: vec![hit(&h, "docs", None)],
            ..Default::default()
        },
    );
    run(&mut m, MAIN, &["enter"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
    assert!(m.tab(MAIN).unwrap().search.is_none());
    assert_eq!(m.out.take().zoxide, [h.join("docs")], "fed to zoxide");
}

#[test]
fn search_do_ctrl_s_and_a_gone_hit() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["search_do --via=fd --args='-d 3' x"]);
    let r = m.out.take().runs.pop().unwrap();
    assert!(
        r.argv
            .ends_with(&["-d".into(), "3".into(), "--".into(), "x".into()])
    );
    m.found(
        r.id,
        Batch {
            hits: vec![hit(&h, "pics/x.png", None), hit(&h, "docs/a.txt", None)],
            ..Default::default()
        },
    );
    std::fs::remove_file(h.join("pics/x.png")).unwrap();
    m.changed(&h.join("pics"));
    assert_eq!(names(&m, MAIN), ["docs/a.txt"]);
    run(&mut m, MAIN, &["toggle", "escape --search"]);
    assert!(m.tab(MAIN).unwrap().search.is_none(), "Ctrl+s ends it");
    run(&mut m, MAIN, &["plugin fd"]);
    assert!(last_ask(&mut m) != Ask::input(0, "", String::new(), 0, "top", false));
    run(&mut m, MAIN, &["places", "plugin rg"]);
    assert!(
        m.out.take().notices[0]
            .1
            .text
            .contains("No files to search here")
    );
}

fn fuzzy(m: &mut Manager, key: &str) -> (u64, String, crate::search::Run) {
    run(m, MAIN, &[key]);
    let mut out = m.out.take();
    let Some((
        _,
        Ask::Fuzzy {
            id, base, items, ..
        },
    )) = out.asks.pop()
    else {
        panic!("a fuzzy list")
    };
    assert!(items.is_empty(), "items stream in");
    (id, base, out.runs.pop().expect("a run"))
}

#[test]
fn z_lists_zoxide_streams_and_jumps() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let (id, base, r) = fuzzy(&mut m, "plugin zoxide");
    assert_eq!(base, "");
    assert_eq!(r.argv[..3], ["zoxide", "query", "--list"]);
    assert_eq!(r.argv.last().unwrap(), &h.to_string_lossy());
    let pics = h.join("pics").to_string_lossy().into_owned();
    m.found(
        r.id,
        Batch {
            items: vec![pics.clone()],
            done: true,
            ..Default::default()
        },
    );
    assert_eq!(
        m.out.take().ask_more,
        [(MAIN.into(), id, vec![pics.clone()], true)]
    );
    m.answer(id, true, &pics);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("pics"));
    assert_eq!(m.out.take().zoxide, [h.join("pics")]);
}

#[test]
fn z_lists_the_files_under_the_folder_and_reveals_or_enters() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    let (id, base, r) = fuzzy(&mut m, "plugin fzf");
    assert_eq!(
        (base.as_str(), r.parse),
        (h.to_str().unwrap(), Parse::Files)
    );
    m.answer(id, true, "docs/b.md");
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
    assert_eq!(hovered(&m, MAIN), "b.md");
    assert_eq!(m.out.take().stop_runs, [r.id], "the list stops once chosen");
    run(&mut m, MAIN, &["leave"]);
    let (id, _, _) = fuzzy(&mut m, "plugin fzf");
    m.answer(id, true, "pics/");
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("pics"));
    let (id, _, r) = fuzzy(&mut m, "plugin fzf");
    m.answer(id, false, "");
    assert_eq!(m.out.take().stop_runs, [r.id], "cancelled: stopped");
}

#[test]
fn zoxide_learns_folders_entered_unless_turned_off() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    run(&mut m, MAIN, &["arrow 0"]);
    assert!(m.out.take().zoxide.is_empty(), "no folder entered");
    run(&mut m, MAIN, &["enter", "leave"]);
    assert_eq!(m.out.take().zoxide, [h.join("docs"), h.clone()]);
    run(&mut m, MAIN, &["places"]);
    assert!(m.out.take().zoxide.is_empty(), "Places is no folder");
    m.cfg.zoxide.update_db = false;
    run(&mut m, MAIN, &["cd ~/docs"]);
    assert!(m.out.take().zoxide.is_empty());
}

/// A live check limited to its own folders: fd and rg walk only from
/// within them and stay on their file system; nothing found outside (a
/// link out, zoxide's other folders) is listed.
#[test]
fn limited_searches_and_jumps_stay_within_the_roots() {
    let (t, h) = tree();
    let out = t.path().join("host");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("secret.txt"), "s").unwrap();
    std::os::unix::fs::symlink(&out, h.join("door")).unwrap();
    let mut m = mgr(&h);
    m.roots = crate::roots::Roots::only([h.clone()]);

    let r = search(&mut m, "plugin fd", "t");
    assert_eq!(r.argv[..2], ["fd".to_string(), "--one-file-system".into()]);
    m.found(
        r.id,
        Batch {
            hits: vec![
                hit(&h, "docs/a.txt", None),
                hit(&h, "door/secret.txt", None),
            ],
            done: true,
            ..Default::default()
        },
    );
    assert_eq!(names(&m, MAIN), ["docs/a.txt"]);
    run(&mut m, MAIN, &["escape --search"]);

    let (id, _, r) = fuzzy(&mut m, "plugin zoxide");
    let pics = h.join("pics").to_string_lossy().into_owned();
    m.found(
        r.id,
        Batch {
            items: vec![pics.clone(), out.to_string_lossy().into_owned()],
            done: true,
            ..Default::default()
        },
    );
    assert_eq!(m.out.take().ask_more, [(MAIN.into(), id, vec![pics], true)]);
    m.answer(id, false, "");

    let (id, _, r) = fuzzy(&mut m, "plugin fzf");
    assert_eq!(r.argv[1], "--one-file-system");
    m.found(
        r.id,
        Batch {
            items: vec!["docs/b.md".into(), "door/secret.txt".into(), "door/".into()],
            done: true,
            ..Default::default()
        },
    );
    let more = m.out.take().ask_more;
    assert_eq!(
        more[0].2,
        ["docs/b.md", "door/"],
        "the link itself is inside"
    );
    m.answer(id, false, "");
    m.out.take();

    // Outside: no walk starts, zoxide learns nothing.
    run(&mut m, MAIN, &[&format!("cd '{}'", out.display())]);
    assert!(m.out.take().zoxide.is_empty());
    run(&mut m, MAIN, &["plugin fd"]);
    let Ask::Input { id, .. } = last_ask(&mut m) else {
        panic!("an input")
    };
    m.answer(id, true, "secret");
    run(&mut m, MAIN, &["plugin fzf"]);
    let o = m.out.take();
    assert!(o.runs.is_empty() && o.asks.is_empty(), "{:?}", o.runs);
    assert_eq!(o.notices.len(), 2);
}
