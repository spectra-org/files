//! Who owns a file on a server: never this computer's names for a
//! server's ids; the backend's ids or names, the server's names.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use spectra_files_core::protocol::MAIN;
use spectra_files_core::uri::Uri;

use super::*;
use crate::places::owners::{Names, Owner};
use crate::places::{Device, MountCmd, MountEvent};

/// A manager with GVfs' and the root connections' FUSE roots in a temp dir.
fn remote_mgr() -> (tempfile::TempDir, Manager) {
    let (t, h) = tree();
    let mut m = mgr(&h);
    m.env.gvfs = Some(t.path().join("gvfs"));
    m.env.sudo = Some(t.path().join("root"));
    (t, m)
}

/// A connected server's mount folder with `a.txt` and `b.txt`.
fn mount(m: &mut Manager, root: &Path, uri: &str) {
    std::fs::create_dir_all(root).unwrap();
    for f in ["a.txt", "b.txt"] {
        std::fs::write(root.join(f), f).unwrap();
    }
    let dev = Device {
        id: format!("mnt:{uri}"),
        path: Some(root.to_path_buf()),
        uri: uri.into(),
        network: true,
        ..Default::default()
    };
    let mut list = m.devices.clone();
    list.push(dev);
    m.mount_event(MountEvent::Devices(list));
    run(m, MAIN, &[&format!("cd '{}'", root.display())]);
}

fn owners(m: &Manager) -> Vec<(String, String, String)> {
    m.rows(MAIN)
        .unwrap()
        .rows
        .into_iter()
        .map(|r| (r.name, r.owner, r.group))
        .collect()
}

fn row(name: &str, owner: &str, group: &str) -> (String, String, String) {
    (name.into(), owner.into(), group.into())
}

fn names(pairs: &[(u32, &str)], groups: &[(u32, &str)]) -> Names {
    Names {
        users: pairs.iter().map(|(i, n)| (*i, n.to_string())).collect(),
        groups: groups.iter().map(|(i, n)| (*i, n.to_string())).collect(),
    }
}

#[test]
fn sftp_the_backends_ids_and_the_servers_names() {
    let (t, mut m) = remote_mgr();
    let root = t.path().join("gvfs/sftp:host=nas,port=2222,user=me");
    mount(&mut m, &root, "sftp://me@nas:2222/");
    assert_eq!(
        owners(&m),
        [row("a.txt", "", ""), row("b.txt", "", "")],
        "never the FUSE folder's (this computer's) user"
    );
    let out = m.owners_out();
    assert_eq!(out.mounts, [MountCmd::Owners { dir: root.clone() }]);
    assert_eq!(
        out.lookups,
        [(root.clone(), Uri::parse("sftp://me@nas:2222/").unwrap())]
    );
    let rev = m.tab(MAIN).unwrap().rev;
    let o = |uid, gid| Owner {
        uid: Some(uid),
        gid: Some(gid),
        ..Default::default()
    };
    m.mount_event(MountEvent::Owners {
        dir: root.clone(),
        owners: HashMap::from([("a.txt".into(), o(1500, 2500)), ("b.txt".into(), o(0, 0))]),
    });
    assert!(m.tab(MAIN).unwrap().rev > rev, "the rows go out again");
    assert_eq!(
        owners(&m),
        [row("a.txt", "1500", "2500"), row("b.txt", "0", "0")],
        "numbers until the server names them"
    );
    m.names_came(
        root.clone(),
        Some(names(
            &[(1500, "srvuser"), (0, "root")],
            &[(2500, "srvstaff")],
        )),
    );
    assert_eq!(
        owners(&m),
        [
            row("a.txt", "srvuser", "srvstaff"),
            row("b.txt", "root", "0")
        ],
        "an id the server has no name for stays a number"
    );
    assert_eq!(
        m.owners_out(),
        Default::default(),
        "once per folder listing and per connection"
    );
    // Polled with the same listing: not listed again; a new file: again.
    m.changed(&root);
    assert!(m.owners_out().mounts.is_empty());
    std::fs::write(root.join("c.txt"), "c").unwrap();
    m.changed(&root);
    assert_eq!(
        m.owners_out().mounts,
        [MountCmd::Owners { dir: root.clone() }]
    );

    // Reconnected: the names are looked up again.
    m.mount_event(MountEvent::Devices(vec![]));
    m.owners_retain();
    mount(&mut m, &root, "sftp://me@nas:2222/");
    m.owners_retain();
    assert_eq!(m.owners_out().lookups.len(), 1);
    m.names_came(root.clone(), None);
    assert_eq!(
        owners(&m)[0],
        row("a.txt", "1500", "2500"),
        "no names: numbers"
    );
}

#[test]
fn webdav_and_smb_have_no_owner() {
    let (t, mut m) = remote_mgr();
    for name in [
        "dav:host=cloud,ssl=true,user=jo",
        "smb-share:server=nas,share=photos",
    ] {
        let root = t.path().join("gvfs").join(name);
        mount(&mut m, &root, "dav://jo@cloud/");
        assert_eq!(owners(&m), [row("a.txt", "", ""), row("b.txt", "", "")]);
        assert_eq!(m.owners_out(), Default::default(), "nothing asked: {name}");
    }
}

#[test]
fn ftp_the_names_its_listing_gives_and_nfs_numbers() {
    let (t, mut m) = remote_mgr();
    let root = t.path().join("gvfs/ftp:host=files.example.org");
    mount(&mut m, &root, "ftp://files.example.org/");
    let out = m.owners_out();
    assert_eq!(out.mounts.len(), 1);
    assert!(out.lookups.is_empty(), "no ssh to an ftp server");
    let named = Owner {
        user: "www-data".into(),
        group: "www-data".into(),
        ..Default::default()
    };
    m.mount_event(MountEvent::Owners {
        dir: root.clone(),
        owners: HashMap::from([("a.txt".into(), named)]),
    });
    assert_eq!(
        owners(&m),
        [row("a.txt", "www-data", "www-data"), row("b.txt", "", "")]
    );

    let nfs = t.path().join("gvfs/nfs:host=nas");
    mount(&mut m, &nfs, "nfs://nas/");
    assert!(m.owners_out().lookups.is_empty());
    let ids = Owner {
        uid: Some(1001),
        gid: Some(100),
        ..Default::default()
    };
    m.mount_event(MountEvent::Owners {
        dir: nfs.clone(),
        owners: HashMap::from([("a.txt".into(), ids)]),
    });
    assert_eq!(owners(&m)[0], row("a.txt", "1001", "100"));
}

#[test]
fn root_over_ssh_the_file_systems_ids_and_the_servers_names() {
    let (t, mut m) = remote_mgr();
    let root = t.path().join("root/sftp+sudo:host=nas,user=admin");
    mount(&mut m, &root, "sftp+sudo://admin@nas/");
    let (uid, gid) = {
        let md = std::fs::metadata(root.join("a.txt")).unwrap();
        (md.uid(), md.gid())
    };
    assert_eq!(
        owners(&m)[0],
        row("a.txt", &uid.to_string(), &gid.to_string())
    );
    let out = m.owners_out();
    assert!(out.mounts.is_empty(), "sshfs has the server's ids itself");
    assert_eq!(
        out.lookups,
        [(root.clone(), Uri::parse("sftp://admin@nas/").unwrap())]
    );
    m.names_came(
        root.clone(),
        Some(names(&[(uid, "srvadmin")], &[(gid, "srvstaff")])),
    );
    assert_eq!(owners(&m)[0], row("a.txt", "srvadmin", "srvstaff"));
}

#[test]
fn this_computer_as_root_and_here_by_this_computers_names() {
    let (t, mut m) = remote_mgr();
    let root = t.path().join("root/sudo:host=localhost");
    mount(&mut m, &root, "sudo:///");
    let md = std::fs::metadata(root.join("a.txt")).unwrap();
    let local = row(
        "a.txt",
        &crate::fs::owner_name(md.uid()),
        &crate::fs::group_name(md.gid()),
    );
    assert_eq!(owners(&m)[0], local);
    assert_eq!(m.owners_out(), Default::default());
    let here: PathBuf = t.path().join("home");
    run(
        &mut m,
        MAIN,
        &[&format!("cd '{}'", here.join("docs").display())],
    );
    assert_eq!(owners(&m)[0], local);
}
