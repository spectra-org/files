//! A search through the socket with the real fd: its rows stream to the
//! window; `zoxide add` goes through the Spawner; a fuzzy list's items come
//! after its ask (`ask_more`).

use spectra_files_core::model::Ask;

use super::*;

#[spectra_rt::test]
async fn a_search_streams_its_rows_and_entering_a_folder_feeds_zoxide() {
    if !crate::preview::installed("fd") {
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    for i in 0..30 {
        std::fs::write(h.join(format!("docs/plan-{i:02}.txt")), "x").unwrap();
    }
    let spawner = FakeSpawner::default();
    let started = spawner.clone();
    with_service(opts(t.path(), &h, spawner), |sock| async move {
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["search_do --via=fd plan".into()],
        })
        .await
        .unwrap();
        let rows = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Rows { which, rows } if which == "current" && rows.count == 31 => {
                    Some(rows)
                }
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(rows.rows[0].name, "docs/plan-00.txt");
        assert!(rows.rows.iter().any(|r| r.name == "docs/secret-plan.txt"));
        let v = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::View(v) if v.search.as_ref().is_some_and(|s| !s.running) => Some(v),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(v.count, 31);
        w.send(&ClientMsg::Run {
            seq: 2,
            run: vec!["escape --search".into(), "plugin fzf".into()],
        })
        .await
        .unwrap();
        let id = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Ask(Ask::Fuzzy { id, .. }) => Some(id),
                _ => None,
            })
            .await
            .unwrap();
        let mut items = Vec::new();
        while let Some((more, done)) = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::AskMore { id: i, items, done } if i == id => Some((items, done)),
                _ => None,
            })
            .await
        {
            items.extend(more);
            if done {
                break;
            }
        }
        assert!(
            items.contains(&"docs/".to_string()) && items.len() == 33,
            "{items:?}"
        );
        w.send(&ClientMsg::Answer {
            id,
            ok: true,
            value: "docs/".into(),
            choice: None,
        })
        .await
        .unwrap();
        w.within(T, |m: ServerMsg| match m {
            ServerMsg::View(v) if v.cwd.ends_with("/docs") => Some(()),
            _ => None,
        })
        .await
        .unwrap();
    })
    .await;
    let z = started.taken();
    assert_eq!(z.len(), 1, "{z:?}");
    assert_eq!(z[0].argv[..3], ["zoxide", "add", "--"]);
    assert!(z[0].argv[3].ends_with("/home/docs"));
}
