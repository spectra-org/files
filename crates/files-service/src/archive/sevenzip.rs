//! 7-Zip (`7zz`, else `7z`, as yazi's `archive.spawn_7z`): extracting into
//! a folder and telling a tar. A password goes to 7-Zip's own prompt on
//! its stdin, never on the command line (where `ps` shows it); without one
//! `-p` (empty) keeps it from asking, and an encrypted archive fails with
//! "Wrong password", as yazi tells them apart.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::ops::Ctl;
use crate::places::Secret;

/// How an extraction ended.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Done,
    /// Encrypted, and the password (none) was wrong.
    Encrypted,
    Failed(String),
}

/// yazi's `archive.is_encrypted`: 7-Zip says so on stderr (a zip's files,
/// or a 7z whose names are encrypted too).
pub fn is_encrypted(stderr: &str) -> bool {
    stderr.contains(" Wrong password")
}

/// The percentages `-bsp1` writes (between backspaces); the last one.
pub fn last_percent(out: &str) -> Option<u64> {
    out.split(|c: char| c == '\u{8}' || c.is_whitespace())
        .filter_map(|w| w.strip_suffix('%')?.parse::<u64>().ok())
        .next_back()
}

fn spawn(args: &[&std::ffi::OsStr], stdin: bool) -> std::io::Result<Child> {
    let mut last = None;
    for bin in ["7zz", "7z"] {
        let r = Command::new(bin)
            .args(args)
            .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn();
        match r {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => last = Some(e),
            r => return r,
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no 7-Zip")))
}

/// Reads a pipe to its end (its first 64 KiB kept), each piece to `each`.
fn drain(p: Option<impl Read>, each: impl Fn(&str)) -> String {
    let mut all = String::new();
    let Some(mut p) = p else { return all };
    let mut buf = [0u8; 4096];
    while let Ok(n) = p.read(&mut buf) {
        if n == 0 {
            break;
        }
        let s = String::from_utf8_lossy(&buf[..n]);
        each(&s);
        if all.len() < 64 << 10 {
            all.push_str(&s);
        }
    }
    all
}

/// `archive` into the folder `out` (made already); progress into `ctl`'s
/// bytes as a share of `total`; cancelling stops 7-Zip's process group.
pub fn extract(
    archive: &Path,
    out: &Path,
    password: Option<&Secret>,
    ctl: &Ctl,
    total: u64,
) -> Outcome {
    let o = format!("-o{}", out.display());
    let mut args: Vec<&std::ffi::OsStr> = ["x", "-aou", "-sccUTF-8", "-bso0", "-bsp1"]
        .iter()
        .map(|s| s.as_ref())
        .collect();
    if password.is_none() {
        args.push("-p".as_ref());
    }
    args.extend([o.as_ref(), "--".as_ref(), archive.as_os_str()]);
    let mut child = match spawn(&args, password.is_some()) {
        Ok(c) => c,
        Err(e) => return Outcome::Failed(format!("can't start 7-Zip (7zz): {e}")),
    };
    if let (Some(pw), Some(mut sin)) = (password, child.stdin.take()) {
        // 7-Zip reads one line: the password, then nothing more.
        let _ = sin.write_all(pw.0.as_bytes());
        let _ = sin.write_all(b"\n");
    }
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let pgid = child.id() as i32;
    let (status, stderr, killed) = std::thread::scope(|s| {
        s.spawn(|| {
            drain(stdout, |out| {
                if let Some(p) = last_percent(out) {
                    let done = total.saturating_mul(p.min(100)) / 100;
                    ctl.bytes.store(done, Ordering::Relaxed);
                }
            })
        });
        let errors = s.spawn(|| drain(stderr, |_| {}));
        let mut killed = false;
        let status = loop {
            if !killed && ctl.cancel.load(Ordering::Relaxed) {
                // SAFETY: a signal to the group this child leads.
                unsafe { libc::kill(-pgid, libc::SIGTERM) };
                killed = true;
            }
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => std::thread::sleep(Duration::from_millis(30)),
                Err(_) => break None,
            }
        };
        (status, errors.join().unwrap_or_default(), killed)
    });
    if killed {
        return Outcome::Failed("cancelled".into());
    }
    match status.and_then(|s| s.code()) {
        Some(0) => {
            ctl.bytes.store(total, Ordering::Relaxed);
            Outcome::Done
        }
        Some(2) if is_encrypted(&stderr) => Outcome::Encrypted,
        code => Outcome::Failed(format!(
            "7-Zip ended with {}: {}",
            code.map_or("a signal".into(), |c| format!("code {c}")),
            stderr
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        )),
    }
}

/// The archive's type as 7-Zip names it (`tar`, `gzip`, `zip`, …).
pub fn kind(path: &Path) -> Option<String> {
    let args: Vec<&std::ffi::OsStr> = ["l", "-slt", "-sccUTF-8", "-p", "--"]
        .iter()
        .map(|s| s.as_ref())
        .chain([path.as_os_str()])
        .collect();
    let out = spawn(&args, false).ok()?.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    // The archive's own block follows the first `--` line.
    text.lines()
        .skip_while(|l| *l != "--")
        .find_map(|l| l.strip_prefix("Type = "))
        .map(str::to_string)
}
