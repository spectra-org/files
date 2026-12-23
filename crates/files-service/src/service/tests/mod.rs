use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use spectra_files_core::config::Source;
use spectra_files_core::model::{PickKind, PickSpec};
use spectra_files_core::protocol::{ClientMsg, ServerMsg};
use spectra_rt::io::NextLine;
use spectra_servicekit::link::Link;

use super::*;
use crate::open::FakeSpawner;

const T: Duration = Duration::from_secs(5);

fn tree(d: &Path) -> PathBuf {
    let h = d.join("home");
    std::fs::create_dir_all(h.join("docs")).unwrap();
    std::fs::write(h.join("docs/secret-plan.txt"), "x").unwrap();
    std::fs::write(h.join("notes.txt"), "n").unwrap();
    h
}

fn opts(d: &Path, h: &Path, spawner: FakeSpawner) -> Opts {
    Opts {
        source: Box::new(|| Source::Default),
        home: h.to_path_buf(),
        spawner: Arc::new(spawner),
        trash: Some(Trash {
            home: d.join("data/Trash"),
            uid: 1,
        }),
        roots: crate::roots::Roots::all(),
        watch: false,
        share: None,
        mounts: None,
        secrets: None,
        state: None,
        places_env: None,
        notifier: None,
        lookup: None,
        phone: None,
        kdeconnect: Default::default(),
        nextcloud: None,
        accounts: None,
        nc_runtime: None,
        clipboard: None,
        socket: d.join("s-files"),
        shutdown: Box::pin(std::future::pending()),
    }
}

/// Runs `body` beside the service (its shutdown is not Send).
async fn with_service<F: std::future::Future<Output = ()>>(
    o: Opts,
    body: impl FnOnce(PathBuf) -> F,
) {
    let sock = o.socket.clone();
    let service = async move {
        serve(o).await.unwrap();
        panic!("the service ended");
    };
    let run = async move {
        for _ in 0..50 {
            if Link::connect(&sock).await.is_ok() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        body(sock).await
    };
    spectra_rt::future::or(service, run).await;
}

async fn hello(sock: &Path, client: &str) -> Link {
    let mut l = Link::connect(sock).await.unwrap();
    l.send(&ClientMsg::Hello {
        client: client.into(),
        role: String::new(),
        session: None,
    })
    .await
    .unwrap();
    l
}

#[spectra_rt::test]
async fn a_window_moves_and_a_host_sees_counts_only() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    with_service(
        opts(t.path(), &h, FakeSpawner::default()),
        |sock| async move {
            let mut host = hello(&sock, "spectra").await;
            let mut w = hello(&sock, "window").await;
            let rows = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Rows { which, rows } if which == "current" => Some(rows),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(
                rows.rows
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>(),
                ["docs", "notes.txt"]
            );
            w.send(&ClientMsg::Run {
                seq: 7,
                run: vec!["arrow next".into()],
            })
            .await
            .unwrap();
            let v = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::View(v) if v.ack == 7 => Some(v),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(v.cursor, 1);
            w.send(&ClientMsg::Run {
                seq: 8,
                run: vec![
                    "arrow top".into(),
                    "enter".into(),
                    "yank".into(),
                    "leave".into(),
                    "paste".into(),
                ],
            })
            .await
            .unwrap();
            let tasks = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Tasks { list } if list.iter().any(|t| !t.running()) => Some(list),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(tasks[0].title, "Copy secret-plan.txt → home");
            assert!(h.join("secret-plan.txt").exists());
            // The host only ever got counts.
            host.send(&ClientMsg::Host { sharing: true }).await.unwrap();
            w.within(T, |m: ServerMsg| match m {
                ServerMsg::View(v) if v.sharing && v.share_known => Some(()),
                _ => None,
            })
            .await
            .unwrap();
            let mut seen = Vec::new();
            while let Some(l) =
                spectra_rt::time::timeout(Duration::from_millis(300), host.lines.next_line())
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .flatten()
            {
                seen.push(l);
            }
            assert!(
                seen.iter().any(|l| l.contains("\"type\":\"info\"")),
                "no info for the host"
            );
            for l in &seen {
                assert!(
                    !l.contains("secret") && !l.contains("notes"),
                    "a host saw a name"
                );
            }
        },
    )
    .await;
}

/// A fake chooser run: what the portal does, with a fake window driving the keys.
#[spectra_rt::test]
async fn a_pick_goes_to_its_asker_only() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    with_service(
        opts(t.path(), &h, FakeSpawner::default()),
        |sock| async move {
            let mut portal = hello(&sock, "portal").await;
            let mut main = hello(&sock, "window").await;
            portal
                .send(&ClientMsg::PickStart {
                    spec: PickSpec {
                        kind: PickKind::Open,
                        multiple: true,
                        ..Default::default()
                    },
                })
                .await
                .unwrap();
            let sid = portal
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Picking { session } => Some(session),
                    _ => None,
                })
                .await
                .unwrap();
            let mut pick = hello(&sock, &format!("pick:{sid}")).await;
            let v = pick
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::View(v) => Some(v),
                    _ => None,
                })
                .await
                .unwrap();
            assert!(v.pick.is_some());
            pick.send(&ClientMsg::Run {
                seq: 1,
                run: vec!["open".into(), "visual_mode".into(), "open".into()],
            })
            .await
            .unwrap();
            let got = portal
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Picked { result, .. } => Some(result),
                    _ => None,
                })
                .await
                .unwrap();
            assert_eq!(
                got.paths,
                [h.join("docs/secret-plan.txt").to_string_lossy()]
            );
            assert!(
                pick.within(T, |m: ServerMsg| matches!(m, ServerMsg::Close)
                    .then_some(()))
                    .await
                    .is_some()
            );
            // The main window never heard of it.
            let mut seen = Vec::new();
            while let Some(l) =
                spectra_rt::time::timeout(Duration::from_millis(300), main.lines.next_line())
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .flatten()
            {
                seen.push(l);
            }
            assert!(
                seen.iter()
                    .all(|l| !l.contains("\"picked\"") && !l.contains("\"picking\"")),
                "the main window saw the pick"
            );
        },
    )
    .await;
}

#[spectra_rt::test]
async fn a_pick_ends_when_its_asker_goes() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    with_service(
        opts(t.path(), &h, FakeSpawner::default()),
        |sock| async move {
            let mut portal = hello(&sock, "portal").await;
            portal
                .send(&ClientMsg::PickStart {
                    spec: PickSpec::default(),
                })
                .await
                .unwrap();
            let sid = portal
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Picking { session } => Some(session),
                    _ => None,
                })
                .await
                .unwrap();
            let mut pick = hello(&sock, &format!("pick:{sid}")).await;
            drop(portal);
            assert!(
                pick.within(T, |m: ServerMsg| matches!(m, ServerMsg::Close)
                    .then_some(()))
                    .await
                    .is_some()
            );
        },
    )
    .await;
}

/// Without Spectra: a fake Hyprland socket says a share started and ended;
/// the window's view follows (no pw-dump: stops are trusted).
#[spectra_rt::test]
async fn hyprland_shares_reach_the_view_without_a_host() {
    use spectra_rt::io::AsyncWriteExt;
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    std::fs::create_dir_all(t.path().join("hypr/sig")).unwrap();
    let hypr =
        spectra_rt::net::UnixListener::bind(t.path().join("hypr/sig/.socket2.sock")).unwrap();
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    o.share = Some(crate::share::Env {
        runtime: t.path().to_path_buf(),
        signature: Some("sig".into()),
        pw_dump: t.path().join("no-pw-dump").into_os_string(),
    });
    with_service(o, |sock| async move {
        let (mut events, _) = hypr.accept().await.unwrap();
        let mut w = hello(&sock, "window").await;
        let view = |want: bool| {
            move |m: ServerMsg| match m {
                ServerMsg::View(v) if v.share_known && v.sharing == want => Some(()),
                _ => None,
            }
        };
        w.within(T, view(false)).await.unwrap();
        events
            .write_all(b"screencastv2>>1,monitor,DP-1\n")
            .await
            .unwrap();
        w.within(T, view(true)).await.unwrap();
        events
            .write_all(b"screencastv2>>0,monitor,DP-1\n")
            .await
            .unwrap();
        w.within(T, view(false)).await.unwrap();
    })
    .await;
}

/// 108's bug in Files: a window of a new build met a service of the old
/// one. A client of another build has it retire (socket free, its clients
/// told `bye`, it stops); one of the same build leaves it be.
#[spectra_rt::test]
async fn another_build_retires_the_service_the_same_build_keeps_it() {
    use crate::cli::current::{Outcome, ensure};
    use spectra_files_core::launch::Build;
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let o = opts(t.path(), &h, FakeSpawner::default());
    let sock = o.socket.clone();
    let service = async move { serve(o).await.unwrap() };
    let client = async move {
        for _ in 0..50 {
            if Link::connect(&sock).await.is_ok() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        // The service runs this very test binary: the same build.
        assert_eq!(
            ensure(&sock, &Build::running()).await.unwrap(),
            Outcome::Current
        );
        assert!(Link::connect(&sock).await.is_ok(), "the same build stays");
        let mut window = hello(&sock, "window").await;
        let other = Build {
            exe: "/nix/store/new-files/bin/.spectra-files-wrapped".into(),
            id: "1-2.3".into(),
        };
        let out = ensure(&sock, &other).await.unwrap();
        assert!(matches!(out, Outcome::Retired { tasks: 0, .. }), "{out:?}");
        assert!(out.say().unwrap().contains("another install"));
        assert!(Link::connect(&sock).await.is_err(), "the socket is free");
        let bye = window
            .within(T, |m: ServerMsg| matches!(m, ServerMsg::Bye).then_some(()))
            .await;
        assert!(bye.is_some(), "its window was told");
    };
    let (_, ()) = spectra_rt::future::zip(service, client).await;
}

type Slot = Arc<std::sync::Mutex<Option<Box<dyn Fn(crate::places::MountEvent) + Send>>>>;

/// The fake port's commands as they come (waits for at least one).
async fn next_cmd(
    sent: &Arc<std::sync::Mutex<Vec<crate::places::MountCmd>>>,
) -> crate::places::MountCmd {
    for _ in 0..250 {
        if let Some(c) = {
            let mut s = sent.lock().unwrap();
            (!s.is_empty()).then(|| s.remove(0))
        } {
            return c;
        }
        spectra_rt::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no command for the mounts port");
}

/// 155's passwords: "until you logout" is answered from memory on the next
/// connect, "forever" from the keyring (a FakeStore), and the window is
/// asked only when nothing kept fits.
#[spectra_rt::test]
async fn kept_passwords_answer_the_next_connect() {
    use crate::places::{FakeMounts, MountCmd, MountEvent, PasswordAsk, Reply, Secret};
    use spectra_files_core::model::Ask;
    use spectra_secret::SecretStore;
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    let fake = FakeMounts::default();
    let sent = fake.sent.clone();
    let slot: Slot = Arc::default();
    let s2 = slot.clone();
    o.mounts = Some(Box::new(move |emit| {
        *s2.lock().unwrap() = Some(emit);
        Box::new(fake)
    }));
    let store = Arc::new(spectra_secret::FakeStore::default());
    o.secrets = Some(store.clone());
    o.state = Some(t.path().join("state"));
    let emit = move |ev: MountEvent| (slot.lock().unwrap().as_ref().unwrap())(ev);
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        let ask = || PasswordAsk {
            user: "me".into(),
            saving: true,
            ..Default::default()
        };
        let mut seq = 0;
        let mut connect = async |w: &mut Link, uri: &str| {
            seq += 1;
            w.send(&ClientMsg::Run {
                seq,
                run: vec![format!("connect {uri}")],
            })
            .await
            .unwrap();
            match next_cmd(&sent).await {
                MountCmd::Connect { op, .. } => op,
                c => panic!("{c:?}"),
            }
        };
        let typed = async |w: &mut Link, choice: usize| {
            let id = w
                .within(T, |m: ServerMsg| match m {
                    ServerMsg::Ask(Ask::Input {
                        id, secret: true, ..
                    }) => Some(id),
                    _ => None,
                })
                .await
                .expect("the window is asked");
            w.send(&ClientMsg::Answer {
                id,
                ok: true,
                value: "pw".into(),
                choice: Some(choice),
            })
            .await
            .unwrap();
        };
        let pw = Reply::Password {
            user: None,
            domain: None,
            password: Secret("pw".into()),
            anonymous: false,
        };

        // Until logout.
        let op = connect(&mut w, "sftp://me@nas/").await;
        emit(MountEvent::AskPassword { op, ask: ask() });
        typed(&mut w, 1).await;
        assert_eq!(
            next_cmd(&sent).await,
            MountCmd::Reply {
                op,
                reply: pw.clone()
            }
        );
        emit(MountEvent::Done {
            op,
            result: Ok(None),
        });
        let op = connect(&mut w, "sftp://me@nas/").await;
        emit(MountEvent::AskPassword { op, ask: ask() });
        assert_eq!(
            next_cmd(&sent).await,
            MountCmd::Reply {
                op,
                reply: pw.clone()
            },
            "answered from memory"
        );
        // Wrong after all: the second ask goes to the window.
        emit(MountEvent::AskPassword { op, ask: ask() });
        typed(&mut w, 0).await;
        assert_eq!(
            next_cmd(&sent).await,
            MountCmd::Reply {
                op,
                reply: pw.clone()
            }
        );

        // Forever: the keyring, once the mount worked.
        let op = connect(&mut w, "sftp://me@other/").await;
        emit(MountEvent::AskPassword { op, ask: ask() });
        typed(&mut w, 2).await;
        next_cmd(&sent).await;
        assert!(store.get("files:sftp://me@other").await.unwrap().is_none());
        emit(MountEvent::Done {
            op,
            result: Ok(None),
        });
        for _ in 0..100 {
            if store.get("files:sftp://me@other").await.unwrap().is_some() {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        let kept = store.get("files:sftp://me@other").await.unwrap().unwrap();
        assert!(kept.contains("\"pw\""), "kept as JSON in the keyring");
        let op = connect(&mut w, "sftp://me@other/").await;
        emit(MountEvent::AskPassword { op, ask: ask() });
        assert_eq!(
            next_cmd(&sent).await,
            MountCmd::Reply { op, reply: pw },
            "answered from the keyring"
        );
    })
    .await;
}
mod clipboard;
mod devices;
mod nc_client;
mod nextcloud;
mod owners;
mod phase2;
mod phone;
mod search;
mod share;
mod sorting;
mod toolbar;
