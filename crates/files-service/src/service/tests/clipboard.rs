//! Ctrl+C reaches the system clipboard, Ctrl+V reads it.

use crate::clipboard::FakeClipboard;

use super::*;

#[spectra_rt::test]
async fn copy_goes_out_and_a_pasted_picture_comes_in() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let clip = Arc::new(FakeClipboard::default());
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    o.clipboard = Some(clip.clone());
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        // notes.txt is the second row.
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["arrow next".into(), "yank --clipboard".into()],
        })
        .await
        .unwrap();
        for _ in 0..100 {
            if clip.held("text/uri-list").is_some() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        let want = format!("file://{}\r\n", h.join("notes.txt").display());
        assert_eq!(clip.held("text/uri-list").unwrap(), want.as_bytes());

        // Another app puts a picture on it; Ctrl+V in docs makes a file.
        *clip.held.lock().unwrap() = vec![("image/png".into(), b"PNG".to_vec())];
        w.send(&ClientMsg::Run {
            seq: 2,
            run: vec!["arrow top".into(), "enter".into(), "paste".into()],
        })
        .await
        .unwrap();
        let said = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Notice(n) if n.text.starts_with("Pasted image as ") => Some(n.text),
                _ => None,
            })
            .await
            .unwrap();
        assert!(said.ends_with("(u undoes)"), "{said}");
        let made: Vec<_> = std::fs::read_dir(h.join("docs"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("Pasted image "))
            .collect();
        assert_eq!(made.len(), 1);
    })
    .await;
}

#[spectra_rt::test]
async fn a_clipboard_that_cannot_be_written_says_so() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let clip = Arc::new(FakeClipboard::default());
    *clip.broken.lock().unwrap() = Some("no compositor".into());
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    o.clipboard = Some(clip);
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["yank --clipboard".into()],
        })
        .await
        .unwrap();
        let said = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Notice(n) => Some(n.text),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(said, "Can't copy to the clipboard: no compositor");
    })
    .await;
}
