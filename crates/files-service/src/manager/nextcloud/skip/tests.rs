//! "Don't sync this folder…" and "Sync this folder again…" (180, FM1 and
//! NS1): the service's preview and the server's size in the confirmation,
//! the commands sent only after it, a config skip never un-skipped here.

use std::path::{Path, PathBuf};

use spectra_files_core::Config;
use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;
use spectra_nextcloud_core::model::{FolderState, NextcloudState, PairState, SkippedFolder};
use spectra_nextcloud_core::protocol::{ClientMsg, ServerMsg};

use super::super::super::Manager;
use crate::nextcloud::Event;

fn setup() -> (tempfile::TempDir, PathBuf, Manager) {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().join("home");
    let pics = h.join("pics");
    for d in ["Screenshots", "Wallpapers/old", "Raw"] {
        std::fs::create_dir_all(pics.join(d)).unwrap();
    }
    std::fs::write(pics.join("cat.jpg"), "c").unwrap();
    let mut m = Manager::new(Config::default(), h.clone());
    m.nc.event(Event::Up);
    let skip = |path: &str, source: &str| SkippedFolder {
        path: path.into(),
        source: source.into(),
    };
    m.nc.event(Event::Msg(Box::new(ServerMsg::State {
        state: NextcloudState {
            folders: vec![FolderState {
                id: pics.to_string_lossy().into_owned(),
                name: "pics".into(),
                local: "~/pics".into(),
                remote: "/Photos".into(),
                state: PairState::Idle,
                skipped_folders: vec![skip("Raw", "config"), skip("Wallpapers", "app")],
                ..Default::default()
            }],
            ..Default::default()
        },
    })));
    m.nc.outbox.clear();
    m.run(MAIN, &format!("cd {}", pics.display()));
    m.out.take();
    (t, pics, m)
}

fn hover(m: &mut Manager, name: &str) {
    let t = m.tab_mut(MAIN).unwrap();
    t.cursor = t.items.iter().position(|e| e.name == name).expect(name);
}

fn sent(m: &mut Manager) -> Vec<ClientMsg> {
    std::mem::take(&mut m.nc.outbox)
}

fn seq_of(m: &Manager) -> u64 {
    *m.nc.waiting.keys().max().unwrap()
}

fn confirm(m: &mut Manager) -> (u64, String, String, Vec<String>) {
    m.out
        .take()
        .asks
        .into_iter()
        .find_map(|(_, a)| match a {
            Ask::Confirm {
                id,
                title,
                body,
                lines,
                ..
            } => Some((id, title, body, lines)),
            _ => None,
        })
        .expect("a confirmation")
}

fn notices(m: &mut Manager) -> Vec<String> {
    m.out
        .take()
        .notices
        .into_iter()
        .map(|(_, n)| n.text)
        .collect()
}

#[test]
fn skipping_asks_with_what_goes_to_the_trash_then_skips() {
    let (_t, pics, mut m) = setup();
    let id = pics.to_string_lossy().into_owned();
    hover(&mut m, "Screenshots");
    m.run(MAIN, "nc_skip_folder");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::SkipPreview { folder, path, .. } if *folder == id && path == "Screenshots")));
    let seq = seq_of(&m);
    m.nc_answer(ServerMsg::SkipPreview {
        seq,
        folder: id.clone(),
        path: "Screenshots".into(),
        files: 318,
        bytes: 1_300_000_000,
        only_here: 3,
    });
    let (ask, title, body, lines) = confirm(&mut m);
    assert_eq!(title, "Stop syncing Screenshots?");
    assert!(body.contains("/Photos/Screenshots"), "{body}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("318 files") && l.contains("1.3 GB") && l.contains("trash")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("3 files") && l.contains("only here")),
        "{lines:?}"
    );
    assert!(sent(&mut m).is_empty(), "nothing before the answer");
    m.answer(ask, true, "");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::SkipFolder { folder, path, .. } if *folder == id && path == "Screenshots")));
    let seq = seq_of(&m);
    m.nc_answer(ServerMsg::Done {
        seq,
        error: String::new(),
    });
    assert!(notices(&mut m)[0].contains("trash"));
}

#[test]
fn cancelled_skips_nothing() {
    let (_t, _pics, mut m) = setup();
    hover(&mut m, "Screenshots");
    m.run(MAIN, "nc_skip_folder");
    let seq = seq_of(&m);
    sent(&mut m);
    m.nc_answer(ServerMsg::SkipPreview {
        seq,
        folder: String::new(),
        path: "Screenshots".into(),
        files: 0,
        bytes: 0,
        only_here: 0,
    });
    let (ask, _, _, lines) = confirm(&mut m);
    assert!(
        lines.iter().any(|l| l.contains("Nothing here")),
        "{lines:?}"
    );
    m.answer(ask, false, "");
    assert!(sent(&mut m).is_empty());
}

#[test]
fn only_a_synced_subfolder_can_be_skipped() {
    let (_t, pics, mut m) = setup();
    for name in ["cat.jpg", "Wallpapers"] {
        hover(&mut m, name);
        m.run(MAIN, "nc_skip_folder");
        assert!(sent(&mut m).is_empty(), "{name}");
        assert_eq!(notices(&mut m).len(), 1, "{name} says why");
    }
    // Inside a skipped folder: it doesn't sync already.
    m.run(MAIN, &format!("cd {}", pics.join("Wallpapers").display()));
    hover(&mut m, "old");
    m.run(MAIN, "nc_skip_folder");
    assert!(sent(&mut m).is_empty());
}

#[test]
fn a_skipped_folder_shows_as_not_synced() {
    let (_t, pics, m) = setup();
    let state = |dir: &Path, name: &str| m.nc.state_of(dir, name).map(|(s, _)| s);
    assert_eq!(state(&pics, "Wallpapers").as_deref(), Some("skipped"));
    assert_eq!(state(&pics, "Raw").as_deref(), Some("skipped"));
    assert_eq!(state(&pics, "Screenshots").as_deref(), Some("synced"));
    assert_eq!(state(&pics.join("Wallpapers"), "old"), None, "inside: none");
    let v = m.nc_view(&pics).unwrap();
    assert_eq!(v.config_skips, vec!["Raw".to_string()]);
    assert!(m.nc_view(&pics.join("Wallpapers")).unwrap().skipped);
}

#[test]
fn syncing_again_asks_with_the_servers_size() {
    let (_t, pics, mut m) = setup();
    let id = pics.to_string_lossy().into_owned();
    hover(&mut m, "Wallpapers");
    m.run(MAIN, "nc_unskip_folder");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::Subfolders { remote, .. } if remote == "/Photos")));
    let seq = seq_of(&m);
    m.nc_answer(ServerMsg::Subfolders {
        seq,
        remote: "/Photos".into(),
        names: vec!["Raw".into(), "Screenshots".into(), "Wallpapers".into()],
        sizes: vec![1, 2, 4_200_000_000],
    });
    let (ask, title, body, _) = confirm(&mut m);
    assert_eq!(title, "Sync Wallpapers again?");
    assert!(body.contains("4.2 GB"), "{body}");
    m.answer(ask, true, "");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::UnskipFolder { folder, path, .. } if *folder == id && path == "Wallpapers")));
}

#[test]
fn a_config_skip_is_not_synced_again_from_here() {
    let (_t, _pics, mut m) = setup();
    hover(&mut m, "Raw");
    m.run(MAIN, "nc_unskip_folder");
    assert!(sent(&mut m).is_empty());
    assert!(notices(&mut m)[0].contains("nextcloud.toml"));
}
