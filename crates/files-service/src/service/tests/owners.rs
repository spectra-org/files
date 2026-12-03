//! A server's owners reach the window without a command: the backend's
//! ids through the `Mounts` port, the server's names from one lookup off
//! the loop.

use std::collections::HashMap;
use std::sync::Mutex;

use super::*;
use crate::manager::places::PlacesEnv;
use crate::places::owners::{Lookup, Names, Owner};
use crate::places::{Device, FakeMounts, MountCmd, MountEvent};
use spectra_files_core::uri::Uri;

/// Answers every server with the same names, counting the asks.
#[derive(Default)]
struct FakeLookup {
    asked: Mutex<Vec<String>>,
}

impl Lookup for FakeLookup {
    fn names(&self, server: &Uri) -> Result<Names, String> {
        self.asked.lock().unwrap().push(server.text());
        Ok(Names {
            users: HashMap::from([(1500, "srvuser".into())]),
            groups: HashMap::from([(2500, "srvstaff".into())]),
        })
    }
}

/// Waits for the window's rows of `dir` to say `want` (owner group) first.
async fn first_owner(w: &mut Link, dir: &Path, want: &str) -> bool {
    let d = dir.to_string_lossy().into_owned();
    w.within(T, |m: ServerMsg| match m {
        ServerMsg::Rows { which, rows } if which == "current" && rows.path == d => {
            let r = rows.rows.first()?;
            (format!("{} {}", r.owner, r.group) == want).then_some(())
        }
        _ => None,
    })
    .await
    .is_some()
}

#[spectra_rt::test]
async fn sftp_owners_come_from_the_backend_and_the_server() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let gvfs = t.path().join("gvfs");
    let root = gvfs.join("sftp:host=nas,user=me");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    let fake = FakeMounts::default();
    let sent = fake.sent.clone();
    let slot: Slot = Arc::default();
    let s2 = slot.clone();
    o.mounts = Some(Box::new(move |emit| {
        *s2.lock().unwrap() = Some(emit);
        Box::new(fake)
    }));
    let mut env = PlacesEnv::for_home(&h);
    env.gvfs = Some(gvfs);
    o.places_env = Some(env);
    let lookup = Arc::new(FakeLookup::default());
    o.lookup = Some(lookup.clone());
    let emit = move |ev: MountEvent| (slot.lock().unwrap().as_ref().unwrap())(ev);
    let dir = root.clone();
    with_service(o, |sock| async move {
        emit(MountEvent::Devices(vec![Device {
            id: "mnt:sftp://me@nas/".into(),
            path: Some(dir.clone()),
            uri: "sftp://me@nas/".into(),
            network: true,
            ..Default::default()
        }]));
        let mut w = hello(&sock, "window").await;
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec![format!("cd '{}'", dir.display())],
        })
        .await
        .unwrap();
        assert!(
            first_owner(&mut w, &dir, " ").await,
            "no owner before the backend's"
        );
        let asked = || {
            sent.lock()
                .unwrap()
                .iter()
                .any(|c| *c == MountCmd::Owners { dir: dir.clone() })
        };
        for _ in 0..50 {
            if asked() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(asked(), "the backend is asked for the folder");
        emit(MountEvent::Owners {
            dir: dir.clone(),
            owners: HashMap::from([(
                "a.txt".into(),
                Owner {
                    uid: Some(1500),
                    gid: Some(2500),
                    ..Default::default()
                },
            )]),
        });
        assert!(
            first_owner(&mut w, &dir, "srvuser srvstaff").await,
            "the server's names, without a command"
        );
        assert_eq!(*lookup.asked.lock().unwrap(), ["sftp://me@nas/"], "once");
    })
    .await;
}
