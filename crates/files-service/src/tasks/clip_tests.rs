//! Clipboard pastes, with a fake clipboard.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_files_core::model::TaskState;

use super::*;
use crate::clipboard::{Clipboard, FakeClipboard, offer};

fn paste(clip: Arc<FakeClipboard>, dir: &Path, fallback: Option<(Vec<PathBuf>, bool)>) -> Ended {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let mut q = Tasks::new(
        1,
        None,
        Arc::new(move |id, r| {
            let _ = tx.lock().unwrap().send((id, r));
        }),
    )
    .with_clipboard(clip);
    q.push(Job::PasteClip {
        dir: dir.to_path_buf(),
        force: false,
        fallback,
        token: 7,
    });
    let (id, r) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    q.finish(id, r).unwrap()
}

fn listed(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn a_picture_becomes_a_new_png_that_undo_knows() {
    let t = tempfile::tempdir().unwrap();
    let clip = Arc::new(FakeClipboard::with(&[
        ("image/jpeg", b"jpeg"),
        ("image/png", b"PNGDATA"),
    ]));
    let end = paste(clip, t.path(), None);
    assert_eq!(end.info.state, TaskState::Done);
    let files = listed(t.path());
    assert_eq!(files.len(), 1);
    assert!(
        files[0].starts_with("Pasted image 20") && files[0].ends_with(".png"),
        "{files:?}"
    );
    assert_eq!(std::fs::read(t.path().join(&files[0])).unwrap(), b"PNGDATA");
    assert_eq!(end.recs.len(), 1, "one made file for u");
    assert!(end.info.log.last().unwrap().starts_with("Pasted image as "));
}

#[test]
fn text_becomes_a_txt_and_nothing_is_overwritten() {
    let t = tempfile::tempdir().unwrap();
    let clip = Arc::new(FakeClipboard::with(&[(
        "text/plain;charset=utf-8",
        b"hello",
    )]));
    paste(clip.clone(), t.path(), None);
    paste(clip, t.path(), None);
    let files = listed(t.path());
    assert_eq!(files.len(), 2, "{files:?}");
    for f in &files {
        assert!(f.starts_with("Pasted text ") && f.ends_with(".txt"));
        assert_eq!(std::fs::read(t.path().join(f)).unwrap(), b"hello");
    }
}

#[test]
fn files_are_copied_and_a_taken_name_gets_a_new_one() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("to")).unwrap();
    std::fs::write(d.join("a.txt"), "a").unwrap();
    std::fs::write(d.join("to/a.txt"), "old").unwrap();
    let clip = Arc::new(FakeClipboard::default());
    clip.write(offer(&[d.join("a.txt")], false)).unwrap();
    paste(clip.clone(), &d.join("to"), None);
    assert_eq!(std::fs::read_to_string(d.join("to/a.txt")).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(d.join("to/a_1.txt")).unwrap(), "a");
    assert!(d.join("a.txt").exists());
    assert!(
        clip.held("text/uri-list").is_some(),
        "a copy stays on the clipboard"
    );
}

#[test]
fn a_cut_moves_and_empties_the_clipboard() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("to")).unwrap();
    std::fs::write(d.join("a.txt"), "a").unwrap();
    let clip = Arc::new(FakeClipboard::default());
    clip.write(offer(&[d.join("a.txt")], true)).unwrap();
    paste(clip.clone(), &d.join("to"), None);
    assert!(!d.join("a.txt").exists() && d.join("to/a.txt").exists());
    assert!(clip.held.lock().unwrap().is_empty());
}

#[test]
fn an_empty_clipboard_uses_what_files_yanked_or_says_so() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("to")).unwrap();
    std::fs::write(d.join("a.txt"), "a").unwrap();
    let end = paste(Arc::new(FakeClipboard::default()), &d.join("to"), None);
    assert_eq!(end.info.state, TaskState::Failed);
    assert!(
        end.info
            .log
            .last()
            .unwrap()
            .contains("no files, picture or text")
    );
    let end = paste(
        Arc::new(FakeClipboard::default()),
        &d.join("to"),
        Some((vec![d.join("a.txt")], false)),
    );
    assert_eq!(end.info.state, TaskState::Done);
    assert!(d.join("to/a.txt").exists());
}

#[test]
fn text_on_the_clipboard_wins_over_an_older_yank() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("a.txt"), "a").unwrap();
    let clip = Arc::new(FakeClipboard::with(&[("text/plain", b"newer")]));
    paste(clip, d, Some((vec![d.join("a.txt")], false)));
    assert_eq!(listed(d).len(), 2);
    assert!(!d.join("a_1.txt").exists());
}

#[test]
fn a_broken_clipboard_is_said() {
    let t = tempfile::tempdir().unwrap();
    let clip = Arc::new(FakeClipboard::default());
    *clip.broken.lock().unwrap() = Some("no compositor".into());
    let end = paste(clip, t.path(), None);
    assert_eq!(end.info.state, TaskState::Failed);
    assert!(
        end.info
            .log
            .last()
            .unwrap()
            .contains("Can't read the clipboard: no compositor")
    );
}

#[test]
fn nothing_is_written_outside_the_roots() {
    let t = tempfile::tempdir().unwrap();
    let inside = t.path().join("in");
    std::fs::create_dir_all(&inside).unwrap();
    let outside = t.path().join("out");
    std::fs::create_dir_all(&outside).unwrap();
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let mut q = Tasks::new(
        1,
        None,
        Arc::new(move |id, r| {
            let _ = tx.lock().unwrap().send((id, r));
        }),
    )
    .with_roots(crate::roots::Roots::only([inside]))
    .with_clipboard(Arc::new(FakeClipboard::with(&[("text/plain", b"x")])));
    q.push(Job::PasteClip {
        dir: outside.clone(),
        force: false,
        fallback: None,
        token: 1,
    });
    let (id, r) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(q.finish(id, r).unwrap().info.state, TaskState::Failed);
    assert!(listed(&outside).is_empty());
}
