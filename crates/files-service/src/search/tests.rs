//! The real fd, rg and zoxide on temp folders (a throwaway zoxide
//! database); skipped where they are not installed (the dev shell and the
//! test check have them).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::run::{collect, start};
use super::*;
use crate::preview::installed;

/// t/{.git/, .gitignore (skip/), a/b/note.txt, a/Notes.md, .hid/x.txt, skip/y.txt}
fn tree() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("t");
    for f in ["a/b", ".hid", "skip", ".git"] {
        std::fs::create_dir_all(d.join(f)).unwrap();
    }
    std::fs::write(d.join(".gitignore"), "skip/\n").unwrap();
    std::fs::write(d.join("a/b/note.txt"), "first\nhello world\nhello again\n").unwrap();
    std::fs::write(d.join("a/Notes.md"), "nothing here\n").unwrap();
    std::fs::write(d.join(".hid/x.txt"), "Hello hidden\n").unwrap();
    std::fs::write(d.join("skip/y.txt"), "hello ignored\n").unwrap();
    (t, d)
}

fn run(argv: Vec<String>, cwd: &Path, parse: Parse) -> Batch {
    collect(Run {
        id: 1,
        argv,
        cwd: cwd.to_path_buf(),
        parse,
        env: Vec::new(),
    })
}

fn names(b: &Batch) -> Vec<String> {
    let mut n: Vec<String> = b.hits.iter().map(|h| h.entry.name.clone()).collect();
    n.sort();
    n
}

#[test]
fn fd_finds_names_under_the_folder_as_yazi() {
    if !installed("fd") {
        return;
    }
    let (_t, d) = tree();
    let b = run(search_argv(Via::Fd, "note", false, &[]), &d, Parse::Fd);
    assert!(b.done && b.error.is_none(), "{b:?}");
    // Smart case, regex, ignores and hidden files as the tab shows them.
    assert_eq!(names(&b), ["a/Notes.md", "a/b/note.txt"]);
    let hit = b
        .hits
        .iter()
        .find(|h| h.entry.name == "a/b/note.txt")
        .unwrap();
    assert!(!hit.entry.dir && hit.entry.size > 0, "a real entry");
    let b = run(search_argv(Via::Fd, "^x", true, &[]), &d, Parse::Fd);
    assert_eq!(names(&b), [".hid/x.txt"], "hidden shown: .hid found");
    let b = run(search_argv(Via::Fd, "^b$", false, &[]), &d, Parse::Fd);
    assert!(b.hits[0].entry.dir, "a folder found");
    let b = run(search_argv(Via::Fd, "(", false, &[]), &d, Parse::Fd);
    assert!(
        b.hits.is_empty() && b.error.is_some(),
        "a bad regex says so"
    );
}

#[test]
fn rg_finds_contents_with_the_first_matching_line() {
    if !installed("rg") {
        return;
    }
    let (_t, d) = tree();
    let b = run(search_argv(Via::Rg, "hello", false, &[]), &d, Parse::Rg);
    assert!(b.done && b.error.is_none(), "{b:?}");
    assert_eq!(names(&b), ["a/b/note.txt"], "no hidden, no ignored");
    assert_eq!(b.hits[0].line.as_deref(), Some("2: hello world"));
    let b = run(search_argv(Via::Rg, "hello", true, &[]), &d, Parse::Rg);
    assert_eq!(names(&b), [".hid/x.txt", "a/b/note.txt"], "smart case");
    let b = run(search_argv(Via::Rg, "absent", false, &[]), &d, Parse::Rg);
    assert!(b.done && b.hits.is_empty() && b.error.is_none(), "{b:?}");
}

#[test]
fn files_lists_everything_under_the_folder_for_z() {
    if !installed("fd") {
        return;
    }
    let (_t, d) = tree();
    let mut items = run(files_argv(false), &d, Parse::Files).items;
    items.sort();
    assert_eq!(items, ["a/", "a/Notes.md", "a/b/", "a/b/note.txt"]);
    let items = run(files_argv(true), &d, Parse::Files).items;
    assert!(items.contains(&".hid/x.txt".to_string()));
    assert!(!items.iter().any(|i| i.starts_with(".git/")), "{items:?}");
}

#[test]
fn zoxide_lists_its_folders_from_a_throwaway_database() {
    if !installed("zoxide") {
        return;
    }
    let (t, d) = tree();
    let db = t.path().join("zo");
    std::fs::create_dir_all(&db).unwrap();
    let env = vec![(
        "_ZO_DATA_DIR".to_string(),
        db.to_string_lossy().into_owned(),
    )];
    let a = d.join("a");
    let b = d.join("a/b");
    for (dir, times) in [(&a, 1), (&b, 3)] {
        for _ in 0..times {
            let r = collect(Run {
                id: 1,
                argv: zoxide_add_argv(dir),
                cwd: d.clone(),
                parse: Parse::Lines,
                env: env.clone(),
            });
            assert!(r.error.is_none(), "{r:?}");
        }
    }
    let r = collect(Run {
        id: 2,
        argv: zoxide_argv(&d),
        cwd: d.clone(),
        parse: Parse::Lines,
        env: env.clone(),
    });
    let want: Vec<String> = [&b, &a]
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    assert_eq!(r.items, want, "best first");
    let r = collect(Run {
        id: 3,
        argv: zoxide_argv(&b),
        cwd: d.clone(),
        parse: Parse::Lines,
        env,
    });
    assert_eq!(
        r.items,
        [a.to_string_lossy().into_owned()],
        "not the one you are in"
    );
}

#[test]
fn a_missing_tool_says_so_and_a_stopped_run_ends() {
    let (_t, d) = tree();
    let b = run(vec!["spectra-no-such-tool".into()], &d, Parse::Lines);
    assert_eq!(b.error.as_deref(), Some("needs spectra-no-such-tool"));
    let h = start(
        Run {
            id: 1,
            argv: vec!["sleep".into(), "30".into()],
            cwd: d.clone(),
            parse: Parse::Lines,
            env: Vec::new(),
        },
        || {},
    );
    let t0 = Instant::now();
    h.stop();
    loop {
        if h.take().is_some_and(|b| b.done) {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(5), "killed");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn records_parse_as_fd_and_rg_print_them() {
    let (_t, d) = tree();
    let mut b = Batch::default();
    parse(Parse::Rg, &d, b"./a/b/note.txt\x002:  hello world", &mut b);
    assert_eq!(b.hits[0].entry.name, "a/b/note.txt");
    assert_eq!(b.hits[0].line.as_deref(), Some("2: hello world"));
    parse(Parse::Files, &d, b"./a/b/", &mut b);
    parse(Parse::Files, &d, b"a/Notes.md", &mut b);
    assert_eq!(b.items, ["a/b/", "a/Notes.md"]);
    parse(Parse::Fd, &d, b"./gone.txt", &mut b);
    assert_eq!(b.hits.len(), 1, "a file gone meanwhile is left out");
    assert_eq!(
        search_argv(Via::Fd, "x", false, &["-d".into(), "3".into()]),
        [
            "fd",
            "--regex",
            "--color=never",
            "-0",
            "--no-hidden",
            "-d",
            "3",
            "--",
            "x"
        ]
    );
}
