//! The Nextcloud menu in the manager (174), the service's news fed as
//! events: commands and their targets, the panels, a conflict resolved and
//! the next one shown, "Sync this folder…" on the account's WebDAV, the
//! NEXTCLOUD section switched off, and nothing at all without the service.

use std::path::PathBuf;

use spectra_files_core::Config;
use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;
use spectra_nextcloud_core::model::{AccountInfo, FolderState, NextcloudState, PairState, Version};
use spectra_nextcloud_core::protocol::{ClientMsg, Keep, ServerMsg, VersionAction};

use super::super::Manager;
use crate::nextcloud::Event;
use crate::places::Device;

const COPY: &str = "a (conflicted copy 2026-12-10 101512).txt";
const COPY2: &str = "b (conflicted copy 2026-12-10 101600).md";

fn setup() -> (tempfile::TempDir, PathBuf, Manager) {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().join("home");
    let docs = h.join("docs");
    std::fs::create_dir_all(&docs).unwrap();
    for (n, text) in [
        ("a.txt", "theirs\n"),
        (COPY, "mine\n"),
        ("b.md", "b"),
        (COPY2, "b2"),
    ] {
        std::fs::write(docs.join(n), text).unwrap();
    }
    let mut m = Manager::new(Config::default(), h.clone());
    m.nc.event(Event::Up);
    m.nc.event(Event::Msg(Box::new(ServerMsg::State {
        state: NextcloudState {
            account: Some(AccountInfo {
                view: spectra_accounts::wire::AccountView {
                    name: "nextcloud".into(),
                    host: "cloud.example.org".into(),
                    login: "ok".into(),
                    ..Default::default()
                },
                user: "alice".into(),
                ..Default::default()
            }),
            folders: vec![FolderState {
                id: docs.to_string_lossy().into_owned(),
                name: "docs".into(),
                local: "~/docs".into(),
                remote: "/Documents".into(),
                state: PairState::Conflict,
                conflicts: vec![COPY.into(), COPY2.into()],
                ..Default::default()
            }],
            ..Default::default()
        },
    })));
    // The browse address the service answers.
    let seq = *m.nc.waiting.keys().next().unwrap();
    m.nc_answer(ServerMsg::Link {
        seq,
        url: "davs://alice@cloud.example.org/remote.php/dav/files/alice/".into(),
    });
    m.nc.outbox.clear();
    (t, h, m)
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

#[test]
fn versions_open_and_restore_on_the_panels_file() {
    let (_t, h, mut m) = setup();
    m.run(MAIN, "cd docs");
    hover(&mut m, "a.txt");
    m.run(MAIN, "nc_versions");
    let out = m.out.take();
    assert_eq!(out.nc_panels[0].1.kind, "versions");
    assert!(out.nc_panels[0].1.busy);
    let s = seq_of(&m);
    m.nc_answer(ServerMsg::Versions {
        seq: s,
        versions: vec![Version {
            id: "17".into(),
            author: "bob".into(),
            ..Default::default()
        }],
    });
    let p = &m.out.take().nc_panels[0].1;
    assert_eq!((p.busy, p.versions[0].author.as_str()), (false, "bob"));
    // The cursor moved on: the panel's file still counts.
    hover(&mut m, "b.md");
    sent(&mut m);
    m.run(MAIN, "nc_versions --restore=17");
    let a = h.join("docs/a.txt").to_string_lossy().into_owned();
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::Versions { target, action: VersionAction::Restore { id }, .. } if target.path == a && id == "17")));
    m.run(MAIN, "nc_versions --open=17");
    let s = seq_of(&m);
    m.nc_answer(ServerMsg::File {
        seq: s,
        path: h.join("docs/a.txt").to_string_lossy().into_owned(),
    });
    assert_eq!(
        m.out.take().spawns.len(),
        1,
        "the copy opens with its opener"
    );
}

#[test]
fn a_conflict_resolved_shows_the_next() {
    let (_t, h, mut m) = setup();
    m.run(MAIN, "cd docs");
    // On the original: its copy is found.
    hover(&mut m, "a.txt");
    m.run(MAIN, "nc_conflict");
    let p = m.out.take().nc_panels.remove(0).1;
    let c = p.conflict.unwrap();
    assert_eq!(
        (c.mine.name.as_str(), c.theirs.name.as_str()),
        (COPY, "a.txt")
    );
    assert_eq!((c.index, c.total), (1, 2));
    assert_eq!(c.mine.lines, ["mine"]);
    // j: the next conflict.
    m.run(MAIN, "nc_conflict --next");
    let c = m.out.take().nc_panels.remove(0).1.conflict.unwrap();
    assert_eq!(c.theirs.name, "b.md");
    m.run(MAIN, "nc_conflict --prev");
    m.out.take();
    m.run(MAIN, "nc_conflict --keep=mine");
    let copy = h.join("docs").join(COPY).to_string_lossy().into_owned();
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::ResolveConflict { path, keep: Keep::Mine, .. } if *path == copy)));
    let s = seq_of(&m);
    m.nc_answer(ServerMsg::Done {
        seq: s,
        error: String::new(),
    });
    let c = m.out.take().nc_panels.remove(0).1.conflict.unwrap();
    assert_eq!(c.mine.name, COPY2, "the next one");
}

#[test]
fn sharing_hides_the_conflicts_text() {
    let (_t, _h, mut m) = setup();
    m.sharing = true;
    m.run(MAIN, "cd docs");
    hover(&mut m, COPY);
    m.run(MAIN, "nc_conflict");
    let c = m.out.take().nc_panels.remove(0).1.conflict.unwrap();
    assert!(c.mine.lines.is_empty() && c.theirs.lines.is_empty());
}

#[test]
fn sync_this_folder_on_the_accounts_webdav() {
    let (t, _h, mut m) = setup();
    let gvfs = t.path().join("gvfs");
    let mount = gvfs.join(
        "dav:host=cloud.example.org,ssl=true,user=alice,prefix=%2Fremote.php%2Fdav%2Ffiles%2Falice",
    );
    std::fs::create_dir_all(mount.join("Archive")).unwrap();
    m.env.gvfs = Some(gvfs);
    m.devices = vec![Device {
        id: "m1".into(),
        name: "alice on cloud".into(),
        network: true,
        path: Some(mount.clone()),
        uri: "davs://alice@cloud.example.org/remote.php/dav/files/alice/".into(),
        can_unmount: true,
        ..Default::default()
    }];
    m.run(MAIN, &format!("cd {}", mount.display()));
    assert_eq!(m.nc_server_path(&mount).as_deref(), Some("/"));
    hover(&mut m, "Archive");
    m.run(MAIN, "nc_add_folder");
    let (id, value) = m
        .out
        .take()
        .asks
        .into_iter()
        .find_map(|(_, a)| match a {
            Ask::Input { id, value, .. } => Some((id, value)),
            _ => None,
        })
        .unwrap();
    assert_eq!(value, "~/Nextcloud/Archive");
    m.answer(id, true, "~/Sync/Archive");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::AddFolder { remote, local: Some(l), .. } if remote == "/Archive" && l == "~/Sync/Archive")));
    // The menu works on the server's paths there.
    m.run(MAIN, "nc_share");
    assert!(sent(&mut m).iter().any(|c| matches!(c,
        ClientMsg::ShareLink { target, .. } if target.remote == "/Archive" && target.path.is_empty())));
    // Its mount is the NEXTCLOUD row's, not under Network.
    m.run(MAIN, "places");
    let t = m.tab(MAIN).unwrap();
    let acc = t
        .items
        .iter()
        .find(|e| e.name == "alice@cloud.example.org")
        .unwrap();
    let p = acc.place.as_ref().unwrap();
    assert_eq!(
        (p.section.as_str(), p.mounted, p.path.as_str()),
        ("nextcloud", true, mount.to_str().unwrap())
    );
    assert!(!t.items.iter().any(|e| {
        e.place
            .as_ref()
            .is_some_and(|p| p.section == "network" && p.id == "m1")
    }));
}

#[test]
fn off_in_places_and_nothing_without_the_service() {
    let (_t, h, mut m) = setup();
    m.cfg.places.nextcloud = false;
    m.run(MAIN, "places");
    assert!(
        !m.tab(MAIN)
            .unwrap()
            .items
            .iter()
            .any(|e| e.place.as_ref().is_some_and(|p| p.section == "nextcloud"))
    );
    m.run(MAIN, &format!("cd {}", h.join("docs").display()));
    assert!(m.view(MAIN, 0, 0.0).unwrap().nextcloud.is_some());
    m.nc.event(Event::Down);
    m.nc_down();
    assert!(m.view(MAIN, 0, 0.0).unwrap().nextcloud.is_none());
    assert!(m.rows(MAIN).unwrap().rows.iter().all(|r| r.nc.is_empty()));
    m.out.take();
    m.run(MAIN, "nc_share");
    let n = m.out.take().notices;
    assert_eq!(n[0].1.text, "Nextcloud isn't running");
    assert!(m.nc.outbox.is_empty());
}

#[test]
fn show_opens_a_folder_a_file_and_a_conflicts_overlay() {
    let (_t, h, mut m) = setup();
    m.run(MAIN, &format!("show {}", h.join("docs").display()));
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
    m.run(MAIN, "cd ~");
    m.out.take();
    m.run(MAIN, &format!("show '{}'", h.join("docs/b.md").display()));
    let t = m.tab(MAIN).unwrap();
    assert_eq!(
        (t.cwd.clone(), t.hovered().unwrap().name.clone()),
        (h.join("docs"), "b.md".to_string())
    );
    assert!(
        m.out.take().nc_panels.is_empty(),
        "a plain file: no overlay"
    );
    let copy = h.join("docs").join(COPY);
    m.run(MAIN, &format!("show '{}'", copy.display()));
    let c = m.out.take().nc_panels.remove(0).1.conflict.unwrap();
    assert_eq!(c.mine.name, COPY);
    // Before the service's state: once it comes.
    let state = m.nc.state.take();
    m.nc_panels.clear();
    m.run(MAIN, &format!("show '{}'", copy.display()));
    assert!(m.out.take().nc_panels.is_empty());
    m.nc.state = state;
    m.nc_state_came();
    assert_eq!(m.out.take().nc_panels[0].1.kind, "conflict");
}

/// Places' rows as (section, name, nc).
fn places_of(m: &mut Manager) -> Vec<(String, String, String)> {
    m.run(MAIN, "places");
    m.tab(MAIN)
        .unwrap()
        .items
        .iter()
        .filter_map(|e| {
            let p = e.place.as_ref()?;
            Some((p.section.clone(), e.name.clone(), p.nc.clone()))
        })
        .collect()
}

#[test]
fn a_synced_folder_that_is_a_place_is_marked_not_listed_twice() {
    let (_t, h, mut m) = setup();
    std::fs::create_dir_all(h.join(".config")).unwrap();
    std::fs::write(
        h.join(".config/user-dirs.dirs"),
        "XDG_DOCUMENTS_DIR=\"$HOME/docs\"\n",
    )
    .unwrap();
    let music = h.join("Sync/music");
    std::fs::create_dir_all(&music).unwrap();
    m.nc.state.as_mut().unwrap().folders.push(FolderState {
        id: music.to_string_lossy().into_owned(),
        name: "music".into(),
        local: "~/Sync/music".into(),
        remote: "/Music".into(),
        state: PairState::Idle,
        ..Default::default()
    });
    let rows = places_of(&mut m);
    let docs: Vec<_> = rows.iter().filter(|r| r.1.starts_with("docs")).collect();
    assert_eq!(
        docs,
        [&("places".into(), "docs".into(), "conflict".into())],
        "once, as the user dir, with the pair's state: {rows:?}"
    );
    // A pair that is no place yet: under NEXTCLOUD.
    assert!(rows.contains(&("nextcloud".into(), "music".into(), "synced".into())));
    let p = m.place_named("docs").unwrap();
    assert_eq!(p.detail, "~/docs · conflicts");
    // The section switched off: the place keeps its state.
    m.cfg.places.nextcloud = false;
    assert!(places_of(&mut m).contains(&("places".into(), "docs".into(), "conflict".into())));
    // Without the service: a plain place again.
    m.nc.event(Event::Down);
    assert!(places_of(&mut m).contains(&("places".into(), "docs".into(), String::new())));
}

#[test]
fn a_synced_folder_itself_carries_its_state_in_its_parent() {
    let (_t, h, mut m) = setup();
    m.run(MAIN, "cd ~");
    let rows = m.rows(MAIN).unwrap().rows;
    let docs = rows.iter().find(|r| r.name == "docs").unwrap();
    assert_eq!(docs.nc, "conflict");
    // The window badges every column's rows (not only inside a pair).
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(v.nextcloud.is_none());
    assert_eq!(v.conf.nc_emblems, "all");
    // Inside it: the parent column's row of it too.
    m.run(MAIN, &format!("cd {}", h.join("docs").display()));
    let (parent, _) = m.parent_rows(MAIN).unwrap();
    let docs = parent.rows.iter().find(|r| r.name == "docs").unwrap();
    assert_eq!(docs.nc, "conflict");
}

// ~/docs in home (outside every pair): the view names it, so its own row
// gets the Nextcloud menu; the menu's commands act on that pair.
#[test]
fn a_synced_folders_own_row_has_its_menu_in_the_parent() {
    let (_t, h, mut m) = setup();
    let docs = h.join("docs").to_string_lossy().into_owned();
    m.run(MAIN, "cd ~");
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(v.nextcloud.is_none());
    assert_eq!(
        v.nc_roots,
        [spectra_files_core::model::NcRoot {
            name: "docs".into(),
            paused: false,
            activity: false,
        }]
    );
    hover(&mut m, "docs");
    m.run(MAIN, "nc_browser");
    m.run(MAIN, "nc_share");
    let out = sent(&mut m);
    assert!(out.iter().any(|c| matches!(c,
        ClientMsg::InternalLink { target, .. } if target.path == docs)));
    assert!(out.iter().any(|c| matches!(c,
        ClientMsg::ShareLink { target, .. } if target.path == docs)));
    m.run(MAIN, "nc_sync --hovered");
    m.run(MAIN, "nc_pause --hovered");
    m.run(MAIN, "nc_resume --hovered");
    let out = sent(&mut m);
    let me = Some(docs.clone());
    assert!(
        matches!(&out[..], [
            ClientMsg::SyncNow { folder: a, .. },
            ClientMsg::Pause { folder: b, .. },
            ClientMsg::Resume { folder: c, .. },
        ] if *a == me && *b == me && *c == me),
        "{out:?}"
    );
    // Inside the pair: none listed; a file is no pair of its own
    // (--hovered sends nothing); pause acts on the folder.
    m.run(MAIN, &format!("cd {docs}"));
    hover(&mut m, "b.md");
    m.run(MAIN, "nc_sync --hovered");
    assert!(sent(&mut m).is_empty());
    assert!(m.view(MAIN, 0, 0.0).unwrap().nc_roots.is_empty());
    m.run(MAIN, "nc_pause");
    assert!(matches!(&sent(&mut m)[..], [ClientMsg::Pause { folder, .. }] if *folder == me));
}

// A failed synced folder says why in Places' caption (the service's
// reason), not just "error".
#[test]
fn a_failed_folder_says_why_in_places() {
    let (_t, h, mut m) = setup();
    let music = h.join("Sync/music");
    std::fs::create_dir_all(&music).unwrap();
    let reason = "Another sync client is using this folder. Quit the Nextcloud desktop client, then Try again";
    m.nc.state.as_mut().unwrap().folders.push(FolderState {
        id: music.to_string_lossy().into_owned(),
        name: "music".into(),
        local: "~/Sync/music".into(),
        remote: "/Music".into(),
        state: PairState::Error,
        error: Some("other_client".into()),
        reason: Some(reason.into()),
        ..Default::default()
    });
    let rows = places_of(&mut m);
    assert!(rows.contains(&("nextcloud".into(), "music".into(), "error".into())));
    let p = m.place_named("music").unwrap();
    assert_eq!(p.detail, format!("~/Sync/music · {reason}"));
    // Inside it, the header's chip gets the same words.
    assert_eq!(m.nc_view(&music).unwrap().reason, reason);
}

// A synced folder in Places says nothing next to its path: the badge says
// it; other states keep their words.
#[test]
fn a_synced_folder_in_places_has_no_synced_word() {
    let (_t, h, mut m) = setup();
    let music = h.join("Sync/music");
    std::fs::create_dir_all(&music).unwrap();
    m.nc.state.as_mut().unwrap().folders.push(FolderState {
        id: music.to_string_lossy().into_owned(),
        name: "music".into(),
        local: "~/Sync/music".into(),
        remote: "/Music".into(),
        ..Default::default()
    });
    let _ = places_of(&mut m);
    assert_eq!(m.place_named("music").unwrap().detail, "~/Sync/music");
}

// A run held up by the desktop client: a warning in the caption and the
// chip's words, not a failure.
#[test]
fn a_held_up_run_warns_in_places() {
    let (_t, h, mut m) = setup();
    let music = h.join("Sync/music");
    std::fs::create_dir_all(&music).unwrap();
    let reason = "Another sync client is using this folder. Quit the Nextcloud desktop client";
    m.nc.state.as_mut().unwrap().folders.push(FolderState {
        id: music.to_string_lossy().into_owned(),
        name: "music".into(),
        local: "~/Sync/music".into(),
        remote: "/Music".into(),
        state: PairState::Syncing,
        warning: Some(spectra_nextcloud_core::model::Warning {
            kind: "other_client".into(),
            reason: reason.into(),
        }),
        ..Default::default()
    });
    let _ = places_of(&mut m);
    let p = m.place_named("music").unwrap();
    assert_eq!(p.detail, format!("~/Sync/music · syncing · {reason}"));
    assert_eq!(m.nc_view(&music).unwrap().reason, reason);
}
