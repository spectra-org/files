//! A sort changed with `,` stays with its folder across a restart (157).

use super::*;

async fn sorted_view(
    sock: &Path,
    run: Vec<String>,
    want: &'static str,
) -> spectra_files_core::model::View {
    let mut w = hello(sock, "window").await;
    w.send(&ClientMsg::Run { seq: 1, run }).await.unwrap();
    w.within(T, |m: ServerMsg| match m {
        ServerMsg::View(v) if v.cwd.ends_with("Downloads") && v.sort == want => Some(*v),
        _ => None,
    })
    .await
    .unwrap()
}

#[spectra_rt::test]
async fn a_kept_sort_survives_a_restart_and_reset_drops_it() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let d = h.join("Downloads");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("a.pdf"), "a").unwrap();
    let state = t.path().join("state");
    let with_state = || Opts {
        state: Some(state.clone()),
        ..opts(t.path(), &h, FakeSpawner::default())
    };
    let cd = format!("cd '{}'", d.display());
    let first = cd.clone();
    with_service(with_state(), |sock| async move {
        let v = sorted_view(&sock, vec![first.clone()], "btime").await;
        assert_eq!((v.groups.as_str(), v.sort_kept), ("date", false));
        let v = sorted_view(&sock, vec![first, "sort size --reverse=yes".into()], "size").await;
        assert!(v.sort_kept);
    })
    .await;
    assert!(state.join("sort.json").is_file());
    let again = cd.clone();
    with_service(with_state(), |sock| async move {
        let v = sorted_view(&sock, vec![again.clone()], "size").await;
        assert!(v.sort_reverse && v.sort_kept);
        let v = sorted_view(&sock, vec![again, "sort --reset".into()], "btime").await;
        assert!(!v.sort_kept);
    })
    .await;
    let kept = std::fs::read_to_string(state.join("sort.json")).unwrap();
    assert!(!kept.contains("Downloads"), "{kept}");
}
