//! Adapter: a search or list as a child process, read on its own thread.
//! What it finds piles up in its `Pending` until the service drains it
//! (`take`); the thread pokes the service at most every `POKE` so a big
//! result streams in batches without flooding its loop. Stopping kills the
//! process (dropping the handle too).

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{Batch, Parse, Run, parse, separator};

const POKE: Duration = Duration::from_millis(80);

pub struct Handle {
    child: Arc<Mutex<Option<Child>>>,
    pending: Arc<Mutex<Batch>>,
}

impl Handle {
    /// What came since the last call (`done` once it ended).
    pub fn take(&self) -> Option<Batch> {
        let mut p = self.pending.lock().unwrap();
        if p.hits.is_empty() && p.items.is_empty() && !p.done && p.error.is_none() {
            return None;
        }
        Some(std::mem::take(&mut *p))
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts `run`; `poke` is called (from its thread) when there is
/// something to take.
pub fn start(run: Run, poke: impl Fn() + Send + 'static) -> Handle {
    let pending = Arc::new(Mutex::new(Batch::default()));
    let child = Arc::new(Mutex::new(None));
    let h = Handle {
        child: child.clone(),
        pending: pending.clone(),
    };
    let program = run.argv.first().cloned().unwrap_or_default();
    let spawned = Command::new(&program)
        .args(&run.argv[1..])
        .current_dir(&run.cwd)
        .envs(run.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut c = match spawned {
        Ok(c) => c,
        Err(e) => {
            let mut p = pending.lock().unwrap();
            p.done = true;
            p.error = Some(if e.kind() == std::io::ErrorKind::NotFound {
                format!("needs {program}")
            } else {
                format!("{program}: {e}")
            });
            drop(p);
            poke();
            return h;
        }
    };
    let out = c.stdout.take();
    let err = c.stderr.take();
    *child.lock().unwrap() = Some(c);
    // Its complaints, read so a full pipe never stalls it; the first kept.
    let first_err = Arc::new(Mutex::new(String::new()));
    let fe = first_err.clone();
    let err_thread = std::thread::spawn(move || {
        let Some(e) = err else { return };
        for l in BufReader::new(e).lines().map_while(Result::ok) {
            let mut f = fe.lock().unwrap();
            if f.is_empty() {
                *f = l;
            }
        }
    });
    std::thread::spawn(move || {
        let sep = separator(run.parse);
        let mut last = Instant::now() - POKE;
        let mut found = false;
        if let Some(o) = out {
            let mut r = BufReader::new(o);
            let mut rec = Vec::new();
            loop {
                rec.clear();
                match r.read_until(sep, &mut rec) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
                if rec.last() == Some(&sep) {
                    rec.pop();
                }
                let mut p = pending.lock().unwrap();
                let before = p.hits.len() + p.items.len();
                parse(run.parse, &run.cwd, &rec, &mut p);
                found |= p.hits.len() + p.items.len() > before;
                drop(p);
                if last.elapsed() >= POKE {
                    last = Instant::now();
                    poke();
                }
            }
        }
        let status = child.lock().unwrap().take().map(|mut c| c.wait());
        let _ = err_thread.join();
        let mut p = pending.lock().unwrap();
        p.done = true;
        // Killed (`stop`): no status. rg says 1 for "nothing found".
        let failed = match status {
            Some(Ok(s)) => !s.success() && !(run.parse == Parse::Rg && s.code() == Some(1)),
            _ => false,
        };
        if failed && !found {
            let e = first_err.lock().unwrap().clone();
            p.error = Some(if e.is_empty() {
                format!("{} failed", run.argv[0])
            } else {
                e
            });
        }
        drop(p);
        poke();
    });
    h
}

/// Everything a run prints, read to its end (tests and the CLI).
pub fn collect(run: Run) -> Batch {
    let (tx, rx) = std::sync::mpsc::channel();
    let h = start(run, move || {
        let _ = tx.send(());
    });
    let mut all = Batch::default();
    loop {
        let _ = rx.recv_timeout(Duration::from_millis(200));
        if let Some(b) = h.take() {
            all.hits.extend(b.hits);
            all.items.extend(b.items);
            all.error = all.error.or(b.error);
            if b.done {
                all.done = true;
                return all;
            }
        }
    }
}
