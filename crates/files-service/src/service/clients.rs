//! The socket's connections: each gets `hello`, its lines go to the core as
//! `In::Line`, and what the core sends it is written out.

use std::time::Duration;

use spectra_files_core::protocol::ClientMsg;
use spectra_rt::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, NextLine};
use spectra_rt::net::{UnixListener, UnixStream};
use spectra_rt::sync::mpsc::{self, UnboundedSender};

use super::core::In;

pub async fn serve(listener: UnixListener, core: UnboundedSender<In>, hello: String) {
    let mut conns = spectra_rt::JoinSet::new();
    let mut next = 1u64;
    loop {
        spectra_rt::select! {
            a = listener.accept() => match a {
                Ok((s, _)) => {
                    conns.spawn(client(s, next, core.clone(), hello.clone()));
                    next += 1;
                }
                Err(_) => spectra_rt::time::sleep(Duration::from_millis(100)).await,
            },
            Some(_) = conns.join_next() => {},
        }
    }
}

async fn client(s: UnixStream, cid: u64, core: UnboundedSender<In>, hello: String) {
    let mut lines = BufReader::new(s.clone()).lines();
    let mut w = s;
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    if w.write_all(hello.as_bytes()).await.is_err() {
        return;
    }
    let _ = core.send(In::Connected { cid, tx });
    loop {
        let out = spectra_rt::select! {
            l = lines.next_line() => match l {
                Ok(Some(l)) => {
                    if l.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<ClientMsg>(&l) {
                        Ok(msg) => { let _ = core.send(In::Line { cid, msg }); }
                        Err(_) => eprintln!("files: a client sent a line it should not"),
                    }
                    continue;
                }
                _ => break,
            },
            m = rx.recv() => match m {
                Some(m) => m,
                None => break,
            },
        };
        if w.write_all(out.as_bytes()).await.is_err() {
            break;
        }
    }
    let _ = core.send(In::Gone { cid });
}
