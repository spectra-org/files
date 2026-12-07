//! File operations, each run inside a task: copy, move, symlink, hardlink,
//! delete. They count progress into `Ctl` and stop between files (and
//! between 1 MiB chunks) once it is cancelled. Names follow yazi: a paste
//! onto an existing name gets `name_1.ext` unless forced.

mod copy;
mod names;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub use copy::{copy, move_to};
pub use names::{relative, unique, unique_as};

#[derive(Default, Debug)]
pub struct Ctl {
    pub cancel: AtomicBool,
    pub bytes: AtomicU64,
    pub files: AtomicU64,
    /// A process's output lines (a shell command's task).
    pub log: std::sync::Mutex<Vec<String>>,
    /// What it did, for the undo journal (`undo::Rec`).
    pub recs: std::sync::Mutex<Vec<crate::undo::Rec>>,
    /// Why it can't be undone (it replaced a file for good).
    pub lost: std::sync::Mutex<Option<String>>,
    /// A question the task waits on (an archive's password).
    pub prompt: std::sync::Mutex<Option<Prompt>>,
}

/// A running task's question for the window (yazi's `ya.input` inside a
/// plugin task): the service asks once, the answer comes back in `reply`.
#[derive(Debug, Default)]
pub struct Prompt {
    pub title: String,
    pub body: String,
    /// The service has asked the window.
    pub sent: bool,
    /// The answer; `Some(None)`: Esc.
    pub reply: Option<Option<crate::places::Secret>>,
}

impl Ctl {
    /// Asks the window (through the service) and waits for the answer;
    /// None on Esc or once the task is cancelled.
    pub fn ask(&self, title: &str, body: &str) -> Option<crate::places::Secret> {
        *self.prompt.lock().unwrap() = Some(Prompt {
            title: title.into(),
            body: body.into(),
            ..Default::default()
        });
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                *self.prompt.lock().unwrap() = None;
                return None;
            }
            {
                let mut p = self.prompt.lock().unwrap();
                if let Some(r) = p.as_mut().and_then(|p| p.reply.take()) {
                    *p = None;
                    return r;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// A step done, for the journal (one whose result can't be read is
    /// left out: its undo would not know what to check).
    pub fn record(&self, r: std::io::Result<crate::undo::Rec>) {
        if let Ok(r) = r {
            self.recs.lock().unwrap().push(r);
        }
    }

    pub fn cancelled(&self) -> std::io::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "cancelled",
            ))
        } else {
            Ok(())
        }
    }
}

/// Bytes and files under `paths` (links not followed).
pub fn measure(paths: &[PathBuf]) -> (u64, u64) {
    fn walk(p: &Path, acc: &mut (u64, u64)) {
        let Ok(m) = std::fs::symlink_metadata(p) else {
            return;
        };
        acc.1 += 1;
        if m.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    walk(&e.path(), acc);
                }
            }
        } else if m.is_file() {
            acc.0 += m.len();
        }
    }
    let mut acc = (0, 0);
    for p in paths {
        walk(p, &mut acc);
    }
    acc
}

/// Deletes `p` for good (a folder with everything in it).
pub fn remove(p: &Path, ctl: &Ctl) -> std::io::Result<()> {
    ctl.cancelled()?;
    let m = std::fs::symlink_metadata(p)?;
    if m.is_dir() {
        for e in std::fs::read_dir(p)? {
            remove(&e?.path(), ctl)?;
        }
        std::fs::remove_dir(p)?;
    } else {
        std::fs::remove_file(p)?;
        ctl.bytes.fetch_add(m.len(), Ordering::Relaxed);
    }
    ctl.files.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// A symlink at `dst` to `src`, absolute or relative to `dst`'s folder.
pub fn symlink(src: &Path, dst: &Path, rel: bool) -> std::io::Result<()> {
    let target = if rel {
        relative(dst.parent().unwrap_or(Path::new("/")), src)
    } else {
        src.to_path_buf()
    };
    std::os::unix::fs::symlink(target, dst)
}

#[cfg(test)]
mod tests;
