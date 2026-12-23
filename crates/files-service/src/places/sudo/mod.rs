//! Root connections: a `Mounts` adapter for `sftp+sudo://user@host/`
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

mod attempt;
pub mod cmd;

use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use spectra_files_core::uri::Uri;

use super::{Device, MountCmd, MountEvent, Mounts, PasswordAsk, Reply};
use attempt::attempt;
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

#[cfg(test)]
mod tests {
    use super::attempt::device;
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
