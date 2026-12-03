//! Places' Network section (155 round 3): connected, pinned, the last few
//! recent servers, ssh hosts only when asked; `d` hides, `.` shows hidden
//! rows, `x` forgets a recent server, `b` pins; `g r` opens as root.

use spectra_files_core::config::{Server, SshHosts};
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::places::MountCmd;

fn net() -> (tempfile::TempDir, PathBuf, Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.env.ssh_config = t.path().join("ssh_config");
    std::fs::write(&m.env.ssh_config, "Host pi\nHost vps\n").unwrap();
    m.recent = (1..=7).map(|i| format!("sftp://host{i}/")).collect();
    m.cfg.places.servers = vec![Server {
        uri: "sftp+sudo://admin@nas/".into(),
        name: "nas".into(),
        sftp_server: "/usr/syno/sbin/sftp-server".into(),
    }];
    run(&mut m, MAIN, &["places"]);
    (t, h, m)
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

fn place(m: &Manager, name: &str) -> spectra_files_core::model::Place {
    let t = m.tab(MAIN).unwrap();
    let e = t.items.iter().find(|e| e.name == name).expect(name);
    (**e.place.as_ref().unwrap()).clone()
}

#[test]
fn pins_first_then_five_recent_and_no_ssh_hosts() {
    let (_t, _h, m) = net();
    assert_eq!(
        network(&m),
        [
            "nas",
            "host1",
            "host2",
            "host3",
            "host4",
            "host5",
            "Connect to server…"
        ]
    );
    let nas = place(&m, "nas");
    assert!(nas.pinned || nas.locked);
    assert!(nas.locked && nas.root, "declared, as root");
    let rows = m.rows(MAIN).unwrap().rows;
    let r = rows.iter().find(|r| r.name == "nas").unwrap();
    assert!(r.pinned && r.locked && r.root);
}

#[test]
fn ssh_hosts_where_asked() {
    let (_t, _h, mut m) = net();
    run(&mut m, MAIN, &["connect"]);
    let Ask::Input { suggest, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(
        suggest.iter().any(|s| s.value == "pi"),
        "suggested by default"
    );
    m.cfg.places.ssh_hosts = SshHosts::Places;
    m.refresh_places();
    assert!(network(&m).contains(&"pi".to_string()));
    m.cfg.places.ssh_hosts = SshHosts::Off;
    m.refresh_places();
    run(&mut m, MAIN, &["connect"]);
    let Ask::Input { suggest, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(!suggest.iter().any(|s| s.value == "pi"));
}

#[test]
fn d_hides_dot_shows_x_forgets_b_pins() {
    let (_t, _h, mut m) = net();
    hover(&mut m, "host2");
    run(&mut m, MAIN, &["remove"]);
    assert!(m.out.take().marks, "saved");
    assert!(!network(&m).contains(&"host2".to_string()));
    assert!(
        network(&m).contains(&"host6".to_string()),
        "still five recent"
    );
    // `.`: hidden rows come back, marked.
    run(&mut m, MAIN, &["hidden toggle"]);
    assert!(place(&m, "host2").hidden);
    let rows = m.rows(MAIN).unwrap().rows;
    assert!(rows.iter().find(|r| r.name == "host2").unwrap().hidden);
    hover(&mut m, "host2");
    run(&mut m, MAIN, &["remove"]);
    assert!(!place(&m, "host2").hidden, "d again shows it");
    // Hidden from g n too.
    hover(&mut m, "host3");
    run(&mut m, MAIN, &["remove", "connect"]);
    let Ask::Input { suggest, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(!suggest.iter().any(|s| s.value == "sftp://host3/"));
    // x: out of the history.
    hover(&mut m, "host1");
    run(&mut m, MAIN, &["yank --cut"]);
    assert!(!m.recent.contains(&"sftp://host1/".to_string()));
    assert!(m.out.take().recent);
    // b: pinned, listed with the pins.
    hover(&mut m, "host5");
    run(&mut m, MAIN, &["pin"]);
    assert!(m.marks.pinned("sftp://host5/"));
    assert_eq!(network(&m)[..2], ["nas", "host5"]);
    // The config's pin is locked: neither d nor b change it.
    hover(&mut m, "nas");
    run(&mut m, MAIN, &["remove", "pin"]);
    assert!(
        !m.marks.is_hidden("sftp+sudo://admin@nas/") && !m.marks.pinned("sftp+sudo://admin@nas/")
    );
}

#[test]
fn b_outside_places_pins_a_folder() {
    let (_t, h, mut m) = net();
    run(&mut m, MAIN, &[&format!("cd {}", h.display())]);
    let i = names(&m, MAIN).iter().position(|n| n == "docs").unwrap();
    m.tab_mut(MAIN).unwrap().cursor = i;
    run(&mut m, MAIN, &["pin", "places"]);
    let docs = place(&m, "docs");
    assert!(docs.pinned && docs.section == "places");
}

#[test]
fn g_r_opens_as_root() {
    let (_t, h, mut m) = net();
    m.mounts_available = false;
    hover(&mut m, "host3");
    run(&mut m, MAIN, &["sudo"]);
    let [MountCmd::Connect { ref uri, .. }] = m.out.take().mounts[..] else {
        panic!("root needs no GIO")
    };
    assert_eq!(uri, "sftp+sudo://host3/");
    hover(&mut m, "nas");
    run(&mut m, MAIN, &["sudo"]);
    let [
        MountCmd::Connect {
            ref sftp_server, ..
        },
    ] = m.out.take().mounts[..]
    else {
        panic!()
    };
    assert_eq!(
        sftp_server, "/usr/syno/sbin/sftp-server",
        "the server's own path"
    );
    run(
        &mut m,
        MAIN,
        &[&format!("cd {}", h.join("docs").display()), "sudo"],
    );
    let [MountCmd::Connect { ref uri, .. }] = m.out.take().mounts[..] else {
        panic!()
    };
    assert_eq!(uri, &format!("sudo://{}", h.join("docs").display()));
}

#[test]
fn g_r_in_a_root_folder_goes_back() {
    let (t, h, mut m) = net();
    let base = t.path().join("root");
    let mnt = base.join("sudo:host=localhost");
    let inside = mnt.join(h.join("docs").strip_prefix("/").unwrap());
    std::fs::create_dir_all(&inside).unwrap();
    m.env.sudo = Some(base);
    m.mount_event(crate::places::MountEvent::Devices(vec![
        crate::places::Device {
            id: "sudo:sudo://".into(),
            name: "File system as root".into(),
            path: Some(mnt),
            uri: "sudo:///".into(),
            root: true,
            can_unmount: true,
            ..Default::default()
        },
    ]));
    run(&mut m, MAIN, &[&format!("cd {}", inside.display())]);
    assert!(
        m.view(MAIN, 0, 0.0).unwrap().remote.is_some_and(|r| r.root),
        "the root chip"
    );
    run(&mut m, MAIN, &["sudo"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
}
