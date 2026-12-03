//! A screen share (155 round 3): a file's preview is not made at all (kind
//! `hidden`, no lines, no picture), names and the cursor stay; after the
//! share the preview comes back on the same file.

use super::*;

async fn preview(w: &mut Link, want: &str) -> spectra_files_core::protocol::Preview {
    w.within(T, |m: ServerMsg| match m {
        ServerMsg::Preview(p) if p.kind == want => Some(*p),
        _ => None,
    })
    .await
    .unwrap_or_else(|| panic!("no {want} preview"))
}

#[spectra_rt::test]
async fn previews_hidden_while_shared() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    with_service(
        opts(t.path(), &h, FakeSpawner::default()),
        |sock| async move {
            let mut host = hello(&sock, "spectra").await;
            let mut w = hello(&sock, "window").await;
            w.send(&ClientMsg::Run {
                seq: 1,
                run: vec!["arrow bot".into()],
            })
            .await
            .unwrap();
            let p = preview(&mut w, "text").await;
            assert!(p.path.ends_with("notes.txt"));
            host.send(&ClientMsg::Host { sharing: true }).await.unwrap();
            let p = preview(&mut w, "hidden").await;
            assert!(p.lines.is_empty() && p.image.is_empty() && p.meta.is_empty());
            // Moving on during the share: still nothing made.
            w.send(&ClientMsg::Run {
                seq: 2,
                run: vec!["arrow top".into(), "arrow bot".into()],
            })
            .await
            .unwrap();
            let v = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::View(v) if v.ack == 2 => Some(v),
                    ServerMsg::Preview(p) if p.kind == "text" => {
                        panic!("a preview during the share")
                    }
                    _ => None,
                })
                .await
                .unwrap();
            assert!(v.sharing);
            host.send(&ClientMsg::Host { sharing: false })
                .await
                .unwrap();
            let p = preview(&mut w, "text").await;
            assert!(p.path.ends_with("notes.txt"), "back on the same file");
            assert_eq!(p.lines, ["n"]);
        },
    )
    .await;
}
