use std::path::Path;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_files_core::model::TaskState;

use super::*;
use crate::trash::Trash;

type Done = mpsc::Receiver<(u64, Result<(), String>)>;

fn queue(workers: usize, trash: Option<Trash>) -> (Tasks, Done) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    (
        Tasks::new(
            workers,
            trash,
            Arc::new(move |id, r| {
                let _ = tx.lock().unwrap().send((id, r));
            }),
        ),
        rx,
    )
}

fn wait(t: &mut Tasks, rx: &Done) -> u64 {
    let (id, r) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    t.finish(id, r);
    id
}

#[test]
fn pastes_copy_and_move_with_yazis_names() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("to")).unwrap();
    std::fs::write(d.join("a.txt"), "a").unwrap();
    std::fs::write(d.join("to/a.txt"), "old").unwrap();
    std::fs::write(d.join("b.txt"), "b").unwrap();
    let (mut q, rx) = queue(3, None);
    q.push(Job::Paste {
        srcs: vec![d.join("a.txt")],
        dir: d.join("to"),
        cut: false,
        force: false,
    });
    wait(&mut q, &rx);
    assert_eq!(std::fs::read_to_string(d.join("to/a_1.txt")).unwrap(), "a");
    q.push(Job::Paste {
        srcs: vec![d.join("a.txt"), d.join("b.txt")],
        dir: d.join("to"),
        cut: true,
        force: true,
    });
    wait(&mut q, &rx);
    assert_eq!(std::fs::read_to_string(d.join("to/a.txt")).unwrap(), "a");
    assert!(!d.join("a.txt").exists() && d.join("to/b.txt").exists());
    let infos = q.infos();
    assert_eq!(infos.len(), 2);
    assert!(infos.iter().all(|i| i.state == TaskState::Done));
    assert_eq!(infos[0].title, "Copy a.txt → to");
    assert_eq!(infos[1].kind, "move");
}

#[test]
fn trash_delete_links_and_errors() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    for f in ["x", "y", "z"] {
        std::fs::write(d.join(f), f).unwrap();
    }
    let trash = Trash {
        home: d.join("data/Trash"),
        uid: 1,
    };
    let (mut q, rx) = queue(1, Some(trash));
    q.push(Job::Trash {
        paths: vec![d.join("x")],
    });
    q.push(Job::Delete {
        paths: vec![d.join("y")],
    });
    q.push(Job::Link {
        srcs: vec![d.join("z")],
        dir: d.join("data"),
        relative: true,
    });
    q.push(Job::Delete {
        paths: vec![d.join("missing")],
    });
    for _ in 0..4 {
        wait(&mut q, &rx);
    }
    assert!(d.join("data/Trash/files/x").exists() && !d.join("x").exists());
    assert!(!d.join("y").exists());
    assert_eq!(
        std::fs::read_link(d.join("data/z")).unwrap(),
        Path::new("../z")
    );
    let i = q.infos();
    assert_eq!(i[3].state, TaskState::Failed);
    assert!(i[3].log[0].contains("missing"), "{:?}", i[3].log);
    assert_eq!(q.running(), 0);
}

#[test]
fn waiting_tasks_cancel_at_once() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("big"), vec![0u8; 8 << 20]).unwrap();
    let (mut q, rx) = queue(1, None);
    let first = q.push(Job::Paste {
        srcs: vec![d.join("big")],
        dir: d.join("nope-dir"),
        cut: false,
        force: false,
    });
    let second = q.push(Job::Delete {
        paths: vec![d.join("big")],
    });
    assert!(q.cancel(second));
    // It ends at once, as a task that ran would (whoever waits hears).
    assert_eq!(wait(&mut q, &rx), second);
    assert_eq!(wait(&mut q, &rx), first);
    assert!(d.join("big").exists(), "the cancelled delete never ran");
    assert_eq!(q.infos()[1].state, TaskState::Cancelled);
}

#[test]
fn a_process_task_keeps_its_output_and_fails_on_its_exit_code() {
    use crate::open::{FakeSpawner, Spawn};
    let run = |code: i32| {
        let (t, rx) = queue(1, None);
        let fake = FakeSpawner {
            output: vec!["one".into(), "two".into()],
            code,
            ..Default::default()
        };
        let mut t = t.with_spawner(Arc::new(fake.clone()));
        t.push(Job::Process {
            spawn: Spawn {
                argv: vec!["sh".into(), "-c".into(), "echo".into()],
                cwd: "/".into(),
                env: Vec::new(),
            },
            capture: true,
            kind: "shell",
            title: "echo".into(),
            token: None,
        });
        wait(&mut t, &rx);
        assert_eq!(fake.taken().len(), 1);
        t.infos().pop().unwrap()
    };
    let ok = run(0);
    assert_eq!((ok.state, ok.kind.as_str()), (TaskState::Done, "shell"));
    assert_eq!(ok.log, ["one", "two"]);
    let bad = run(2);
    assert_eq!(bad.state, TaskState::Failed);
    assert_eq!(bad.log, ["one", "two", "exit status 2"]);
}

#[test]
fn limited_jobs_never_write_outside_their_roots() {
    let t = tempfile::tempdir().unwrap();
    let (mine, host) = (t.path().join("mine"), t.path().join("host"));
    for d in [&mine, &host] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("f"), "f").unwrap();
    }
    let trash = Trash {
        home: mine.join("data/Trash"),
        uid: 1,
    };
    let (q, rx) = queue(1, Some(trash));
    let mut q = q.with_roots(crate::roots::Roots::only([mine.clone()]));
    let jobs = [
        Job::Delete {
            paths: vec![mine.join("f"), host.join("f")],
        },
        Job::Trash {
            paths: vec![host.join("f")],
        },
        Job::Paste {
            srcs: vec![host.join("f")],
            dir: mine.clone(),
            cut: true,
            force: false,
        },
        Job::Paste {
            srcs: vec![mine.join("f")],
            dir: host.clone(),
            cut: false,
            force: true,
        },
        Job::Link {
            srcs: vec![mine.join("f")],
            dir: host.clone(),
            relative: false,
        },
        Job::Hardlink {
            srcs: vec![mine.join("f")],
            dir: host.clone(),
        },
    ];
    for j in jobs {
        q.push(j);
        wait(&mut q, &rx);
    }
    assert!(q.infos().iter().all(|i| i.state == TaskState::Failed));
    // Nothing happened: not even the allowed file of the mixed delete.
    assert!(mine.join("f").is_file());
    assert_eq!(std::fs::read_dir(&host).unwrap().count(), 1);
    assert_eq!(std::fs::read_to_string(host.join("f")).unwrap(), "f");
    // Within them it works as before.
    q.push(Job::Trash {
        paths: vec![mine.join("f")],
    });
    wait(&mut q, &rx);
    assert_eq!(q.infos().last().unwrap().state, TaskState::Done);
    assert!(mine.join("data/Trash/files/f").is_file());
}
