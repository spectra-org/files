//! One connection attempt: the transport and sshfs, the retry with a
//! password, and the watch over the running pair.

use super::*;

/// One try: the transport with `password` (None: NOPASSWD first), sshfs on
/// its pipes; up, or why not.
pub(super) fn attempt(
    inner: &Arc<Inner>,
    op: u64,
    u: Uri,
    server: String,
    password: Option<String>,
    tries: u32,
) {
    let id = id_of(&u);
    let mnt = inner.base.join(cmd::mount_name(&u));
    // A mount left by a dead connection first (it fails every stat).
    unmount(&mnt);
    if let Err(e) = std::fs::create_dir_all(&mnt) {
        eprintln!("files: a root connection's folder: {e}");
        return inner.done(op, Err(format!("{}: {e}", mnt.display())));
    }
    let t = cmd::transport(&u, &server);
    let mut transport = match Command::new(&t[0])
        .args(&t[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return inner.done(op, Err(format!("{}: {e}", t[0]))),
    };
    let mut stdin = transport.stdin.take().unwrap();
    // The line before the SFTP stream: the script reads it, sudo -S gets it.
    let line = password.clone().unwrap_or_default();
    if stdin.write_all(format!("{line}\n").as_bytes()).is_err() {
        let _ = transport.kill();
    }
    drop(line);
    let err = read_all(transport.stderr.take().unwrap());
    let s = cmd::sshfs(&mnt);
    let sshfs = Command::new(&s[0])
        .args(&s[1..])
        .stdin(Stdio::from(transport.stdout.take().unwrap()))
        .stdout(Stdio::from(stdin))
        .stderr(Stdio::piped())
        .spawn();
    let mut sshfs = match sshfs {
        Ok(c) => c,
        Err(e) => {
            let _ = transport.kill();
            let _ = transport.wait();
            return inner.done(op, Err(format!("sshfs: {e} (Files' package brings it)")));
        }
    };
    let fs_err = read_all(sshfs.stderr.take().unwrap());
    let start = Instant::now();
    let up = loop {
        // Mounted is not up yet: sshfs mounts before the SFTP hello is
        // through. A listing needs the whole way (ssh, sudo, sftp-server).
        if is_mounted(&mnt) {
            break std::fs::read_dir(&mnt).is_ok();
        }
        let ended =
            matches!(sshfs.try_wait(), Ok(Some(_))) || matches!(transport.try_wait(), Ok(Some(_)));
        if ended || start.elapsed() > UP {
            break false;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if up {
        let dev = device(&u, &mnt);
        inner.st.lock().unwrap().live.insert(
            id.clone(),
            Live {
                dev,
                mnt: mnt.clone(),
                transport: transport.id(),
                leaving: false,
            },
        );
        watch(inner.clone(), id, sshfs, transport, [err, fs_err]);
        inner.publish();
        return inner.done(op, Ok(Some(mnt.join(u.path.trim_start_matches('/')))));
    }
    let _ = sshfs.kill();
    let _ = transport.kill();
    let _ = sshfs.wait();
    let _ = transport.wait();
    unmount(&mnt);
    let text = format!(
        "{}{}",
        err.join().unwrap_or_default(),
        fs_err.join().unwrap_or_default()
    );
    let why = cmd::classify(&text, password.is_some());
    let kind = match &why {
        Failure::Other(_) => "ssh, sudo or sshfs said no",
        Failure::NeedPassword => "sudo wants a password",
        Failure::WrongPassword => "a wrong sudo password",
        Failure::NoSftpServer => "no sftp-server",
    };
    eprintln!("files: a root connection failed: {kind}");
    match why {
        Failure::NeedPassword => ask(inner, op, u, server, tries, String::new()),
        Failure::WrongPassword if tries + 1 < TRIES => {
            ask(inner, op, u, server, tries + 1, "Sorry, try again.".into())
        }
        Failure::WrongPassword => inner.done(op, Err("sudo: wrong password".into())),
        Failure::NoSftpServer => inner.done(
            op,
            Err(format!(
                "no sftp-server found on {}: set its sftp_server in [places] servers",
                if u.host.is_empty() {
                    "this computer"
                } else {
                    &u.host
                }
            )),
        ),
        Failure::Other(m) => inner.done(op, Err(m)),
    }
}

fn ask(inner: &Inner, op: u64, uri: Uri, server: String, tries: u32, message: String) {
    let user = if uri.is_local_sudo() {
        std::env::var("USER").unwrap_or_default()
    } else {
        uri.user.clone()
    };
    inner
        .st
        .lock()
        .unwrap()
        .waiting
        .insert(op, Waiting { uri, server, tries });
    inner.emit(MountEvent::AskPassword {
        op,
        ask: PasswordAsk {
            message,
            user,
            saving: true,
            sudo: true,
            ..Default::default()
        },
    });
}

pub(super) fn device(u: &Uri, mnt: &Path) -> Device {
    let local = u.is_local_sudo();
    Device {
        id: id_of(u),
        name: if local {
            "File system as root".into()
        } else {
            format!("{} as root", u.host)
        },
        kind: if local { "root" } else { "server" }.into(),
        detail: if local { "sudo".into() } else { "sftp".into() },
        fs: "sshfs".into(),
        path: Some(mnt.to_path_buf()),
        uri: Uri {
            path: "/".into(),
            ..u.clone()
        }
        .text(),
        network: !local,
        can_unmount: true,
        root: true,
        ..Default::default()
    }
}

/// When sshfs ends (unmounted, or the link died), the connection is gone.
fn watch(
    inner: Arc<Inner>,
    id: String,
    mut sshfs: Child,
    mut transport: Child,
    errs: [std::thread::JoinHandle<String>; 2],
) {
    // Read to the end (the pipes never fill), not kept.
    drop(errs);
    std::thread::spawn(move || {
        let _ = sshfs.wait();
        let _ = transport.kill();
        let _ = transport.wait();
        let gone = inner.st.lock().unwrap().live.remove(&id);
        if let Some(l) = gone {
            unmount(&l.mnt);
            if !l.leaving {
                // Not ssh's words: they name the host (it stays in the window).
                eprintln!("files: a root connection ended");
            }
        }
        inner.publish();
    });
}

fn read_all(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = r.read_to_string(&mut s);
        s
    })
}
