//! The official Nextcloud desktop client (179) against a fake one on a
//! temp runtime dir, speaking its socket's lines: the roots it registers,
//! statuses on the rows (asked and pushed), the view in client mode, its
//! menu verbatim and an item's command sent back. Pins the wire format.

use std::sync::Mutex;

use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use spectra_rt::net::UnixListener;
use spectra_rt::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::nextcloud::{row, rows_where};
use super::*;

type Got = Arc<Mutex<Vec<String>>>;

fn status(name: &str) -> &'static str {
    match name {
        "docs" => "OK",
        "a.txt" => "SYNC",
        "b.md" => "OK+SWM",
        "secret-plan.txt" => "IGNORE",
        _ => "NOP",
    }
}

/// One connection: registers `root`, answers statuses and menus as the
/// client does, records the rest, writes what `push` sends.
async fn fake(ln: UnixListener, root: PathBuf, got: Got, mut push: UnboundedReceiver<String>) {
    let (s, _) = ln.accept().await.unwrap();
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    let say = format!("REGISTER_PATH:{}\n", root.display());
    w.write_all(say.as_bytes()).await.unwrap();
    loop {
        let out = spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    got.lock().unwrap().push(l.clone());
                    let (verb, arg) = l.split_once(':').unwrap_or((&l, ""));
                    match verb {
                        "VERSION" => "VERSION:35.0.0:1.1\n".to_string(),
                        "RETRIEVE_FILE_STATUS" | "RETRIEVE_FOLDER_STATUS" => {
                            let name = arg.rsplit('/').next().unwrap();
                            format!("STATUS:{}:{arg}\n", status(name))
                        }
                        "GET_MENU_ITEMS" => (
                            "GET_MENU_ITEMS:BEGIN\nMENU_ITEM:SHARE::Share options\nMENU_ITEM:COPY_PRIVATE_LINK::Copy internal link\nMENU_ITEM:DISABLED:d:Resharing this file is not allowed\nMENU_ITEM:ACTIVITY::Activity\nGET_MENU_ITEMS:END\n"
                        )
                        .to_string(),
                        _ => continue,
                    }
                }
                _ => return,
            },
            p = push.recv() => match p {
                Some(p) => p,
                None => return,
            },
        };
        if w.write_all(out.as_bytes()).await.is_err() {
            return;
        }
    }
}

#[spectra_rt::test]
async fn the_official_clients_badges_and_menu() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let docs = h.join("docs");
    std::fs::write(docs.join("a.txt"), "a").unwrap();
    std::fs::write(docs.join("b.md"), "b").unwrap();
    let mut o = opts(t.path(), &h, FakeSpawner::default());
    let run = t.path().join("run");
    std::fs::create_dir_all(run.join("Nextcloud")).unwrap();
    let ln = UnixListener::bind(run.join("Nextcloud/socket")).unwrap();
    o.nc_runtime = Some(run);
    let got: Got = Arc::default();
    let (push, pushed) = unbounded_channel();
    let _client = spectra_rt::spawn(fake(ln, docs.clone(), got.clone(), pushed));
    with_service(o, |sock| async move {
        let mut w = hello(&sock, "window").await;
        // home: the synced folder's own row carries its state.
        let rows = rows_where(&mut w, |r| {
            r.iter().any(|r| r.name == "docs" && !r.nc.is_empty())
        })
        .await;
        assert_eq!(row(&rows, "docs").nc, "synced");
        assert_eq!(
            row(&rows, "notes.txt").nc,
            "",
            "outside every root: nothing"
        );

        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["cd docs".into(), "arrow top".into()],
        })
        .await
        .unwrap();
        // The statuses come back one by one, in no set order: wait for all.
        let rows = rows_where(&mut w, |r| {
            ["a.txt", "b.md", "secret-plan.txt"]
                .iter()
                .all(|n| r.iter().any(|r| r.name == *n && !r.nc.is_empty()))
        })
        .await;
        assert_eq!(row(&rows, "a.txt").nc, "syncing");
        assert_eq!(
            (row(&rows, "b.md").nc.as_str(), row(&rows, "b.md").nc_shared),
            ("synced", true)
        );
        assert_eq!(row(&rows, "secret-plan.txt").nc, "ignored");

        // The view: client mode, the hovered row's menu verbatim.
        let nc = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::View(v) => v.nextcloud.filter(|n| n.menu_for == "a.txt"),
                _ => None,
            })
            .await
            .expect("the client's menu for a.txt");
        assert!(nc.client && !nc.server);
        assert_eq!(nc.folder, "docs");
        let texts: Vec<_> = nc
            .menu
            .iter()
            .map(|i| (i.command.as_str(), i.text.as_str(), i.disabled))
            .collect();
        assert_eq!(
            texts,
            [
                ("SHARE", "Share options", false),
                ("COPY_PRIVATE_LINK", "Copy internal link", false),
                ("DISABLED", "Resharing this file is not allowed", true),
                ("ACTIVITY", "Activity", false)
            ]
        );
        let line = format!("SHARE:{}", docs.join("a.txt").display());
        w.send(&ClientMsg::Run {
            seq: 2,
            run: vec!["nc_client SHARE".into()],
        })
        .await
        .unwrap();
        // Up to T: a slow runner.
        for _ in 0..250 {
            if got.lock().unwrap().contains(&line) {
                break;
            }
            spectra_rt::time::sleep(Duration::from_millis(20)).await;
        }
        let got = got.lock().unwrap().clone();
        assert!(got.contains(&line), "{got:?}");
        assert!(got.contains(&"VERSION:".to_string()));

        // A pushed status changes the row.
        push.send(format!("STATUS:OK:{}\n", docs.join("a.txt").display()))
            .unwrap();
        let rows = rows_where(&mut w, |r| {
            r.iter().any(|r| r.name == "a.txt" && r.nc == "synced")
        })
        .await;
        assert_eq!(row(&rows, "a.txt").nc, "synced");
    })
    .await;
}
