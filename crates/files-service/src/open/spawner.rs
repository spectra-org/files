//! The port every process start goes through (openers, shell commands, the
//! editor of a bulk rename, the picker window). What the user opened
//! (`open`) runs in its own systemd scope (`scope.rs`); helpers the service
//! waits on or kills (tasks, the picker window, zoxide) stay in its cgroup.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::ops::Ctl;

#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub argv: Vec<String>,
    pub cwd: PathBuf,
    /// Set on top of ours.
    pub env: Vec<(String, String)>,
}

/// A started process's output lines (stdout and stderr as they come).
pub type Lines<'a> = &'a mut dyn FnMut(String);

pub trait Spawner: Send + Sync {
    /// Starts it detached (its own session; output dropped).
    fn spawn(&self, s: &Spawn) -> std::io::Result<()>;

    /// Starts a program for the user (an opener, a terminal, an orphan
    /// shell command) in its own scope named after `scope::app_name`, so a
    /// restart of the service does not kill it; does not wait.
    fn open(&self, s: &Spawn) -> std::io::Result<()>;

    /// Runs it to its end (a task's thread): its output to `out` (None:
    /// dropped), the whole process group stopped once `ctl` is cancelled.
    /// The exit code (-1: killed by a signal).
    fn run(&self, s: &Spawn, ctl: &Ctl, out: Option<Lines>) -> std::io::Result<i32>;
}

/// The real one.
pub struct SystemSpawner;

pub(super) fn command(s: &Spawn) -> std::io::Result<std::process::Command> {
    use std::os::unix::process::CommandExt;
    let (bin, args) = s
        .argv
        .split_first()
        .ok_or_else(|| std::io::Error::other("empty command"))?;
    let mut c = std::process::Command::new(bin);
    c.args(args)
        .current_dir(&s.cwd)
        .envs(s.env.iter().map(|(k, v)| (k, v)))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0);
    Ok(c)
}

impl Spawner for SystemSpawner {
    fn spawn(&self, s: &Spawn) -> std::io::Result<()> {
        let mut child = command(s)?.spawn()?;
        // Reaped on its own thread, so no zombie stays.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    fn open(&self, s: &Spawn) -> std::io::Result<()> {
        if s.argv.is_empty() {
            return Err(std::io::Error::other("empty command"));
        }
        let s = s.clone();
        let name = super::scope::app_name(&s.argv);
        // Waits on its own thread (systemd-run, then the program), so no
        // zombie stays.
        std::thread::spawn(move || {
            if let Err(e) = super::scope::run(&s, &name) {
                eprintln!("files: could not start {name}: {e}");
            }
        });
        Ok(())
    }

    fn run(&self, s: &Spawn, ctl: &Ctl, mut out: Option<Lines>) -> std::io::Result<i32> {
        use std::os::unix::process::ExitStatusExt;
        let mut c = command(s)?;
        if out.is_some() {
            c.stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
        }
        let mut child = c.spawn()?;
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let pipes: Vec<Box<dyn std::io::Read + Send>> = [
            child
                .stdout
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
            child
                .stderr
                .take()
                .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        ]
        .into_iter()
        .flatten()
        .collect();
        for p in pipes {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for l in std::io::BufReader::new(p).lines() {
                    let Ok(l) = l else { break };
                    if tx.send(l).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let pgid = child.id() as i32;
        let mut killed = false;
        let status = loop {
            if let Ok(l) = rx.recv_timeout(Duration::from_millis(50))
                && let Some(o) = out.as_mut()
            {
                o(l);
            }
            if !killed && ctl.cancel.load(Ordering::Relaxed) {
                // SAFETY: a signal to the group this child leads.
                unsafe { libc::kill(-pgid, libc::SIGTERM) };
                killed = true;
            }
            if let Some(st) = child.try_wait()? {
                break st;
            }
        };
        // What is still in the pipes (a child left behind may keep them
        // open: given a moment, not waited for).
        while let Ok(l) = rx.recv_timeout(Duration::from_millis(200)) {
            if let Some(o) = out.as_mut() {
                o(l);
            }
        }
        Ok(status.code().unwrap_or(-status.signal().unwrap_or(1)))
    }
}

/// Records what would start; nothing runs. `run` gives `output` and
/// `code`, after `on_run` (a test's stand-in for the program: an editor
/// writing its file).
#[derive(Clone, Default)]
pub struct FakeSpawner {
    pub started: Arc<Mutex<Vec<Spawn>>>,
    /// The scope names of what went through `open` (also in `started`).
    pub opened: Arc<Mutex<Vec<String>>>,
    pub output: Vec<String>,
    pub code: i32,
    #[allow(clippy::type_complexity)]
    pub on_run: Option<Arc<dyn Fn(&Spawn) + Send + Sync>>,
}

impl FakeSpawner {
    pub fn taken(&self) -> Vec<Spawn> {
        std::mem::take(&mut *self.started.lock().unwrap())
    }
}

impl Spawner for FakeSpawner {
    fn spawn(&self, s: &Spawn) -> std::io::Result<()> {
        self.started.lock().unwrap().push(s.clone());
        Ok(())
    }

    fn open(&self, s: &Spawn) -> std::io::Result<()> {
        self.opened
            .lock()
            .unwrap()
            .push(super::scope::app_name(&s.argv));
        self.spawn(s)
    }

    fn run(&self, s: &Spawn, _: &Ctl, out: Option<Lines>) -> std::io::Result<i32> {
        self.started.lock().unwrap().push(s.clone());
        if let Some(f) = &self.on_run {
            f(s);
        }
        if let Some(o) = out {
            for l in &self.output {
                o(l.clone());
            }
        }
        Ok(self.code)
    }
}
