//! The Nextcloud part (174) against a fake sync service on a temp socket:
//! emblems on the rows of a synced folder, the menu's commands and their
//! answers, Places' NEXTCLOUD section, the account's WebDAV connected with
//! the shared account's app password (a FakeStore, never kept), and
//! nothing left once the service goes.

use std::sync::Mutex;

use spectra_files_core::model::{NcPanel, Row};
use spectra_nextcloud_core::model::{
    AccountInfo, FolderState, NextcloudState, PairState, PathEntry, PathState,
};
use spectra_nextcloud_core::protocol::{ClientMsg as NcIn, ServerMsg as NcOut};
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use spectra_rt::net::UnixListener;

use super::*;
use crate::places::{FakeMounts, MountCmd, MountEvent, PasswordAsk, Reply, Secret};

const BROWSE: &str = "davs://alice@cloud.example.org/remote.php/dav/files/alice/";

type Got = Arc<Mutex<Vec<NcIn>>>;

fn state(docs: &Path) -> NextcloudState {
    NextcloudState {
        state: PairState::Pending,
        enabled: true,
        account: Some(AccountInfo {
            view: spectra_accounts::wire::AccountView {
                name: "nextcloud".into(),
                kind: "nextcloud".into(),
                url: "https://cloud.example.org".into(),
                host: "cloud.example.org".into(),
                login: "ok".into(),
                ..Default::default()
            },
            user: "alice".into(),
            activity: true,
            ..Default::default()
        }),
        signin: None,
        folders: vec![FolderState {
            id: docs.to_string_lossy().into_owned(),
            name: "docs".into(),
            local: "~/docs".into(),
            remote: "/Documents".into(),
            source: "config".into(),
            state: PairState::Pending,
            pending: 1,
            ..Default::default()
        }],
    }
}

/// One client at a time: hello and the state, then answers.
async fn fake(
    ln: UnixListener,
    docs: PathBuf,
    got: Got,
    mut stop: spectra_rt::sync::mpsc::UnboundedReceiver<()>,
) {
    let (s, _) = ln.accept().await.unwrap();
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    let say = async |w: &mut spectra_rt::net::UnixStream, m: NcOut| {
        let mut l = serde_json::to_string(&m).unwrap();
        l.push('\n');
        let _ = w.write_all(l.as_bytes()).await;
    };
    say(
        &mut w,
        NcOut::Hello {
            version: 1,
            pid: 1,
            build: String::new(),
        },
    )
    .await;
    say(
        &mut w,
        NcOut::State {
            state: state(&docs),
        },
    )
    .await;
    loop {
        let l = spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => l,
                _ => return,
            },
            _ = stop.recv() => return,
        };
        let m: NcIn = serde_json::from_str(&l).unwrap();
        got.lock().unwrap().push(m.clone());
        let seq = m.seq();
        let answer = match m {
            NcIn::Hello { .. } => continue,
            NcIn::Paths { dirs, .. } => {
                for d in dirs {
                    let entries = if Path::new(&d) == docs {
                        vec![
                            PathEntry {
                                name: "a.txt".into(),
                                state: PathState::Pending,
                                shared: false,
                            },
                            PathEntry {
                                name: "b.md".into(),
                                state: PathState::Synced,
                                shared: true,
                            },
                        ]
                    } else {
                        Vec::new()
                    };
                    let folder = docs.to_string_lossy().into_owned();
                    say(
                        &mut w,
                        NcOut::Paths {
                            dir: d,
                            folder,
                            entries,
                        },
                    )
                    .await;
                }
                NcOut::Done {
                    seq,
                    error: String::new(),
                }
            }
            NcIn::BrowseUrl { .. } => NcOut::Link {
                seq,
                url: BROWSE.into(),
            },
            NcIn::ShareLink { .. } => NcOut::Link {
                seq,
                url: "https://cloud.example.org/s/Xk3".into(),
            },
            NcIn::InternalLink { .. } => NcOut::Link {
                seq,
                url: "https://cloud.example.org/f/42".into(),
            },
            _ => NcOut::Done {
                seq,
                error: String::new(),
            },
        };
        say(&mut w, answer).await;
    }
}

pub(super) fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter().find(|r| r.name == name).expect(name)
}

pub(super) async fn rows_where(w: &mut Link, f: impl Fn(&[Row]) -> bool) -> Vec<Row> {
    w.within(T, |m: ServerMsg| match m {
        ServerMsg::Rows { which, rows } if which == "current" && f(&rows.rows) => Some(rows.rows),
        _ => None,
    })
    .await
    .expect("rows")
}

#[spectra_rt::test]
async fn emblems_menu_places_and_the_shared_password() {
    use spectra_secret::SecretStore;
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let docs = h.join("docs");
    std::fs::write(docs.join("a.txt"), "a").unwrap();
    std::fs::write(docs.join("b.md"), "b").unwrap();
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    // The shared account: its app password in the (fake) keyring.
    let accounts = t.path().join("state/spectra/accounts.json");
    std::fs::create_dir_all(accounts.parent().unwrap()).unwrap();
    std::fs::write(
        &accounts,
        r#"{"version":1,"accounts":[{"name":"nextcloud","kind":"nextcloud","url":"https://cloud.example.org","user":"alice","secret":"spectra/nextcloud"}]}"#,
    )
    .unwrap();
    let store = Arc::new(spectra_secret::FakeStore::default());
    store.set("spectra/nextcloud", "app-pw").await.unwrap();
    o.secrets = Some(store.clone());
    o.accounts = Some(accounts);
    let fake_mounts = FakeMounts::default();
    let sent = fake_mounts.sent.clone();
    let slot: Slot = Arc::default();
    let s2 = slot.clone();
    o.mounts = Some(Box::new(move |emit| {
        *s2.lock().unwrap() = Some(emit);
        Box::new(fake_mounts)
    }));
    let emit = move |ev: MountEvent| (slot.lock().unwrap().as_ref().unwrap())(ev);
    let nc_sock = t.path().join("nc.sock");
    let ln = UnixListener::bind(&nc_sock).unwrap();
    o.nextcloud = Some(nc_sock);
    let got: Got = Arc::default();
    let (stop, stopped) = spectra_rt::sync::mpsc::unbounded_channel();
    let _server = spectra_rt::spawn(fake(ln, docs.clone(), got.clone(), stopped));
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        // home: the synced folder itself carries its pair's state.
        let rows = rows_where(&mut w, |r| r.iter().any(|r| r.name == "docs" && !r.nc.is_empty())).await;
        assert_eq!(row(&rows, "docs").nc, "pending");
        assert_eq!(row(&rows, "notes.txt").nc, "", "outside every pair: nothing");

        w.send(&ClientMsg::Run { seq: 1, run: vec!["cd docs".into()] }).await.unwrap();
        let v = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::View(v) if v.nextcloud.is_some() => Some(v),
                _ => None,
            })
            .await
            .unwrap();
        let rows = rows_where(&mut w, |r| r.iter().any(|r| r.name == "a.txt" && r.nc == "pending")).await;
        assert_eq!(row(&rows, "a.txt").nc, "pending");
        assert_eq!((row(&rows, "b.md").nc.as_str(), row(&rows, "b.md").nc_shared), ("synced", true));
        assert_eq!(row(&rows, "secret-plan.txt").nc, "synced", "not listed: synced");
        assert!(got.lock().unwrap().iter().any(|m| matches!(m, NcIn::Paths { dirs, .. } if dirs == &[docs.to_string_lossy().into_owned()])));
        let nc = v.nextcloud.unwrap();
        assert_eq!((nc.folder.as_str(), nc.remote.as_str(), nc.emblems.as_str()), ("docs", "/Documents", "all"));

        // Copy share link on a.txt: the clipboard and a toast.
        w.send(&ClientMsg::Run { seq: 2, run: vec!["arrow top".into(), "nc_share".into()] }).await.unwrap();
        let text = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Clipboard { text } => Some(text),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(text, "https://cloud.example.org/s/Xk3");
        let target = got.lock().unwrap().iter().find_map(|m| match m {
            NcIn::ShareLink { target, .. } => Some(target.path.clone()),
            _ => None,
        });
        assert_eq!(target.as_deref(), Some(docs.join("a.txt").to_str().unwrap()));
        // Open in browser: only an address for this window to open.
        w.send(&ClientMsg::Run { seq: 3, run: vec!["nc_browser".into()] }).await.unwrap();
        let url = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::OpenUrl { url } => Some(url),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!(url, "https://cloud.example.org/f/42");
        // Versions… opens its panel, busy until the answer.
        w.send(&ClientMsg::Run { seq: 4, run: vec!["nc_versions".into()] }).await.unwrap();
        let p: NcPanel = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Nextcloud(p) => Some(*p),
                _ => None,
            })
            .await
            .unwrap();
        assert_eq!((p.kind.as_str(), p.name.as_str(), p.remote.as_str()), ("versions", "a.txt", "/Documents/a.txt"));

        // Places: the account and the synced folder.
        w.send(&ClientMsg::Run { seq: 5, run: vec!["places".into()] }).await.unwrap();
        let rows = rows_where(&mut w, |r| r.iter().any(|r| r.section == "nextcloud")).await;
        let ncs: Vec<(&str, &str)> = rows
            .iter()
            .filter(|r| r.section == "nextcloud")
            .map(|r| (r.name.as_str(), r.nc.as_str()))
            .collect();
        assert_eq!(ncs, [("alice@cloud.example.org", ""), ("docs", "pending")]);

        // The account's row connects its WebDAV; GVfs gets the shared app
        // password once, never kept, never typed.
        w.send(&ClientMsg::Run { seq: 6, run: vec!["places alice@cloud.example.org".into()] }).await.unwrap();
        let op = match next_cmd(&sent).await {
            MountCmd::Connect { op, uri, .. } => {
                assert_eq!(uri, BROWSE);
                op
            }
            c => panic!("{c:?}"),
        };
        emit(MountEvent::AskPassword { op, ask: PasswordAsk { saving: true, ..Default::default() } });
        assert_eq!(
            next_cmd(&sent).await,
            MountCmd::Reply {
                op,
                reply: Reply::Password { user: None, domain: None, password: Secret("app-pw".into()), anonymous: false }
            }
        );
        // Refused: it says so, the window is never asked to type it.
        emit(MountEvent::AskPassword { op, ask: PasswordAsk::default() });
        assert_eq!(next_cmd(&sent).await, MountCmd::Reply { op, reply: Reply::Abort });
        emit(MountEvent::Done { op, result: Err("refused".into()) });
        assert!(store.get("files:davs://alice@cloud.example.org").await.unwrap().is_none(), "Files kept nothing");

        // The service goes: no state left on any row.
        stop.send(()).unwrap();
        w.send(&ClientMsg::Run { seq: 7, run: vec![format!("cd {}", docs.display())] }).await.unwrap();
        let rows = rows_where(&mut w, |r| r.iter().any(|r| r.name == "a.txt") && r.iter().all(|r| r.nc.is_empty())).await;
        assert!(rows.iter().all(|r| !r.nc_shared));
    })
    .await;
}
