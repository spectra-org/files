use spectra_nextcloud_core::model::PathEntry;

use super::*;

fn up(folders: Vec<FolderState>) -> Nc {
    let mut n = Nc::default();
    n.event(Event::Up);
    n.event(Event::Msg(Box::new(ServerMsg::State {
        state: NextcloudState {
            folders,
            ..Default::default()
        },
    })));
    n.outbox.clear();
    n
}

fn pair(id: &str, state: PairState, paused: bool) -> FolderState {
    FolderState {
        id: id.into(),
        name: id.rsplit('/').next().unwrap().into(),
        remote: "/Remote".into(),
        state,
        paused,
        ..Default::default()
    }
}

#[test]
fn where_a_path_is_and_its_remote() {
    let n = up(vec![pair("/h/Docs", PairState::Idle, false)]);
    let p = n.place(Path::new("/h/Docs/a/b.txt")).unwrap();
    assert_eq!(
        (p.remote.as_str(), p.rel.to_str().unwrap()),
        ("/Remote/a/b.txt", "a/b.txt")
    );
    assert!(
        n.place(Path::new("/h/Docsx/a")).is_none(),
        "a prefix is not a parent"
    );
    assert_eq!(n.place(Path::new("/h/Docs")).unwrap().remote, "/Remote");
}

#[test]
fn a_pairs_folder_shows_its_state_and_paused() {
    let n = up(vec![
        pair("/h/Docs", PairState::Syncing, false),
        pair("/h/Music", PairState::Idle, true),
    ]);
    assert_eq!(
        n.state_of(Path::new("/h"), "Docs"),
        Some(("syncing".into(), false))
    );
    assert_eq!(
        n.state_of(Path::new("/h"), "Music"),
        Some(("paused".into(), false))
    );
    assert_eq!(n.state_of(Path::new("/h"), "Other"), None);
}

#[test]
fn follows_only_the_folders_on_screen_inside_a_pair() {
    let mut n = up(vec![pair("/h/Docs", PairState::Idle, false)]);
    n.follow(&["/h".into(), "/h/Docs/x".into()]);
    assert!(matches!(&n.outbox[..], [ClientMsg::Paths { dirs, .. }] if dirs == &["/h/Docs/x"]));
    n.outbox.clear();
    n.follow(&["/h/Docs/x".into()]);
    assert!(n.outbox.is_empty(), "the same folders: nothing sent");
    n.event(Event::Msg(Box::new(ServerMsg::Paths {
        dir: "/h/Docs/x".into(),
        folder: "/h/Docs".into(),
        entries: vec![PathEntry {
            name: "a".into(),
            state: PathState::Error,
            shared: true,
        }],
    })));
    assert_eq!(
        n.state_of(Path::new("/h/Docs/x"), "a"),
        Some(("error".into(), true))
    );
    assert_eq!(
        n.state_of(Path::new("/h/Docs/x"), "b"),
        Some(("synced".into(), false))
    );
    n.event(Event::Down);
    assert_eq!(
        n.state_of(Path::new("/h/Docs/x"), "a"),
        None,
        "gone: nothing"
    );
}
