//! Desktop notifications from what the manager and the tasks saw: `[notify]`
//! per kind; a finished task only when it ran `task_secs` and the window is
//! hidden or not focused (or `tasks_focused`), a failure only when the
//! window is not focused (it shows the error itself); names left out while
//! a screen is shared.

use std::time::Duration;

use spectra_files_core::model::{TaskInfo, TaskState};

use super::Core;
use crate::notify::{self, Note, NoteKind};

impl Core {
    pub(super) fn task_note(&mut self, info: &TaskInfo, took: Duration) {
        let cfg = &self.m.cfg.notify;
        let note = match info.state {
            TaskState::Done => {
                let long = took >= Duration::from_secs(u64::from(cfg.task_secs));
                if !long || (self.window_focused() && !cfg.tasks_focused) {
                    return;
                }
                Note {
                    kind: NoteKind::TaskDone,
                    name: info.title.clone(),
                    detail: info.kind.clone(),
                }
            }
            TaskState::Failed => Note {
                kind: NoteKind::Failed,
                name: info.title.clone(),
                detail: info.log.last().cloned().unwrap_or_default(),
            },
            _ => return,
        };
        self.send_notes(vec![note]);
    }

    pub(super) fn window_focused(&self) -> bool {
        !self.focused.is_empty()
    }

    pub(super) fn send_notes(&mut self, notes: Vec<Note>) {
        let Some(n) = self.notifier.clone() else {
            return;
        };
        for note in notes {
            if !notify::allowed(&note, &self.m.cfg.notify) {
                continue;
            }
            if note.kind == NoteKind::Failed && self.window_focused() {
                continue;
            }
            n.notify(notify::text(&note, self.m.sharing));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::notify::FakeNotifier;

    fn core(notes: &FakeNotifier, dir: &tempfile::TempDir) -> Core {
        let t = dir.path().to_path_buf();
        let (tx, _rx) = spectra_rt::sync::mpsc::unbounded_channel();
        let mut c = Core::new(
            crate::manager::Manager::new(Default::default(), t.clone()),
            crate::tasks::Tasks::new(1, None, Arc::new(|_, _| {})),
            Arc::new(crate::open::FakeSpawner::default()),
            Box::new(crate::watch::NoWatch),
            crate::service::previews::Previews::new(t.join("files-notes-test"), tx),
        );
        c.notifier = Some(Arc::new(notes.clone()));
        c
    }

    fn task(state: TaskState) -> TaskInfo {
        TaskInfo {
            id: 1,
            kind: "copy".into(),
            title: "Copy a.mkv → ~/Videos".into(),
            state,
            log: vec!["disk full".into()],
            ..Default::default()
        }
    }

    #[test]
    fn long_tasks_when_not_looking() {
        let n = FakeNotifier::default();
        let d = tempfile::tempdir().unwrap();
        let mut c = core(&n, &d);
        c.task_note(&task(TaskState::Done), Duration::from_secs(1));
        assert!(n.sent.lock().unwrap().is_empty(), "short");
        c.focused.insert(7);
        c.task_note(&task(TaskState::Done), Duration::from_secs(9));
        c.task_note(&task(TaskState::Failed), Duration::from_secs(9));
        assert!(n.sent.lock().unwrap().is_empty(), "the window is focused");
        c.focused.clear();
        c.task_note(&task(TaskState::Done), Duration::from_secs(9));
        c.task_note(&task(TaskState::Failed), Duration::from_secs(0));
        c.task_note(&task(TaskState::Cancelled), Duration::from_secs(9));
        let s: Vec<String> = n
            .sent
            .lock()
            .unwrap()
            .iter()
            .map(|x| x.summary.clone())
            .collect();
        assert_eq!(s, ["Copy finished", "Copy a.mkv → ~/Videos failed"]);
        c.m.cfg.notify.tasks = false;
        c.task_note(&task(TaskState::Done), Duration::from_secs(9));
        assert_eq!(n.sent.lock().unwrap().len(), 2, "[notify] tasks = false");
    }
}
