//! Root connections (155): a `Mounts` adapter for `sftp+sudo://user@host/`
//! and `sudo:///` (this computer). GVfs cannot run its sftp backend's
//! server side with sudo, so Files does what `sshfs -o sftp_server="sudo
//! …"` and WinSCP's "SFTP server" setting do: `ssh` (your keys, agent,
//! ssh config and ProxyJump) runs a short script that starts the server's
//! `sftp-server` with sudo, and sshfs in passive mode speaks SFTP over that
//! pipe and mounts it under `remote::sudo_root()`; locally the same script
//! runs without ssh. Files' fs, tasks and previews then work on the FUSE
//! path as on GVfs'. sudo's password goes through the same ask as a
//! server's (forgotten by default); NOPASSWD rules need none.
//!
//! Processes: the transport and sshfs per connection, owned here; the
//! connection ends with `fusermount3 -u` (sshfs then exits); a dead link
//! ends sshfs, the device goes away and the manager connects again.

pub mod cmd;

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use spectra_files_core::uri::Uri;

use super::{Device, MountCmd, MountEvent, Mounts, PasswordAsk, Reply};
use cmd::Failure;

/// How long a connection may take to mount (ssh, sudo, the SFTP hello).
const UP: Duration = Duration::from_secs(30);
/// sudo's own count of tries.
const TRIES: u32 = 3;

type Emit = Box<dyn Fn(MountEvent) + Send>;

struct Live {
    dev: Device,
    mnt: PathBuf,
    transport: u32,
    leaving: bool,
}

struct Waiting {
    uri: Uri,
    server: String,
    tries: u32,
}

#[derive(Default)]
struct St {
    live: BTreeMap<String, Live>,
    waiting: HashMap<u64, Waiting>,
}

struct Inner {
    emit: Mutex<Emit>,
    st: Mutex<St>,
    base: PathBuf,
}

pub struct SudoMounts {
    inner: Arc<Inner>,
}

impl SudoMounts {
    /// Connections go under `base` (`remote::sudo_root()`).
    pub fn new(base: PathBuf, emit: Emit) -> SudoMounts {
        SudoMounts {
            inner: Arc::new(Inner {
                emit: Mutex::new(emit),
                st: Mutex::new(St::default()),
                base,
            }),
        }
    }
}

impl Inner {
    fn emit(&self, ev: MountEvent) {
        (self.emit.lock().unwrap())(ev);
    }

    fn publish(&self) {
        let list = self
            .st
            .lock()
            .unwrap()
            .live
            .values()
            .map(|l| l.dev.clone())
            .collect();
        self.emit(MountEvent::Devices(list));
    }

    fn done(&self, op: u64, r: Result<Option<PathBuf>, String>) {
        self.emit(MountEvent::Done { op, result: r });
    }
}

impl Mounts for SudoMounts {
    fn send(&mut self, cmd: MountCmd) {
        let inner = self.inner.clone();
        match cmd {
            MountCmd::Connect {
                op,
                uri,
                sftp_server,
            } => {
                let Some(u) = Uri::parse(&uri).filter(Uri::is_sudo) else {
                    return inner.done(op, Err(format!("not a root location: {uri}")));
                };
                let id = id_of(&u);
                if let Some(l) = inner.st.lock().unwrap().live.get(&id) {
                    let p = l.mnt.join(u.path.trim_start_matches('/'));
                    return inner.done(op, Ok(Some(p)));
                }
                std::thread::spawn(move || attempt(&inner, op, u, sftp_server, None, 0));
            }
            MountCmd::Reply { op, reply } => {
                let Some(w) = inner.st.lock().unwrap().waiting.remove(&op) else {
                    return;
                };
                match reply {
                    Reply::Password { password, .. } => {
                        let pw = password.0;
                        std::thread::spawn(move || {
                            attempt(&inner, op, w.uri, w.server, Some(pw), w.tries)
                        });
                    }
                    _ => inner.done(op, Err("cancelled".into())),
                }
            }
            MountCmd::Unmount { op, id } | MountCmd::Eject { op, id } => {
                std::thread::spawn(move || {
                    let r = disconnect(&inner, &id);
                    inner.done(op, r.map(|()| None));
                    inner.publish();
                });
            }
            MountCmd::Mount { op, .. } => inner.done(op, Err("not a device".into())),
            MountCmd::Refresh | MountCmd::Owners { .. } => {}
        }
    }
}

impl Drop for SudoMounts {
    /// The service stops: every root connection ends with it.
    fn drop(&mut self) {
        let ids: Vec<String> = self.inner.st.lock().unwrap().live.keys().cloned().collect();
        for id in ids {
            let _ = disconnect(&self.inner, &id);
        }
    }
}

/// The device id of a root connection (its server, root or not).
pub fn id_of(u: &Uri) -> String {
    format!("sudo:{}", u.server())
}

/// From the mount table, not a stat: a dead FUSE mount fails every stat.
fn is_mounted(mnt: &Path) -> bool {
    let Ok(t) = std::fs::read_to_string("/proc/self/mountinfo") else {
        return false;
    };
    let want = mnt.to_string_lossy();
    t.lines()
        .filter_map(|l| l.split(' ').nth(4))
        .any(|p| unescape(p) == want)
}

/// mountinfo's octal escapes (`\040` a space).
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\'
            && i + 3 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 4], 8)
        {
            out.push(v);
            i += 4;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn unmount(mnt: &Path) {
    for argv in [
        &["fusermount3", "-u"][..],
        &["fusermount", "-u"],
        &["umount"],
        // A dead link's mount that is still busy: detached now, gone later.
        &["fusermount3", "-u", "-z"],
        &["umount", "-l"],
    ] {
        if !is_mounted(mnt) {
            return;
        }
        let _ = Command::new(argv[0])
            .args(&argv[1..])
            .arg(mnt)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn disconnect(inner: &Inner, id: &str) -> Result<(), String> {
    let (mnt, transport) = {
        let mut st = inner.st.lock().unwrap();
        let Some(l) = st.live.get_mut(id) else {
            return Err("not connected".into());
        };
        l.leaving = true;
        (l.mnt.clone(), l.transport)
    };
    unmount(&mnt);
    let t = Instant::now();
    while inner.st.lock().unwrap().live.contains_key(id) && t.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50));
    }
    kill(transport);
    if is_mounted(&mnt) {
        return Err("still in use".into());
    }
    inner.st.lock().unwrap().live.remove(id);
    Ok(())
}

fn kill(pid: u32) {
    let _ = Command::new("kill")
        .arg(pid.to_string())
        .stderr(Stdio::null())
        .status();
}

/// One try: the transport with `password` (None: NOPASSWD first), sshfs on
/// its pipes; up, or why not.
fn attempt(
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

fn device(u: &Uri, mnt: &Path) -> Device {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_root_device() {
        let u = Uri::parse("sftp+sudo://admin@nas/volume1").unwrap();
        let d = device(&u, Path::new("/run/x/sftp+sudo:host=nas,user=admin"));
        assert!(d.root && d.network && d.can_unmount);
        assert_eq!(d.uri, "sftp+sudo://admin@nas/");
        assert_eq!(d.id, "sudo:sftp+sudo://admin@nas");
        let l = device(
            &Uri::parse("sudo:///etc").unwrap(),
            Path::new("/r/sudo:host=localhost"),
        );
        assert!(!l.network && l.kind == "root");
    }
}
