//! Recent servers and their names: `x` forgets every trace, the same
//! server however it is written is one row, and " (2)" is only for two
//! different servers that would get the same name.

use spectra_files_core::config::Server;
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::places::{Device, MountCmd, MountEvent};

fn mgr_net() -> (tempfile::TempDir, Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.env.ssh_config = t.path().join("ssh_config");
    run(&mut m, MAIN, &["places"]);
    (t, m)
}

fn network(m: &Manager) -> Vec<String> {
    m.tab(MAIN)
        .unwrap()
        .items
        .iter()
        .filter(|e| e.place.as_ref().is_some_and(|p| p.section == "network"))
        .map(|e| e.name.clone())
        .collect()
}

fn hover(m: &mut Manager, name: &str) {
    let i = names(m, MAIN).iter().position(|n| n == name).expect(name);
    m.tab_mut(MAIN).unwrap().cursor = i;
}

/// `g n` answered with `uri`, and GVfs says it worked.
fn connect(m: &mut Manager, uri: &str) {
    run(m, MAIN, &[&format!("connect {uri}")]);
    let ops: Vec<u64> = std::mem::take(&mut m.out.mounts)
        .into_iter()
        .filter_map(|c| match c {
            MountCmd::Connect { op, .. } => Some(op),
            _ => None,
        })
        .collect();
    let [op] = ops[..] else { panic!("one connect") };
    m.mount_event(MountEvent::Done {
        op,
        result: Ok(None),
    });
    run(m, MAIN, &["places"]);
}

/// The sudo adapter's row for a connected root server.
fn root_connected(uri: &str) -> Device {
    Device {
        id: format!("sudo:{uri}"),
        name: "nas as root".into(),
        kind: "server".into(),
        uri: uri.into(),
        network: true,
        root: true,
        can_unmount: true,
        ..Default::default()
    }
}

#[test]
fn forget_then_connect_again_is_one_row_named_as_before() {
    let (_t, mut m) = mgr_net();
    m.marks.pins.push("sftp+sudo://me@nas/".into());
    m.mount_event(MountEvent::Devices(vec![root_connected(
        "sftp+sudo://me@nas/",
    )]));
    connect(&mut m, "ssh://me@nas");
    let first = network(&m);
    assert_eq!(first, ["nas as root", "nas", "Connect to server…"]);

    hover(&mut m, "nas");
    run(&mut m, MAIN, &["yank --cut"]);
    assert!(m.recent.is_empty(), "forgotten");
    m.mount_event(MountEvent::Devices(vec![]));
    connect(&mut m, "ssh://me@nas");
    assert_eq!(network(&m), first, "the root pin keeps its own name");
    assert_eq!(m.recent, ["ssh://me@nas/"]);
}

#[test]
fn x_forgets_every_spelling_and_its_hidden_mark() {
    let (_t, mut m) = mgr_net();
    m.recent = vec!["sftp://me@NAS/srv/".into(), "ssh://me@nas/srv".into()];
    m.marks.hidden.push("sftp://me@nas/srv".into());
    run(&mut m, MAIN, &["hidden toggle", "places"]);
    assert_eq!(network(&m), ["NAS/srv", "Connect to server…"], "one row");
    hover(&mut m, "NAS/srv");
    run(&mut m, MAIN, &["yank --cut"]);
    assert!(m.recent.is_empty() && m.marks.hidden.is_empty());
    connect(&mut m, "sftp://me@nas/srv");
    assert_eq!(network(&m), ["nas/srv", "Connect to server…"]);
    assert!(
        !m.tab(MAIN)
            .unwrap()
            .items
            .iter()
            .any(|e| e.place.as_ref().is_some_and(|p| p.hidden))
    );
}

#[test]
fn hide_then_unhide_keeps_the_name() {
    let (_t, mut m) = mgr_net();
    m.recent = vec!["sftp://nas/".into(), "smb://nas/".into()];
    run(&mut m, MAIN, &["places"]);
    assert_eq!(network(&m), ["nas", "nas (2)", "Connect to server…"]);
    hover(&mut m, "nas");
    run(&mut m, MAIN, &["remove"]);
    assert_eq!(
        network(&m),
        ["nas", "Connect to server…"],
        "a hidden row takes no name from a shown one"
    );
    let shown = m.tab(MAIN).unwrap().items.iter().find(|e| e.name == "nas");
    assert_eq!(shown.unwrap().place.as_ref().unwrap().uri, "smb://nas/");
    run(&mut m, MAIN, &["hidden toggle"]);
    hover(&mut m, "nas (2)");
    run(&mut m, MAIN, &["remove", "hidden toggle"]);
    assert_eq!(network(&m), ["nas", "nas (2)", "Connect to server…"]);
}

#[test]
fn pin_then_unpin_is_one_row() {
    let (_t, mut m) = mgr_net();
    connect(&mut m, "ssh://me@nas");
    hover(&mut m, "nas");
    run(&mut m, MAIN, &["pin"]);
    assert_eq!(network(&m), ["nas", "Connect to server…"]);
    // Pinned as another spelling of the same server: still one row.
    m.marks.pins = vec!["sftp://me@nas".into()];
    m.refresh_places();
    assert_eq!(network(&m), ["nas", "Connect to server…"]);
    hover(&mut m, "nas");
    run(&mut m, MAIN, &["pin"]);
    assert!(m.marks.pins.is_empty(), "unpinned whatever the spelling");
    assert_eq!(network(&m), ["nas", "Connect to server…"]);
}

#[test]
fn a_recent_server_in_the_config_is_its_row() {
    let (_t, mut m) = mgr_net();
    m.cfg.places.servers = vec![Server {
        uri: "sftp://me@nas/".into(),
        name: "NAS".into(),
        sftp_server: String::new(),
    }];
    connect(&mut m, "ssh://me@nas");
    assert_eq!(network(&m), ["NAS", "Connect to server…"]);
}

#[test]
fn the_owners_state_loads_without_a_duplicate() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(
        t.path().join("servers.json"),
        r#"["ssh://me@nas/", "sftp://me@nas", "sftp+sudo://me@nas/"]"#,
    )
    .unwrap();
    std::fs::write(
        t.path().join("places.json"),
        r#"{"pins": ["sftp+sudo://me@nas/", "sftp+sudo://me@nas"], "hidden": []}"#,
    )
    .unwrap();
    let (_h, mut m) = mgr_net();
    m.recent = crate::places::recent::load(t.path());
    m.marks = crate::places::state::load(t.path());
    assert_eq!(m.recent, ["ssh://me@nas/", "sftp+sudo://me@nas/"]);
    assert_eq!(m.marks.pins, ["sftp+sudo://me@nas/"]);
    m.refresh_places();
    assert_eq!(network(&m), ["nas as root", "nas", "Connect to server…"]);
}
