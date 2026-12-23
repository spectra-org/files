//! The task queue (yazi's file workers, 3 by default): every file operation
//! is a task with progress and cancel, run on its own thread once a worker
//! is free. The service polls progress (`tick`) and hears the end through
//! `on_done`.

mod clip;
mod job;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use spectra_files_core::model::{TaskInfo, TaskState};

use crate::ops::Ctl;
use crate::roots::Roots;
use crate::trash::Trash;
pub use job::Job;

/// How many finished tasks stay listed.
const KEEP_DONE: usize = 20;

struct Entry {
    info: TaskInfo,
    ctl: Arc<Ctl>,
    job: Option<Job>,
    /// When it started running (how long it took, for `[notify]`).
    started: Option<std::time::Instant>,
    /// How the undo list names it (None: not undoable).
    label: Option<String>,
}

/// A task that ended: what the list shows, how long it ran, and what it
/// did for the undo journal.
pub struct Ended {
    pub info: TaskInfo,
    pub took: std::time::Duration,
    pub label: Option<String>,
    pub recs: Vec<crate::undo::Rec>,
    pub lost: Option<String>,
}

pub struct Tasks {
    next: u64,
    list: Vec<Entry>,
    workers: usize,
    trash: Arc<Option<Trash>>,
    /// Starts a process task's program (shell commands, editors).
    spawner: Option<Arc<dyn crate::open::Spawner>>,
    /// The system clipboard (a clipboard paste reads it).
    clipboard: Option<Arc<dyn crate::clipboard::Clipboard>>,
    /// Where jobs may write (live checks limit it).
    roots: Arc<Roots>,
    on_done: Arc<dyn Fn(u64, Result<(), String>) + Send + Sync>,
}

impl Tasks {
    pub fn new(
        workers: usize,
        trash: Option<Trash>,
        on_done: Arc<dyn Fn(u64, Result<(), String>) + Send + Sync>,
    ) -> Tasks {
        Tasks {
            next: 1,
            list: Vec::new(),
            workers: workers.max(1),
            trash: Arc::new(trash),
            spawner: None,
            clipboard: None,
            roots: Arc::new(Roots::all()),
            on_done,
        }
    }

    /// Where jobs may write.
    pub fn with_roots(mut self, r: Roots) -> Tasks {
        self.roots = Arc::new(r);
        self
    }

    /// What process tasks start their programs with.
    pub fn with_spawner(mut self, s: Arc<dyn crate::open::Spawner>) -> Tasks {
        self.spawner = Some(s);
        self
    }

    /// What clipboard pastes read.
    pub fn with_clipboard(mut self, c: Arc<dyn crate::clipboard::Clipboard>) -> Tasks {
        self.clipboard = Some(c);
        self
    }

    pub fn set_workers(&mut self, n: usize) {
        self.workers = n.max(1);
        self.start_waiting();
    }

    /// Queues a job; its id.
    pub fn push(&mut self, job: Job) -> u64 {
        let id = self.next;
        self.next += 1;
        let (bytes, files) = job.measure();
        let label = job.label();
        self.list.push(Entry {
            info: TaskInfo {
                id,
                kind: job.kind().into(),
                title: job.title(),
                state: TaskState::Waiting,
                total_bytes: bytes,
                total_files: files,
                ..Default::default()
            },
            ctl: Arc::new(Ctl::default()),
            job: Some(job),
            started: None,
            label,
        });
        self.start_waiting();
        id
    }

    fn start_waiting(&mut self) {
        let mut running = self
            .list
            .iter()
            .filter(|e| e.info.state == TaskState::Running)
            .count();
        for e in &mut self.list {
            if running >= self.workers {
                break;
            }
            if e.info.state != TaskState::Waiting {
                continue;
            }
            let Some(job) = e.job.take() else { continue };
            e.info.state = TaskState::Running;
            e.started = Some(std::time::Instant::now());
            running += 1;
            let (id, ctl, trash, done, spawner, clipboard, roots) = (
                e.info.id,
                e.ctl.clone(),
                self.trash.clone(),
                self.on_done.clone(),
                self.spawner.clone(),
                self.clipboard.clone(),
                self.roots.clone(),
            );
            std::thread::spawn(move || {
                let r = job.run(
                    &ctl,
                    trash.as_ref().as_ref(),
                    spawner.as_deref(),
                    clipboard.as_deref(),
                    &roots,
                );
                done(id, r);
            });
        }
    }

    /// A task ended (from `on_done`, on the service's side): its info now
    /// and how long it ran.
    pub fn finish(&mut self, id: u64, r: Result<(), String>) -> Option<Ended> {
        let mut ended = None;
        if let Some(e) = self.list.iter_mut().find(|e| e.info.id == id) {
            e.info.done_bytes = e.ctl.bytes.load(Ordering::Relaxed);
            e.info.done_files = e.ctl.files.load(Ordering::Relaxed);
            e.info.log = e.ctl.log.lock().unwrap().clone();
            e.info.state = match &r {
                Ok(()) => TaskState::Done,
                Err(_) if e.ctl.cancel.load(Ordering::Relaxed) => TaskState::Cancelled,
                Err(_) => TaskState::Failed,
            };
            if let Err(m) = r {
                e.info.log.push(m);
            }
            ended = Some(Ended {
                info: e.info.clone(),
                took: e.started.map(|s| s.elapsed()).unwrap_or_default(),
                label: e.label.clone(),
                recs: std::mem::take(&mut *e.ctl.recs.lock().unwrap()),
                lost: e.ctl.lost.lock().unwrap().take(),
            });
        }
        let done: Vec<u64> = self
            .list
            .iter()
            .filter(|e| !e.info.running())
            .map(|e| e.info.id)
            .collect();
        if done.len() > KEEP_DONE {
            let drop: Vec<u64> = done[..done.len() - KEEP_DONE].to_vec();
            self.list.retain(|e| !drop.contains(&e.info.id));
        }
        self.start_waiting();
        ended
    }

    /// Progress read from the running tasks; true when anything moved.
    pub fn tick(&mut self) -> bool {
        let mut moved = false;
        for e in &mut self.list {
            if e.info.state != TaskState::Running {
                continue;
            }
            let (b, f) = (
                e.ctl.bytes.load(Ordering::Relaxed),
                e.ctl.files.load(Ordering::Relaxed),
            );
            if (b, f) != (e.info.done_bytes, e.info.done_files) {
                e.info.done_bytes = b;
                e.info.done_files = f;
                moved = true;
            }
            let log = e.ctl.log.lock().unwrap();
            if log.len() != e.info.log.len() || log.last() != e.info.log.last() {
                e.info.log = log.clone();
                moved = true;
            }
        }
        moved
    }

    /// Questions running tasks wait on that the window was not asked yet
    /// (task id, title, body); each is handed out once.
    pub fn prompts(&mut self) -> Vec<(u64, String, String)> {
        let mut out = Vec::new();
        for e in &self.list {
            if e.info.state != TaskState::Running {
                continue;
            }
            if let Some(p) = e.ctl.prompt.lock().unwrap().as_mut()
                && !p.sent
            {
                p.sent = true;
                out.push((e.info.id, p.title.clone(), p.body.clone()));
            }
        }
        out
    }

    /// The answer to a task's question (None: Esc).
    pub fn reply(&mut self, id: u64, answer: Option<crate::places::Secret>) {
        if let Some(e) = self.list.iter().find(|e| e.info.id == id)
            && let Some(p) = e.ctl.prompt.lock().unwrap().as_mut()
        {
            p.reply = Some(answer);
        }
    }

    /// Cancels a waiting or running task.
    pub fn cancel(&mut self, id: u64) -> bool {
        let Some(e) = self.list.iter_mut().find(|e| e.info.id == id) else {
            return false;
        };
        match e.info.state {
            TaskState::Waiting => {
                // It ends as one that ran would: whoever waits for it hears.
                e.ctl.cancel.store(true, Ordering::Relaxed);
                e.info.state = TaskState::Cancelled;
                e.job = None;
                (self.on_done)(id, Err("cancelled".into()));
            }
            TaskState::Running => e.ctl.cancel.store(true, Ordering::Relaxed),
            _ => return false,
        }
        true
    }

    pub fn infos(&self) -> Vec<TaskInfo> {
        self.list.iter().map(|e| e.info.clone()).collect()
    }

    pub fn running(&self) -> usize {
        self.list.iter().filter(|e| e.info.running()).count()
    }
}

#[cfg(test)]
mod clip_tests;
#[cfg(test)]
mod tests;
