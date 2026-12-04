//! Undo and redo of every operation, through the manager and a real task
//! queue on a temp tree (the service's way: jobs run, `task_ended` hears).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use spectra_files_core::protocol::MAIN;

use super::{mgr, run, tree};
use crate::manager::Manager;
use crate::tasks::Tasks;

type Done = mpsc::Receiver<(u64, Result<(), String>)>;

struct Rig {
    m: Manager,
    tasks: Tasks,
    rx: Done,
    notices: Vec<String>,
    asks: Vec<spectra_files_core::model::Ask>,
}

fn rig(h: &Path) -> Rig {
    let m = mgr(h);
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let tasks = Tasks::new(
        3,
        m.trash.clone(),
        Arc::new(move |id, r| {
            let _ = tx.lock().unwrap().send((id, r));
        }),
    );
    Rig {
        m,
        tasks,
        rx,
        notices: Vec::new(),
        asks: Vec::new(),
    }
}

impl Rig {
    fn run(&mut self, cmds: &[&str]) {
        run(&mut self.m, MAIN, cmds);
        self.settle();
    }

    /// Answers the last ask (an input's text, or yes).
    fn answer(&mut self, value: &str) {
        let ask = self.asks.pop().expect("an ask");
        self.m.answer(ask.id(), true, value);
        self.settle();
    }

    /// Runs every job the manager asked for to its end, as the service does.
    fn settle(&mut self) {
        let mut tokens: HashMap<u64, u64> = HashMap::new();
        loop {
            let out = self.m.out.take();
            self.notices
                .extend(out.notices.into_iter().map(|(_, n)| n.text));
            self.asks.extend(out.asks.into_iter().map(|(_, a)| a));
            for job in out.jobs {
                let token = job.token();
                let id = self.tasks.push(job);
                if let Some(t) = token {
                    tokens.insert(id, t);
                }
            }
            if self.tasks.running() == 0 {
                break;
            }
            let (id, r) = self.rx.recv_timeout(Duration::from_secs(10)).unwrap();
            let error = r.as_ref().err().cloned();
            if let Some(end) = self.tasks.finish(id, r) {
                self.m.task_ended(tokens.remove(&id), end, error);
            }
            // As the service: every session's folder is read again.
            let dirs: Vec<_> = self
                .m
                .sessions
                .values()
                .map(|s| s.tab().cwd.clone())
                .collect();
            for d in dirs {
                self.m.changed(&d);
            }
        }
    }

    fn u(&mut self) {
        self.run(&["undo"]);
    }
    fn redo(&mut self) {
        self.run(&["redo"]);
    }
    fn last(&self) -> &str {
        self.notices.last().map(String::as_str).unwrap_or("")
    }
}

/// Every file under `h` (not the trash) with its text; folders end in `/`.
fn snap(h: &Path) -> BTreeMap<String, String> {
    fn walk(d: &Path, h: &Path, out: &mut BTreeMap<String, String>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(h).unwrap().to_string_lossy().into_owned();
            if rel == ".local" {
                continue;
            }
            let m = std::fs::symlink_metadata(&p).unwrap();
            if m.is_symlink() {
                let to = std::fs::read_link(&p).unwrap();
                out.insert(rel, format!("-> {}", to.display()));
            } else if m.is_dir() {
                out.insert(format!("{rel}/"), String::new());
                walk(&p, h, out);
            } else {
                out.insert(rel, std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(h, h, &mut out);
    out
}

/// `do_it` changes the tree; undo puts it back, redo does it again, undo
/// once more puts it back again.
fn round_trip(r: &mut Rig, h: &Path, do_it: impl FnOnce(&mut Rig)) {
    let before = snap(h);
    do_it(r);
    let after = snap(h);
    assert_ne!(before, after, "the operation changed nothing");
    r.u();
    assert_eq!(snap(h), before, "undo: {}", r.last());
    assert!(r.last().starts_with("Undone: "), "{}", r.last());
    r.redo();
    assert_eq!(snap(h), after, "redo: {}", r.last());
    assert!(r.last().starts_with("Redone: "), "{}", r.last());
    r.u();
    assert_eq!(snap(h), before, "undo again: {}", r.last());
}

#[test]
fn rename_undoes_and_redoes() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    round_trip(&mut r, &h, |r| {
        r.run(&["cd docs", "arrow top", "rename"]);
        r.answer("c.txt");
    });
    assert_eq!(r.m.journal.labels().1, "rename of a.txt → c.txt");
}

#[test]
fn a_rename_over_a_file_trashes_it_first_and_undo_brings_it_back() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    round_trip(&mut r, &h, |r| {
        r.run(&["cd docs", "arrow top", "rename"]);
        r.answer("b.md");
        let ask = r.asks.last().unwrap().clone();
        let spectra_files_core::model::Ask::Confirm { body, .. } = &ask else {
            panic!("{ask:?}")
        };
        assert!(body.contains("goes to the trash"), "{body}");
        r.answer("");
    });
}

#[test]
fn copy_move_link_hardlink_and_trash_undo_and_redo() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    // Copy (a name taken: yazi's `_1`), move, link, hardlink, trash.
    let steps: Vec<&[&str]> = vec![
        &["cd docs", "arrow top", "yank", "paste"],
        &["cd docs", "arrow top", "yank --cut", "leave", "paste"],
        &["arrow top", "yank", "cd pics", "link"],
        &["arrow bot", "yank", "cd pics", "hardlink"],
        &["arrow bot", "remove --force"],
    ];
    for s in steps {
        round_trip(&mut r, &h, |r| r.run(s));
        r.redo();
        r.run(&["cd ~"]);
    }
    // Five operations, each done again: all undo in order.
    let start = {
        let (_t2, h2) = tree();
        snap(&h2)
    };
    for _ in 0..5 {
        r.u();
        assert!(r.last().starts_with("Undone: "), "{}", r.last());
    }
    assert_eq!(snap(&h), start);
    r.u();
    assert_eq!(r.last(), "Already at the oldest change");
}

#[test]
fn create_undo_trashes_only_an_unchanged_new_file() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    round_trip(&mut r, &h, |r| {
        r.run(&["create"]);
        r.answer("new/deep/x.txt");
    });
    round_trip(&mut r, &h, |r| {
        r.run(&["create --dir"]);
        r.answer("fresh");
    });
    // Written to since: refused, nothing trashed, the entry dropped.
    r.run(&["create"]);
    r.answer("kept.txt");
    std::fs::write(h.join("kept.txt"), "work").unwrap();
    r.u();
    assert!(
        r.last().starts_with("Can't undo creation of kept.txt"),
        "{}",
        r.last()
    );
    assert!(r.last().contains("changed since"), "{}", r.last());
    assert_eq!(std::fs::read_to_string(h.join("kept.txt")).unwrap(), "work");
    // A file put in a new folder: refused too.
    r.run(&["create --dir"]);
    r.answer("box");
    std::fs::write(h.join("box/in.txt"), "").unwrap();
    r.u();
    assert!(r.last().contains("changed since"), "{}", r.last());
    assert!(h.join("box/in.txt").exists());
}

#[test]
fn a_moved_file_changed_since_is_not_moved_back() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    r.run(&["arrow bot", "rename"]);
    r.answer("y.json");
    std::fs::write(h.join("y.json"), "{\"changed\":1}").unwrap();
    r.u();
    assert!(r.last().contains("y.json changed since"), "{}", r.last());
    assert!(h.join("y.json").exists() && !h.join("z.json").exists());
    // A file now where it was: refused, nothing replaced.
    r.run(&["rename"]);
    r.answer("w.json");
    std::fs::write(h.join("y.json"), "new").unwrap();
    r.u();
    assert!(r.last().contains("is there now"), "{}", r.last());
    assert_eq!(std::fs::read_to_string(h.join("y.json")).unwrap(), "new");
    assert!(h.join("w.json").exists());
}

#[test]
fn a_trashed_file_emptied_from_the_trash_is_not_restored() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    r.run(&["arrow bot", "remove --force"]);
    let trash = h.join(".local/share/Trash/files/z.json");
    assert!(trash.exists());
    std::fs::remove_file(&trash).unwrap();
    r.u();
    assert!(r.last().contains("z.json is gone"), "{}", r.last());
}

#[test]
fn a_new_operation_clears_redo_and_permanent_delete_is_not_undoable() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    r.run(&["arrow bot", "rename"]);
    r.answer("y.json");
    r.u();
    assert_eq!(r.m.journal.labels().1, "rename of z.json → y.json");
    r.run(&["arrow bot", "rename"]);
    r.answer("x.json");
    assert_eq!(r.m.journal.labels().1, "");
    r.redo();
    assert_eq!(r.last(), "Already at the newest change");
    // `D` journals nothing: `u` undoes the rename before it.
    r.run(&["arrow top", "remove --permanently --force"]);
    r.u();
    assert_eq!(r.last(), "Undone: rename of z.json → x.json");
}

#[test]
fn bulk_rename_and_restore_from_the_trash_view() {
    let (t, h) = tree();
    let mut r = rig(&h);
    r.m.tmp = t.path().join("tmp");
    round_trip(&mut r, &h, |r| {
        r.m.bulk_renamed(
            MAIN,
            &h.join("docs"),
            &[
                ("a.txt".into(), "b.txt.old".into()),
                ("b.md".into(), "a.md".into()),
            ],
        );
        r.settle();
        assert!(r.notices.is_empty(), "{:?}", r.notices);
    });
    assert_eq!(r.m.journal.labels().1, "rename of 2 files");
    r.run(&["arrow bot", "remove --force", "plugin trash", "arrow top"]);
    round_trip(&mut r, &h, |r| r.run(&["trash_restore"]));
}

#[test]
fn the_journal_keeps_the_newest_hundred() {
    let mut j = crate::undo::Journal::default();
    for i in 0..105 {
        j.push(crate::undo::Entry {
            what: format!("op {i}"),
            recs: Vec::new(),
            lost: Some("x".into()),
        });
    }
    assert_eq!(j.undo.len(), crate::undo::KEEP);
    assert_eq!(j.undo[0].what, "op 5");
}

#[test]
fn a_paste_that_replaced_a_file_for_good_says_so() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    r.m.journal.push(crate::undo::Entry {
        what: "paste of a.txt → docs".into(),
        recs: Vec::new(),
        lost: Some("it replaced a.txt for good".into()),
    });
    r.u();
    assert_eq!(
        r.last(),
        "Can't undo paste of a.txt → docs: it replaced a.txt for good"
    );
    // Dropped: the next `u` goes on.
    r.u();
    assert_eq!(r.last(), "Already at the oldest change");
}

#[test]
fn paste_force_trashes_what_it_replaces_and_undo_brings_it_back() {
    let (_t, h) = tree();
    let mut r = rig(&h);
    std::fs::write(h.join("pics/a.txt"), "old").unwrap();
    round_trip(&mut r, &h, |r| {
        r.run(&["cd docs", "arrow top", "yank", "cd ~/pics", "paste --force"])
    });
}

#[test]
fn a_pick_saving_over_a_file_trashes_it_and_undo_brings_it_back() {
    use spectra_files_core::model::{PickKind, PickSpec};
    let (_t, h) = tree();
    let mut r = rig(&h);
    let sid = r.m.start_pick(PickSpec {
        kind: PickKind::Save,
        name: "a.txt".into(),
        folder: Some(h.join("docs").to_string_lossy().into()),
        ..Default::default()
    });
    run(&mut r.m, &sid, &["open"]);
    r.settle();
    r.answer("");
    assert!(
        !h.join("docs/a.txt").exists(),
        "trashed before the app writes"
    );
    r.u();
    assert_eq!(std::fs::read_to_string(h.join("docs/a.txt")).unwrap(), "a");
}
