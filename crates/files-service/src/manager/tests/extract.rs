//! "Extract here" through the manager and a real task queue (the service's
//! way: jobs run, a task's password prompt goes to the window and back,
//! `task_ended` hears); archives made by 7zz in a temp home.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use spectra_files_core::model::Ask;
use spectra_files_core::model::TaskState;
use spectra_files_core::protocol::MAIN;

use super::{hovered, last_ask, mgr, names, run, tree};
use crate::manager::Manager;
use crate::tasks::{Job, Tasks};

fn zip(h: &Path, name: &str, args: &[&str]) -> bool {
    let ok = Command::new("7zz")
        .args(["a", "-bso0", "-bsp0"])
        .args(args)
        .arg(h.join(name))
        .args(["a.txt", "b.md"])
        .current_dir(h.join("docs"))
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("skipped: no 7zz");
    }
    ok
}

/// Puts the cursor on `name` in the current folder.
fn hover(m: &mut Manager, name: &str) {
    let i = names(m, MAIN).iter().position(|n| n == name).unwrap();
    run(m, MAIN, &["arrow top", &format!("arrow {i}")]);
    assert_eq!(hovered(m, MAIN), name);
}

struct Rig {
    m: Manager,
    tasks: Tasks,
    rx: mpsc::Receiver<(u64, Result<(), String>)>,
    tokens: HashMap<u64, u64>,
    asks: Vec<Ask>,
    ended: Vec<TaskState>,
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
        tokens: HashMap::new(),
        asks: Vec::new(),
        ended: Vec::new(),
    }
}

impl Rig {
    /// As the service, until every task ended or one waits for an answer.
    fn settle(&mut self) {
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(20), "stuck");
            let out = self.m.out.take();
            self.asks.extend(out.asks.into_iter().map(|(_, a)| a));
            for (id, a) in out.replies {
                self.tasks.reply(id, a);
            }
            for (_, id) in out.ask_done {
                self.asks.retain(|a| a.id() != id);
            }
            for job in out.jobs {
                let token = job.token();
                let id = self.tasks.push(job);
                if let Some(t) = token {
                    self.tokens.insert(id, t);
                }
            }
            for (id, title, body) in self.tasks.prompts() {
                let token = self.tokens.get(&id).copied();
                self.m.task_prompt(token, id, &title, &body);
            }
            if !self.m.out.asks.is_empty() || !self.m.out.replies.is_empty() {
                continue;
            }
            if self.tasks.running() == 0 || !self.asks.is_empty() {
                break;
            }
            let Ok((id, r)) = self.rx.recv_timeout(Duration::from_millis(50)) else {
                continue;
            };
            let error = r.as_ref().err().cloned();
            if let Some(end) = self.tasks.finish(id, r) {
                self.ended.push(end.info.state);
                self.m.task_ended(self.tokens.remove(&id), end, error);
            }
            let cwd = self.m.tab(MAIN).unwrap().cwd.clone();
            self.m.changed(&cwd);
        }
    }

    fn answer(&mut self, ok: bool, value: &str) {
        let a = self.asks.pop().expect("an ask");
        self.m.answer(a.id(), ok, value);
        self.settle();
    }
}

#[test]
fn archives_open_with_extract_here_first() {
    let (_t, h) = tree();
    if !zip(&h, "pack.zip", &[]) {
        return;
    }
    let mut m = mgr(&h);
    hover(&mut m, "pack.zip");
    run(&mut m, MAIN, &["open --interactive"]);
    let Ask::Pick { options, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(options, ["Extract here", "Reveal"]);
    run(&mut m, MAIN, &["open"]);
    let jobs = m.out.take().jobs;
    let [
        Job::Extract {
            archive,
            to,
            noisy: true,
            ..
        },
    ] = jobs.as_slice()
    else {
        panic!("one extraction: {jobs:?}");
    };
    assert_eq!(
        (archive.as_path(), to.as_path()),
        (h.join("pack.zip").as_path(), h.as_path())
    );
    assert!(m.out.spawns.is_empty(), "nothing started outside");
}

#[test]
fn several_archives_are_a_task_each_that_never_asks() {
    let (_t, h) = tree();
    if !(zip(&h, "one.zip", &[]) && zip(&h, "two.zip", &[])) {
        return;
    }
    let mut m = mgr(&h);
    hover(&mut m, "one.zip");
    run(&mut m, MAIN, &["toggle", "arrow 1", "toggle", "open"]);
    let jobs = m.out.take().jobs;
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    assert!(
        jobs.iter()
            .all(|j| matches!(j, Job::Extract { noisy: false, .. }))
    );
}

#[test]
fn extracts_hovers_the_result_and_undo_trashes_it() {
    let (_t, h) = tree();
    if !zip(&h, "pack.zip", &[]) {
        return;
    }
    let mut r = rig(&h);
    hover(&mut r.m, "pack.zip");
    run(&mut r.m, MAIN, &["open"]);
    r.settle();
    assert_eq!(r.ended, [TaskState::Done]);
    assert_eq!(hovered(&r.m, MAIN), "pack", "yazi's track");
    assert_eq!(std::fs::read_to_string(h.join("pack/a.txt")).unwrap(), "a");
    run(&mut r.m, MAIN, &["undo"]);
    r.settle();
    assert!(!h.join("pack").exists(), "undo puts it in the trash");
}

#[test]
fn a_wrong_password_is_asked_again_then_it_extracts() {
    let (_t, h) = tree();
    if !zip(&h, "enc.zip", &["-psecret"]) {
        return;
    }
    let mut r = rig(&h);
    hover(&mut r.m, "enc.zip");
    run(&mut r.m, MAIN, &["open"]);
    r.settle();
    let Some(Ask::Input {
        title,
        secret,
        body,
        ..
    }) = r.asks.last().cloned()
    else {
        panic!("a password ask: {:?}", r.asks);
    };
    assert_eq!(title, "Password for \"enc.zip\":");
    assert!(secret);
    assert_eq!(body, "");
    r.answer(true, "nope");
    let Some(Ask::Input { body, .. }) = r.asks.last().cloned() else {
        panic!("asked again: {:?}", r.asks);
    };
    assert_eq!(body, "Wrong password.");
    r.answer(true, "secret");
    assert_eq!(r.ended, [TaskState::Done]);
    assert_eq!(std::fs::read_to_string(h.join("enc/b.md")).unwrap(), "b");
    assert!(
        r.tasks.infos()[0].log.iter().all(|l| !l.contains("secret")),
        "the password is never logged"
    );
}

#[test]
fn esc_on_the_password_cancels_and_cancel_closes_the_ask() {
    let (_t, h) = tree();
    if !zip(&h, "enc.7z", &["-psecret", "-mhe=on"]) {
        return;
    }
    let before = names(&mgr(&h), MAIN);
    let mut r = rig(&h);
    hover(&mut r.m, "enc.7z");
    run(&mut r.m, MAIN, &["open"]);
    r.settle();
    r.answer(false, "");
    assert_eq!(r.ended, [TaskState::Cancelled]);
    assert_eq!(names(&r.m, MAIN), before, "nothing made");
    // Again, and the task cancelled while it waits: its ask goes away.
    run(&mut r.m, MAIN, &["open"]);
    r.settle();
    assert_eq!(r.asks.len(), 1);
    let id = r.tasks.infos().last().unwrap().id;
    r.tasks.cancel(id);
    r.asks.clear();
    let start = Instant::now();
    while r.ended.len() < 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        if let Ok((id, res)) = r.rx.recv_timeout(Duration::from_millis(50)) {
            let error = res.as_ref().err().cloned();
            let end = r.tasks.finish(id, res).unwrap();
            r.ended.push(end.info.state);
            let token = r.tokens.remove(&id);
            r.m.task_ended(token, end, error);
        }
    }
    assert_eq!(r.ended[1], TaskState::Cancelled);
    let out = r.m.out.take();
    assert_eq!(out.ask_done.len(), 1, "the window's password ask closes");
    assert!(r.m.pending.is_empty());
    assert_eq!(names(&r.m, MAIN), before);
}
