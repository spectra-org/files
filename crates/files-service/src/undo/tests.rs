use std::path::Path;

use super::*;
use crate::ops::Ctl;
use crate::roots::Roots;
use crate::trash::Trash;

fn entry(what: &str, recs: Vec<Rec>) -> Entry {
    Entry::new(what, recs)
}

fn linked(at: &str) -> Rec {
    Rec::Linked {
        at: at.into(),
        target: "t".into(),
    }
}

#[test]
fn a_new_operation_clears_redo_and_marks_a_running_undo_stale() {
    let mut j = Journal::default();
    j.push(entry("a", vec![linked("/a")]));
    j.push(entry("b", vec![linked("/b")]));
    let e = j.take(false).unwrap();
    let t = j.start(false, e, "main");
    j.push(entry("c", vec![linked("/c")]));
    // The undo of b ends after c came: nothing to redo.
    j.end(t, vec![linked("/b2")]).unwrap();
    assert!(j.redo.is_empty());
    assert_eq!(j.labels(), ("c".into(), String::new()));
}

#[test]
fn a_halfway_undo_keeps_the_rest_and_a_refused_one_is_dropped() {
    let mut j = Journal::default();
    j.push(entry("x", vec![linked("/1"), linked("/2"), linked("/3")]));
    let e = j.take(false).unwrap();
    let t = j.start(false, e, "main");
    // Only the last step was undone.
    j.end(t, vec![linked("/3b")]).unwrap();
    assert_eq!(j.undo[0].recs, vec![linked("/1"), linked("/2")]);
    assert_eq!(j.redo[0].recs, vec![linked("/3b")]);
    let e = j.take(false).unwrap();
    let t = j.start(false, e, "main");
    j.end(t, Vec::new()).unwrap();
    assert!(j.undo.is_empty(), "refused: dropped");
    assert!(j.end(t, Vec::new()).is_none(), "only once");
}

#[test]
fn fingerprints_see_changes_a_shallow_one_ignores_a_folders_contents() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("d");
    std::fs::create_dir(&d).unwrap();
    let (s, deep) = (Fp::shallow(&d).unwrap(), Fp::deep(&d).unwrap());
    std::fs::write(d.join("x"), "1").unwrap();
    assert_eq!(Fp::shallow(&d).unwrap(), s);
    assert_ne!(Fp::deep(&d).unwrap(), deep);
    let f = d.join("x");
    let before = Fp::shallow(&f).unwrap();
    std::fs::write(&f, "22").unwrap();
    assert_ne!(Fp::shallow(&f).unwrap(), before);
}

fn trash(t: &Path) -> Trash {
    Trash {
        home: t.join("data/Trash"),
        uid: 1,
    }
}

#[test]
fn made_goes_to_the_trash_and_comes_back_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("copy");
    std::fs::create_dir_all(p.join("in")).unwrap();
    std::fs::write(p.join("in/f"), "f").unwrap();
    let e = entry("copy", vec![Rec::made(&p).unwrap()]);
    let mut done = Vec::new();
    apply::run(
        &e,
        &Ctl::default(),
        Some(&trash(t.path())),
        &Roots::all(),
        &mut done,
    )
    .unwrap();
    assert!(!p.exists());
    let [Rec::Trashed { file, info, .. }] = done.as_slice() else {
        panic!("{done:?}")
    };
    assert!(file.exists() && info.exists());
    let back = entry("copy", done.clone());
    let mut again = Vec::new();
    apply::run(&back, &Ctl::default(), None, &Roots::all(), &mut again).unwrap();
    assert_eq!(std::fs::read_to_string(p.join("in/f")).unwrap(), "f");
    assert!(!info.exists());
}

#[test]
fn undo_writes_only_within_the_roots() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (t.path().join("a"), t.path().join("b"));
    std::fs::write(&b, "b").unwrap();
    let e = entry("rename", vec![Rec::moved(&a, &b).unwrap()]);
    let only = Roots::only([t.path().join("elsewhere")]);
    std::fs::create_dir(t.path().join("elsewhere")).unwrap();
    let mut done = Vec::new();
    let r = apply::run(&e, &Ctl::default(), None, &only, &mut done);
    assert!(r.is_err() && done.is_empty());
    assert!(b.exists() && !a.exists());
}

#[test]
fn a_link_changed_since_stays() {
    let t = tempfile::tempdir().unwrap();
    let at = t.path().join("l");
    std::os::unix::fs::symlink("one", &at).unwrap();
    let e = entry("link", vec![Rec::linked(&at).unwrap()]);
    std::fs::remove_file(&at).unwrap();
    std::os::unix::fs::symlink("two", &at).unwrap();
    let mut done = Vec::new();
    let r = apply::run(&e, &Ctl::default(), None, &Roots::all(), &mut done);
    assert!(r.unwrap_err().contains("changed since"));
    assert_eq!(std::fs::read_link(&at).unwrap(), Path::new("two"));
}
