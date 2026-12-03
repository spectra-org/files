//! Places, devices and servers (155) on the fake `Mounts` port.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;

use super::*;
use crate::places::{Device, MountCmd, MountEvent, PasswordAsk, Reply, Secret};

fn places_mgr() -> (tempfile::TempDir, PathBuf, Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.env.gvfs = Some(t.path().join("gvfs"));
    m.env.ssh_config = t.path().join("ssh_config");
    std::fs::write(&m.env.ssh_config, "Host pi *.lan\nHost vps\n").unwrap();
    (t, h, m)
}

fn usb(path: Option<&Path>) -> Device {
    Device {
        id: "vol:1234".into(),
        name: "KINGSTON".into(),
        kind: "usb".into(),
        detail: "Kingston DataTraveler".into(),
        device: "/dev/sdb1".into(),
        fs: "exfat".into(),
        path: path.map(Path::to_path_buf),
        size: 64_000_000_000,
        free: 40_000_000_000,
        can_mount: path.is_none(),
        can_unmount: path.is_some(),
        can_eject: true,
        removable: true,
        ..Default::default()
    }
}

fn server(root: &Path) -> Device {
    Device {
        id: "mnt:sftp://me@nas/".into(),
        name: "me on nas".into(),
        kind: "server".into(),
        path: Some(root.to_path_buf()),
        uri: "sftp://me@nas/".into(),
        network: true,
        can_unmount: true,
        ..Default::default()
    }
}

fn sent(m: &mut Manager) -> Vec<MountCmd> {
    std::mem::take(&mut m.out.mounts)
}

#[test]
fn g_p_lists_places_devices_and_servers_and_refuses_file_work() {
    let (_t, h, mut m) = places_mgr();
    m.mount_event(MountEvent::Devices(vec![usb(None)]));
    run(&mut m, MAIN, &["places"]);
    let n = names(&m, MAIN);
    assert_eq!(n[0], "Home");
    assert!(n.contains(&"Trash".to_string()));
    let dev = n.iter().position(|x| x == "KINGSTON").unwrap();
    assert!(n.iter().position(|x| x == "File system").unwrap() < dev);
    assert!(
        !n.contains(&"pi".to_string()),
        "ssh hosts: g n suggestions only by default"
    );
    assert!(!n.iter().any(|x| x.contains('*')), "no wildcard hosts");
    assert_eq!(n.last().unwrap(), "Connect to server…");
    let v = m.view(MAIN, 0, 0.0).unwrap();
    assert!(v.places && v.tabs[0].name == "Places");
    assert!(m.parent_rows(MAIN).is_none(), "no parent column");
    let row = m.rows(MAIN).unwrap().rows[dev].clone();
    assert_eq!(
        (row.kind.as_str(), row.section.as_str()),
        ("usb", "devices")
    );
    assert_eq!(row.sub, "not mounted");
    m.out.take();
    run(&mut m, MAIN, &["yank"]);
    assert!(m.yank.is_none());
    assert_eq!(m.out.take().notices.len(), 1, "said why");
    // l on Home goes there; h at / comes back to Places.
    run(&mut m, MAIN, &["arrow top", "enter"]);
    assert_eq!(m.tab(MAIN).unwrap().cwd, h);
    run(&mut m, MAIN, &["cd /", "leave"]);
    assert!(crate::manager::places::is_places(&m.tab(MAIN).unwrap().cwd));
}

#[test]
fn entering_an_unmounted_drive_mounts_it_then_goes_in() {
    let (t, _h, mut m) = places_mgr();
    m.mount_event(MountEvent::Devices(vec![usb(None)]));
    run(&mut m, MAIN, &["places"]);
    let i = names(&m, MAIN)
        .iter()
        .position(|x| x == "KINGSTON")
        .unwrap();
    run(&mut m, MAIN, &[&format!("arrow {i}"), "enter"]);
    let cmds = sent(&mut m);
    let [MountCmd::Mount { op, id }] = cmds.as_slice() else {
        panic!("{cmds:?}")
    };
    assert_eq!(id, "vol:1234");
    let at = t.path().join("media/KINGSTON");
    std::fs::create_dir_all(&at).unwrap();
    m.mount_event(MountEvent::Devices(vec![usb(Some(&at))]));
    m.mount_event(MountEvent::Done {
        op: *op,
        result: Ok(Some(at.clone())),
    });
    assert_eq!(m.tab(MAIN).unwrap().cwd, at);
    // U in it: the drive it is on; while a task runs it asks first.
    m.busy = 1;
    run(&mut m, MAIN, &["unmount"]);
    let Ask::Confirm { title, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(title.contains("while tasks run"));
    m.busy = 0;
    run(&mut m, MAIN, &["eject"]);
    assert!(matches!(sent(&mut m).as_slice(), [MountCmd::Eject { .. }]));
    // Gone: the tab goes back to Places.
    m.mount_event(MountEvent::Devices(vec![usb(None)]));
    assert!(crate::manager::places::is_places(&m.tab(MAIN).unwrap().cwd));
}

#[test]
fn a_server_password_offers_nautilus_choices_and_a_luks_one_does_not() {
    let (_t, _h, mut m) = places_mgr();
    run(&mut m, MAIN, &["connect sftp://me@nas:2222/srv"]);
    let cmds = sent(&mut m);
    let [MountCmd::Connect { op, uri, .. }] = cmds.as_slice() else {
        panic!("{cmds:?}")
    };
    assert_eq!(uri, "sftp://me@nas:2222/srv");
    assert_eq!(m.op_key(*op).unwrap(), "files:sftp://me@nas:2222");
    let ask = PasswordAsk {
        message: "Enter password for nas".into(),
        user: "me".into(),
        saving: true,
        ..Default::default()
    };
    m.mount_event(MountEvent::AskPassword { op: *op, ask });
    let Ask::Input {
        id,
        secret,
        choices,
        choice,
        ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert!(secret);
    assert_eq!(choices, mounts::REMEMBER.map(String::from));
    assert_eq!(choice, 1, "Nautilus' default: until you logout");
    m.answer_with(id, true, "hunter2", Some(2));
    let out = m.out.take();
    assert_eq!(
        out.mounts,
        [MountCmd::Reply {
            op: *op,
            reply: Reply::Password {
                user: None,
                domain: None,
                password: Secret("hunter2".into()),
                anonymous: false
            }
        }]
    );
    assert_eq!(out.remember.len(), 1);
    assert_eq!(out.remember[0].keep, mounts::Keep::Forever);
    assert!(!format!("{out:?}").contains("hunter2"), "never printed");
    m.mount_event(MountEvent::Done {
        op: *op,
        result: Err("Permission denied".into()),
    });
    assert!(m.out.take().notices[0].1.text.contains("Permission denied"));

    // A LUKS disk: the passphrase only, never kept.
    m.mount_event(MountEvent::Devices(vec![Device {
        encrypted: true,
        ..usb(None)
    }]));
    run(&mut m, MAIN, &["places"]);
    let i = names(&m, MAIN)
        .iter()
        .position(|x| x == "KINGSTON")
        .unwrap();
    run(&mut m, MAIN, &[&format!("arrow {i}"), "mount"]);
    let [MountCmd::Mount { op, .. }] = sent(&mut m)[..] else {
        panic!()
    };
    m.mount_event(MountEvent::AskPassword {
        op,
        ask: PasswordAsk {
            saving: true,
            ..Default::default()
        },
    });
    let Ask::Input {
        id, choices, title, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert!(choices.is_empty() && title.starts_with("Unlock"));
    m.answer_with(id, true, "luks pass", None);
    assert!(m.out.take().remember.is_empty());
}

#[test]
fn a_new_host_key_is_a_confirm_and_cancelling_aborts() {
    let (_t, _h, mut m) = places_mgr();
    run(&mut m, MAIN, &["connect pi"]);
    let [MountCmd::Connect { op, ref uri, .. }] = sent(&mut m)[..] else {
        panic!()
    };
    assert_eq!(uri, "sftp://pi/", "a bare host is sftp");
    m.mount_event(MountEvent::AskQuestion {
        op,
        message: "The identity of the remote computer (pi) is unknown.\nThe identity sent by the remote computer is ED25519 SHA256:abc.".into(),
        choices: vec!["Log In Anyway".into(), "Cancel Login".into()],
    });
    let Ask::Confirm {
        id, title, lines, ..
    } = last_ask(&mut m)
    else {
        panic!()
    };
    assert!(title.contains("unknown"));
    assert!(lines.iter().any(|l| l.contains("SHA256:abc")));
    m.answer(id, true, "");
    assert_eq!(
        sent(&mut m),
        [MountCmd::Reply {
            op,
            reply: Reply::Choice(0)
        }]
    );
    m.mount_event(MountEvent::AskQuestion {
        op,
        message: "Again?".into(),
        choices: vec!["Yes".into(), "No".into()],
    });
    let id = last_ask(&mut m).id();
    m.answer(id, false, "");
    assert_eq!(
        sent(&mut m),
        [MountCmd::Reply {
            op,
            reply: Reply::Abort
        }]
    );
}

#[test]
fn a_lost_server_keeps_its_listing_and_is_connected_again() {
    let (t, _h, mut m) = places_mgr();
    let root = t.path().join("gvfs/sftp:host=nas,user=me");
    std::fs::create_dir_all(root.join("srv")).unwrap();
    std::fs::write(root.join("srv/a.txt"), "a").unwrap();
    run(&mut m, MAIN, &["connect sftp://me@nas/srv"]);
    let [MountCmd::Connect { op, .. }] = sent(&mut m)[..] else {
        panic!()
    };
    m.mount_event(MountEvent::Devices(vec![server(&root)]));
    m.mount_event(MountEvent::Done {
        op,
        result: Ok(Some(root.join("srv"))),
    });
    assert_eq!(m.tab(MAIN).unwrap().cwd, root.join("srv"));
    assert_eq!(m.recent, ["sftp://me@nas/srv"]);
    assert!(m.out.take().recent, "saved");
    let v = m.view(MAIN, 0, 0.0).unwrap();
    let r = v.remote.unwrap();
    assert_eq!(
        (r.scheme.as_str(), r.host.as_str(), r.offline),
        ("sftp", "nas", false)
    );
    assert_eq!(m.remote_dirs(), [root.join("srv")]);
    // d on a server: no trash, a permanent delete.
    run(&mut m, MAIN, &["remove"]);
    let Ask::Confirm { title, danger, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert!(title.starts_with("Permanently delete") && danger);

    // The server goes away: the listing stays, a reconnect is due.
    std::fs::remove_dir_all(&root).unwrap();
    m.mount_event(MountEvent::Devices(vec![]));
    m.changed(&root.join("srv"));
    assert_eq!(names(&m, MAIN), ["a.txt"], "the last listing");
    assert!(m.view(MAIN, 0, 0.0).unwrap().remote.unwrap().offline);
    assert!(m.remote_dirs().is_empty(), "not polled while away");
    m.tick(Instant::now());
    assert!(sent(&mut m).is_empty(), "not yet");
    m.tick(Instant::now() + Duration::from_secs(2));
    let [MountCmd::Connect { op, ref uri, .. }] = sent(&mut m)[..] else {
        panic!()
    };
    assert_eq!(uri, "sftp://me@nas/");
    m.mount_event(MountEvent::Done {
        op,
        result: Err("Connection refused".into()),
    });
    assert_eq!(m.offline.values().next().unwrap().tries, 1);
    // R: now.
    run(&mut m, MAIN, &["reconnect"]);
    assert!(matches!(sent(&mut m)[..], [MountCmd::Connect { .. }]));
}

#[test]
fn connect_offers_ssh_hosts_and_recent_servers() {
    let (_t, _h, mut m) = places_mgr();
    m.recent = vec!["smb://nas/photos".into()];
    run(&mut m, MAIN, &["connect"]);
    let Ask::Input { suggest, title, .. } = last_ask(&mut m) else {
        panic!()
    };
    assert_eq!(title, "Connect to server:");
    let v: Vec<_> = suggest.iter().map(|s| s.value.as_str()).collect();
    assert_eq!(v, ["smb://nas/photos", "pi", "vps"]);
    run(&mut m, MAIN, &["connect smb://me:pw@nas/x"]);
    assert!(sent(&mut m).is_empty(), "no password in a location");
}
