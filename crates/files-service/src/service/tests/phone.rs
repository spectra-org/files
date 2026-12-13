//! The connect app end to end (shell decision 170): a fake spectra-connect, the
//! real phone adapter; a window gets the phones in its view and its
//! "Send to <phone>" runs as a task to the end; a host never sees a phone.

use super::*;
use crate::places::connect::fake::{self, FakeConnect};
use crate::places::connect::{ConnectMounts, RETRY};
use crate::places::router::{Join, Router, Side};
use crate::places::{FakeMounts, Mounts};
use spectra_files_core::model::TaskState;

#[spectra_rt::test]
async fn a_window_sends_to_the_phone_and_a_host_never_sees_it() {
    let t = tempfile::tempdir().unwrap();
    let h = tree(t.path());
    let phone = FakeConnect::start(
        t.path().join("s-connect"),
        fake::state(vec![fake::device("a1", "Pixel 8", &t.path().join("a1"))]),
    );
    let socket = phone.socket.clone();
    let s2 = socket.clone();
    let o = Opts {
        phone: Some(socket),
        mounts: Some(Box::new(move |emit| {
            let join = Join::new(emit);
            Box::new(
                Router::new(
                    Box::new(FakeMounts::default()),
                    Box::new(FakeMounts::default()),
                )
                .with_connect(Box::new(ConnectMounts::start(
                    s2,
                    Default::default(),
                    join.side(Side::Phone),
                    RETRY,
                ))),
            ) as Box<dyn Mounts>
        })),
        ..opts(t.path(), &h, FakeSpawner::default())
    };
    with_service(o, |sock| async move {
        let mut host = hello(&sock, "spectra").await;
        let mut w = hello(&sock, "window").await;
        let v = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::View(v) if !v.phones.is_empty() => Some(v),
                _ => None,
            })
            .await
            .expect("the phone in the view");
        assert_eq!(v.phones[0].name, "Pixel 8");
        // docs, notes.txt: send notes.txt.
        w.send(&ClientMsg::Run {
            seq: 1,
            run: vec!["arrow 1".into(), "phone_send".into()],
        })
        .await
        .unwrap();
        let task = w
            .within(T, |m: ServerMsg| match m {
                ServerMsg::Tasks { list } => list
                    .into_iter()
                    .find(|t| t.kind == "phone" && t.state == TaskState::Done),
                _ => None,
            })
            .await
            .expect("the task done");
        assert_eq!(task.title, "Send notes.txt to Pixel 8");
        assert_eq!((task.done_files, task.total_files), (1, 1));
        let got = phone.got();
        assert_eq!(got[0]["type"], "share");
        assert!(got[0]["url"].as_str().unwrap().ends_with("/home/notes.txt"));
        // The host: counts only, never a phone's name.
        let mut seen = String::new();
        while let Some(l) =
            spectra_rt::time::timeout(Duration::from_millis(200), host.lines.next_line())
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
        {
            seen.push_str(&l);
        }
        assert!(!seen.is_empty() && !seen.contains("Pixel"), "{seen}");
    })
    .await;
}
