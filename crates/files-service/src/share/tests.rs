use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use spectra_rt::io::AsyncWriteExt;
use spectra_rt::net::UnixListener;

use super::*;

fn cast(on: bool, line: &[u8]) -> Cast {
    let mut c = hypr::parse(line).unwrap();
    c.on = on;
    c
}

#[test]
fn a_stop_waits_for_the_streams() {
    let mut t = Tracker::default();
    t.counted(Some(0));
    assert!(!t.on());
    assert!(!t.cast(cast(true, b"screencastv2>>1,monitor,DP-1")));
    assert!(t.on());
    // Hyprland's 500 ms "stop" while the stream still runs.
    assert!(t.cast(cast(false, b"screencastv2>>0,monitor,DP-1")));
    t.counted(Some(1));
    assert!(t.on() && t.again());
    t.counted(Some(0));
    assert!(!t.on() && !t.again());
}

#[test]
fn no_streams_end_an_unmatched_share_and_no_pw_dump_trusts_stops() {
    let mut t = Tracker::default();
    t.cast(cast(true, b"screencastv2>>1,window,old title"));
    t.cast(cast(false, b"screencastv2>>0,window,new title"));
    assert!(t.on(), "the keys differ");
    t.counted(Some(0));
    assert!(!t.on());

    let mut t = Tracker::default();
    t.counted(None);
    t.cast(cast(true, b"screencast>>1,0"));
    t.counted(None);
    assert!(t.on(), "no count yet: the share runs");
    t.cast(cast(false, b"screencast>>0,0"));
    t.counted(None);
    assert!(!t.on());
}

fn fake_pw_dump(dir: &Path, streams: &Path) -> std::ffi::OsString {
    let p = dir.join("pw-dump");
    std::fs::write(
        &p,
        format!(
            "#!/bin/sh\nn=$(cat '{}')\nif [ \"$n\" = 1 ]; then echo '[{{\"id\":1,\"type\":\"PipeWire:Interface:Node\",\"info\":{{\"props\":{{\"media.class\":\"Video/Source\",\"node.name\":\"xdph-streaming-1\"}}}}}}]'; else echo '[]'; fi\n",
            streams.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    p.into_os_string()
}

async fn wait_for(seen: &Arc<Mutex<Vec<Seen>>>, want: Seen) {
    for _ in 0..200 {
        if seen.lock().unwrap().last() == Some(&want) {
            return;
        }
        spectra_rt::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never {want:?}: {:?}", seen.lock().unwrap());
}

/// A fake Hyprland socket and pw-dump: a share on, Hyprland's early stop
/// while the stream runs, then the stream gone.
#[spectra_rt::test]
async fn watch_follows_hyprland_and_the_streams() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("hypr/sig");
    std::fs::create_dir_all(&dir).unwrap();
    let listener = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
    let streams = t.path().join("streams");
    std::fs::write(&streams, "0").unwrap();
    let env = Env {
        runtime: t.path().to_path_buf(),
        signature: Some("sig".into()),
        pw_dump: fake_pw_dump(t.path(), &streams),
    };
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s2 = seen.clone();
    let w = spectra_rt::spawn(watch(env, move |s| s2.lock().unwrap().push(s)));
    let (mut sock, _) = listener.accept().await.unwrap();
    let (off, on) = (
        Seen {
            known: true,
            on: false,
        },
        Seen {
            known: true,
            on: true,
        },
    );
    wait_for(&seen, off).await;
    sock.write_all(
        b"activewindow>>kitty,a secret title\nscreencast>>1,0\nscreencastv2>>1,monitor,DP-1\n",
    )
    .await
    .unwrap();
    wait_for(&seen, on).await;
    std::fs::write(&streams, "1").unwrap();
    sock.write_all(b"screencast>>0,0\nscreencastv2>>0,monitor,DP-1\n")
        .await
        .unwrap();
    spectra_rt::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        seen.lock().unwrap().last(),
        Some(&on),
        "the stream still runs"
    );
    std::fs::write(&streams, "0").unwrap();
    wait_for(&seen, off).await;
    drop(sock);
    drop(listener);
    wait_for(
        &seen,
        Seen {
            known: false,
            on: false,
        },
    )
    .await;
    w.abort();
}
