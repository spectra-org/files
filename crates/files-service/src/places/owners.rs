//! Who owns a file on a server. GVfs' FUSE folder says the local user for
//! every file (gvfsd-fuse sets its own uid), and a server's ids mean
//! nothing in this computer's /etc/passwd. So: the ids or names a backend
//! has (GIO's `unix::uid` from sftp and nfs, `owner::user` from ftp and
//! afp; `Mounts`' `Owners`), and the server's own names for its ids from
//! one `ssh host getent passwd; getent group` per connection (`Lookup`).
//! WebDAV, smb and the rest have no owner: none is shown.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use spectra_files_core::uri::Uri;

/// What a backend says of one file's owner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owner {
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    /// A name the backend gives itself (ftp's listing, afp).
    pub user: String,
    pub group: String,
}

/// A server's user and group names by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    pub users: HashMap<u32, String>,
    pub groups: HashMap<u32, String>,
}

impl Names {
    pub fn user(&self, uid: u32) -> String {
        self.users
            .get(&uid)
            .cloned()
            .unwrap_or_else(|| uid.to_string())
    }

    pub fn group(&self, gid: u32) -> String {
        self.groups
            .get(&gid)
            .cloned()
            .unwrap_or_else(|| gid.to_string())
    }
}

/// What runs on the server: passwd, a `--` line, group (the files where
/// there is no getent). In `/bin/sh` (the login shell may be fish); no
/// single quotes in it.
pub const SCRIPT: &str = "getent passwd 2>/dev/null || cat /etc/passwd; echo --; \
                          getent group 2>/dev/null || cat /etc/group";

/// The lookup's argv: ssh as the root connections run it.
pub fn argv(u: &Uri) -> Vec<String> {
    let mut a = super::ssh::command(u);
    a.push(format!("/bin/sh -c '{SCRIPT}'"));
    a
}

/// `SCRIPT`'s output.
pub fn parse(text: &str) -> Names {
    let (passwd, group) = text
        .split_once("\n--\n")
        .or_else(|| text.strip_prefix("--\n").map(|g| ("", g)))
        .unwrap_or((text, ""));
    Names {
        users: crate::fs::parse_ids(passwd),
        groups: crate::fs::parse_ids(group),
    }
}

/// The port: a server's names (blocking; the service runs it on a thread).
pub trait Lookup: Send + Sync {
    fn names(&self, server: &Uri) -> Result<Names, String>;
}

/// Over `ssh` (no prompt: keys and the agent only).
pub struct SshLookup {
    /// The program (`ssh` on PATH; a test's fake).
    pub ssh: String,
    pub timeout: Duration,
}

impl Default for SshLookup {
    fn default() -> SshLookup {
        SshLookup {
            ssh: "ssh".into(),
            timeout: Duration::from_secs(20),
        }
    }
}

/// More than any passwd and group (a huge directory is cut, not read).
const MAX: u64 = 16 << 20;

impl Lookup for SshLookup {
    fn names(&self, server: &Uri) -> Result<Names, String> {
        let a = argv(server);
        let mut c = Command::new(&self.ssh)
            .args(&a[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{}: {e}", self.ssh))?;
        let out = c.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = out.take(MAX).read_to_string(&mut s);
            s
        });
        let start = Instant::now();
        let status = loop {
            if let Ok(Some(s)) = c.try_wait() {
                break Some(s);
            }
            if start.elapsed() > self.timeout {
                let _ = c.kill();
                let _ = c.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let text = reader.join().unwrap_or_default();
        match status {
            Some(s) if s.success() => Ok(parse(&text)),
            Some(s) => Err(format!("ssh ended with {s}")),
            None => Err("ssh took too long".into()),
        }
    }
}

/// Without ssh (tests, `PlacesIo::none`): every server's ids stay numbers.
pub struct NoLookup;

impl Lookup for NoLookup {
    fn names(&self, _: &Uri) -> Result<Names, String> {
        Err("no lookup".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUT: &str = "root:x:0:0::/root:/bin/sh\nsrvuser:x:1000:100::/home/s:/bin/sh\n\
                       --\nroot:x:0:\nsrvstaff:x:100:\n";

    #[test]
    fn passwd_then_group() {
        let n = parse(OUT);
        assert_eq!(
            (n.user(1000), n.group(100)),
            ("srvuser".into(), "srvstaff".into())
        );
        assert_eq!((n.user(4242), n.group(7)), ("4242".into(), "7".into()));
        let only_groups = parse("--\nwheel:x:10:\n");
        assert!(only_groups.users.is_empty());
        assert_eq!(only_groups.group(10), "wheel");
    }

    #[test]
    fn ssh_as_the_root_connections_run_it() {
        let u = Uri::parse("sftp://me@nas:2222/srv").unwrap();
        let a = argv(&u);
        assert_eq!(a[..a.len() - 1], crate::places::ssh::command(&u)[..]);
        assert!(a.contains(&"BatchMode=yes".to_string()));
        let cmd = a.last().unwrap();
        assert!(cmd.starts_with("/bin/sh -c '") && cmd.ends_with('\''));
        assert!(!SCRIPT.contains('\''), "fish-safe");
    }

    fn fake_ssh(dir: &std::path::Path, body: &str) -> String {
        let p = dir.join("ssh");
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn a_fake_ssh() {
        let t = tempfile::tempdir().unwrap();
        let u = Uri::parse("sftp://me@nas/").unwrap();
        let ok = SshLookup {
            ssh: fake_ssh(t.path(), &format!("printf '{}'", OUT.replace('\n', "\\n"))),
            ..Default::default()
        };
        assert_eq!(ok.names(&u).unwrap().user(1000), "srvuser");
        let t2 = tempfile::tempdir().unwrap();
        let fails = SshLookup {
            ssh: fake_ssh(t2.path(), "echo 'Permission denied' >&2; exit 255"),
            ..Default::default()
        };
        assert!(fails.names(&u).is_err());
        let t3 = tempfile::tempdir().unwrap();
        let slow = SshLookup {
            ssh: fake_ssh(t3.path(), "exec sleep 30"),
            timeout: Duration::from_millis(200),
        };
        let start = Instant::now();
        assert!(slow.names(&u).is_err());
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
