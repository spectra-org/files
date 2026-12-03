//! What a root connection runs (pure, tested): the transport (`ssh … sh -c`
//! on the server, or `sh -c` here), the script that finds `sftp-server`
//! and starts it with sudo, sshfs on the other end, and what a failure's
//! stderr means.
//!
//! The script reads one line first: empty (try `sudo -n`: NOPASSWD rules),
//! or the password, which `sudo -S -v` checks from its own pipe (so a wrong
//! one never eats the SFTP stream); `sudo -n` then runs sftp-server on the
//! ticket. Both sudos are children of the same shell, so a ticket bound to
//! the parent process (sudo's default without a tty) is found; the script
//! never `exec`s its last command for the same reason. No single quotes or
//! double backslashes in it: the login shell on the server may be fish.

use std::path::{Path, PathBuf};

use spectra_files_core::uri::Uri;

/// Where sftp-server usually is (Debian/Ubuntu, Fedora/RHEL/SUSE, Arch,
/// Alpine/BSD/NAS builds, Homebrew, NixOS), after `command -v`.
pub const SFTP_SERVERS: &[&str] = &[
    "/usr/lib/openssh/sftp-server",
    "/usr/libexec/openssh/sftp-server",
    "/usr/lib/ssh/sftp-server",
    "/usr/libexec/sftp-server",
    "/usr/lib/sftp-server",
    "/usr/libexec/ssh/sftp-server",
    "/usr/local/libexec/sftp-server",
    "/usr/local/lib/ssh/sftp-server",
    "/opt/homebrew/libexec/sftp-server",
    "/run/current-system/sw/libexec/sftp-server",
];

/// The script; `$1` is the configured sftp-server ("" to look for it).
pub fn script() -> String {
    let list = SFTP_SERVERS.join(" ");
    [
        "IFS= read -r p",
        "s=$1",
        "[ -n \"$s\" ] || s=$(command -v sftp-server 2>/dev/null)",
        &format!(
            "if [ -z \"$s\" ]; then for f in {list}; do if [ -x \"$f\" ]; then s=$f; break; fi; done; fi"
        ),
        // sshd's own `Subsystem sftp /path` (not internal-sftp).
        "if [ -z \"$s\" ]; then for c in /etc/ssh/sshd_config /etc/sshd_config; do \
         [ -r \"$c\" ] || continue; \
         while read -r k n v rest; do case $k in [Ss]ubsystem) if [ \"$n\" = sftp ]; then case $v in /*) s=$v ;; esac; fi ;; esac; done < \"$c\"; \
         [ -n \"$s\" ] && break; done; fi",
        "if [ -z \"$s\" ]; then echo \"files-root: no sftp-server\" >&2; exit 97; fi",
        "if [ -n \"$p\" ]; then printf \"%s\\n\" \"$p\" | sudo -S -p \"\" -v 2>/dev/null || { echo \"files-root: wrong password\" >&2; exit 98; }; fi",
        "p=",
        "sudo -n \"$s\"",
        "r=$?",
        "exit $r",
    ]
    .join("; ")
}

/// The transport's argv: `ssh` (`places::ssh::command`) or `sh` here.
pub fn transport(u: &Uri, sftp_server: &str) -> Vec<String> {
    let s = script();
    if u.is_local_sudo() {
        let server = if sftp_server.is_empty() {
            local_sftp_server()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            sftp_server.to_string()
        };
        return vec![
            "/bin/sh".into(),
            "-c".into(),
            s,
            "files-root".into(),
            server,
        ];
    }
    let mut a = crate::places::ssh::command(u);
    // One string for the remote login shell: the script in single quotes
    // (it has none), the path too (the config refuses quotes in it).
    a.push(format!("/bin/sh -c '{s}' files-root '{sftp_server}'"));
    a
}

/// sshfs on the transport's stdin/stdout (`passive`), the server's `/` at
/// `mnt`, in the foreground (Files keeps the process).
pub fn sshfs(mnt: &Path) -> Vec<String> {
    vec![
        "sshfs".into(),
        "-f".into(),
        "-o".into(),
        // idmap=none: the server's own ids (its names: `places::owners`).
        "passive,dir_cache=yes,idmap=none".into(),
        "root:/".into(),
        mnt.to_string_lossy().into_owned(),
    ]
}

/// This computer's sftp-server: `SPECTRA_FILES_SFTP_SERVER` (the package
/// sets it), beside `ssh` on PATH, or a usual place.
pub fn local_sftp_server() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("SPECTRA_FILES_SFTP_SERVER").filter(|v| !v.is_empty()) {
        return Some(p.into());
    }
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        let s = d.join("../libexec/sftp-server");
        if d.join("ssh").exists() && s.exists() {
            return Some(s);
        }
    }
    SFTP_SERVERS.iter().map(PathBuf::from).find(|p| p.exists())
}

/// The connection's folder name, as GVfs names its mounts.
pub fn mount_name(u: &Uri) -> String {
    if u.is_local_sudo() {
        return "sudo:host=localhost".into();
    }
    let esc = |s: &str| {
        s.replace('%', "%25")
            .replace('/', "%2F")
            .replace(',', "%2C")
    };
    let mut n = format!("{}:host={}", u.scheme, esc(&u.host));
    if let Some(p) = u.port {
        n.push_str(&format!(",port={p}"));
    }
    if !u.user.is_empty() {
        n.push_str(&format!(",user={}", esc(&u.user)));
    }
    n
}

/// Why an attempt ended, from the transport's stderr.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// sudo wants a password (none was given).
    NeedPassword,
    WrongPassword,
    NoSftpServer,
    /// Anything else, one line for the notice.
    Other(String),
}

pub fn classify(stderr: &str, had_password: bool) -> Failure {
    if stderr.contains("files-root: wrong password") {
        return Failure::WrongPassword;
    }
    if stderr.contains("files-root: no sftp-server") {
        return Failure::NoSftpServer;
    }
    if !had_password
        && (stderr.contains("password is required") || stderr.contains("a terminal is required"))
    {
        return Failure::NeedPassword;
    }
    let line = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("Warning: Permanently added"))
        .find(|l| !l.contains("remote host has disconnected") && !l.starts_with("read:"))
        .unwrap_or("the connection ended")
        .to_string();
    let hint = if line.contains("Permission denied (publickey")
        || line.contains("Host key verification failed")
    {
        " (as root Files uses your ssh keys or agent and known_hosts: connect once without root, or ssh there once)"
    } else if line.contains("requiretty") || line.contains("a terminal is required") {
        " (sudo on the server wants a tty: allow it without one for sftp-server)"
    } else {
        ""
    };
    Failure::Other(format!("{line}{hint}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_argv_and_script() {
        let u = Uri::parse("sftp+sudo://admin@nas:2222/volume1").unwrap();
        let a = transport(&u, "/usr/syno/bin/sftp-server");
        assert_eq!(&a[..4], ["ssh", "-T", "-x", "-a"]);
        assert!(a.windows(2).any(|w| w == ["-p", "2222"]));
        assert!(a.windows(2).any(|w| w == ["-l", "admin"]));
        assert!(a.contains(&"BatchMode=yes".to_string()));
        let host = a.iter().position(|x| x == "--").unwrap() + 1;
        assert_eq!(a[host], "nas");
        let cmd = a.last().unwrap();
        assert!(cmd.ends_with("files-root '/usr/syno/bin/sftp-server'"));
        let s = script();
        // fish reads only \' and \\ as escapes in single quotes.
        assert!(!s.contains('\'') && !s.contains("\\\\"), "fish-safe: {s}");
        assert!(s.contains("sudo -S -p \"\" -v") && s.contains("sudo -n \"$s\""));
        assert!(
            !s.contains("exec "),
            "both sudos stay children of the shell"
        );
    }

    #[test]
    fn local_is_sh_with_the_path() {
        let u = Uri::parse("sudo:///etc").unwrap();
        let a = transport(&u, "/x/sftp-server");
        assert_eq!(&a[..2], ["/bin/sh", "-c"]);
        assert_eq!(a.last().unwrap(), "/x/sftp-server");
        assert_eq!(mount_name(&u), "sudo:host=localhost");
    }

    #[test]
    fn names_like_gvfs() {
        let u = Uri::parse("sftp+sudo://ad,min@nas:2222/").unwrap();
        assert_eq!(mount_name(&u), "sftp+sudo:host=nas,port=2222,user=ad%2Cmin");
    }

    #[test]
    fn failures() {
        assert_eq!(
            classify("sudo: a password is required\n", false),
            Failure::NeedPassword
        );
        assert_eq!(
            classify("files-root: wrong password\n", true),
            Failure::WrongPassword
        );
        assert_eq!(
            classify("files-root: no sftp-server", false),
            Failure::NoSftpServer
        );
        let Failure::Other(m) = classify(
            "Permission denied (publickey).\nremote host has disconnected\n",
            false,
        ) else {
            panic!()
        };
        assert!(m.starts_with("Permission denied (publickey).") && m.contains("ssh keys"));
    }

    /// The script itself, run by sh with a fake sudo: NOPASSWD, a needed
    /// password, a wrong and a right one; sftp-server found by the
    /// config's path. Proves the ticket survives between the two sudos.
    #[test]
    fn the_script_with_a_fake_sudo() {
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let st = t.path().display();
        let sudo = format!(
            "#!/bin/sh\nmode=$(cat {st}/mode); ticket={st}/ticket-$PPID\n\
             case \"$1\" in\n\
             -S) IFS= read -r g; if [ \"$mode\" = nopasswd ] || [ \"$g\" = right ]; then : >\"$ticket\"; exit 0; fi; exit 1 ;;\n\
             -n) shift; if [ \"$mode\" = nopasswd ] || [ -e \"$ticket\" ]; then exec \"$@\"; fi; echo 'sudo: a password is required' >&2; exit 1 ;;\n\
             esac\nexit 1\n"
        );
        std::fs::write(bin.join("sudo"), sudo).unwrap();
        let server = t.path().join("sftp-server");
        std::fs::write(&server, "#!/bin/sh\necho served; cat\n").unwrap();
        for f in [bin.join("sudo"), server.clone()] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let run = |mode: &str, line: &str| {
            std::fs::write(t.path().join("mode"), mode).unwrap();
            let u = Uri::parse("sudo:///").unwrap();
            let a = transport(&u, &server.to_string_lossy());
            let path = format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            );
            let mut c = std::process::Command::new(&a[0]);
            c.args(&a[1..])
                .env("PATH", path)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            let mut ch = c.spawn().unwrap();
            {
                use std::io::Write;
                let mut i = ch.stdin.take().unwrap();
                writeln!(i, "{line}").unwrap();
                write!(i, "SFTP-BYTES").unwrap();
            }
            let o = ch.wait_with_output().unwrap();
            (
                String::from_utf8_lossy(&o.stdout).into_owned(),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            )
        };
        let (out, _) = run("nopasswd", "");
        assert_eq!(
            out, "served\nSFTP-BYTES",
            "the stream after the line reaches sftp-server whole"
        );
        let (out, err) = run("password", "");
        assert!(
            out.is_empty() && classify(&err, false) == Failure::NeedPassword,
            "{err}"
        );
        let (_, err) = run("password", "wrong");
        assert_eq!(classify(&err, true), Failure::WrongPassword);
        let (out, _) = run("password", "right");
        assert_eq!(out, "served\nSFTP-BYTES");
    }
}
