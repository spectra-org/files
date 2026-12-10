//! The header's toolbar (156): the Places popup's rows and the settings
//! page come only to the window that asked.

use super::*;

#[spectra_rt::test]
async fn the_places_popup_and_the_settings_page_reach_the_window() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    with_service(
        opts(t.path(), &h, FakeSpawner::default()),
        |sock| async move {
            let mut w = hello(&sock, "window").await;
            w.send(&ClientMsg::Run {
                seq: 1,
                run: vec!["places --list".into(), "settings".into()],
            })
            .await
            .unwrap();
            let rows = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Rows { which, rows } if which == "places" => Some(rows),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(rows.rows[0].name, "Home");
            let page = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Settings(s) => Some(s),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(page.kind, "none");
            assert!(page.rows.iter().any(|r| r.key == "mgr.sort_by"));
        },
    )
    .await;
}

#[spectra_rt::test]
async fn what_the_user_opens_goes_through_its_own_scope() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let fake = FakeSpawner::default();
    let seen = fake.opened.clone();
    with_service(opts(t.path(), &h, fake.clone()), |sock| async move {
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["terminal".into()],
        })
        .await
        .unwrap();
        for _ in 0..100 {
            if !seen.lock().unwrap().is_empty() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert_eq!(*fake.opened.lock().unwrap(), ["xdg-terminal-exec"]);
}
