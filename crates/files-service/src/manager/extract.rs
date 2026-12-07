//! "Extract here" (yazi's `extract` plugin, its opener `ya pub extract
//! --list %s`): one task per archive, into the archive's folder; the only
//! archive may ask its password, which the window is asked for the task
//! that waits on it; the first one's result is hovered once it is done
//! (yazi's `track`) while that folder is still shown.

use std::path::PathBuf;

use spectra_files_core::model::Ask;

use super::{Manager, Then};
use crate::places::Secret;
use crate::tasks::Job;
use crate::undo::Rec;

/// An extraction running, by its token.
#[derive(Clone, Debug)]
pub struct Extracting {
    pub sid: String,
    /// Hover the result (the first archive).
    pub track: bool,
    /// Its password ask, while open.
    pub ask: Option<u64>,
}

impl Manager {
    pub(super) fn extract_start(&mut self, sid: &str, paths: &[PathBuf]) {
        let noisy = paths.len() == 1;
        for (i, p) in paths.iter().enumerate() {
            let Some(to) = p.parent() else { continue };
            let token = self.ask_id();
            self.extracts.insert(
                token,
                Extracting {
                    sid: sid.into(),
                    track: i == 0,
                    ask: None,
                },
            );
            self.out.jobs.push(Job::Extract {
                archive: p.clone(),
                to: to.to_path_buf(),
                noisy,
                token,
            });
        }
    }

    /// A running task asks (an archive's password): the window of the
    /// session that started it is asked; without one the task hears Esc.
    pub fn task_prompt(&mut self, token: Option<u64>, task: u64, title: &str, body: &str) {
        let waiting = token.and_then(|t| Some((t, self.extracts.get(&t)?.sid.clone())));
        let Some((token, sid)) = waiting.filter(|(_, s)| self.sessions.contains_key(s)) else {
            self.out.replies.push((task, None));
            return;
        };
        let id = self.ask_id();
        if let Some(e) = self.extracts.get_mut(&token) {
            e.ask = Some(id);
        }
        self.ask(&sid, id, Then::TaskPassword { task, token }, |id| {
            let mut a = Ask::input(id, title, String::new(), 0, "top", false);
            if let Ask::Input {
                body: b, secret, ..
            } = &mut a
            {
                *b = body.into();
                *secret = true;
            }
            a
        });
    }

    /// The password typed (or Esc) for the task that waits on it.
    pub(super) fn task_password(&mut self, task: u64, token: u64, value: Option<&str>) {
        if let Some(e) = self.extracts.get_mut(&token) {
            e.ask = None;
        }
        self.out
            .replies
            .push((task, value.map(|v| Secret(v.to_string()))));
    }

    /// An extraction ended: its open ask goes away, its result is hovered.
    pub(super) fn extract_ended(&mut self, token: u64, recs: &[Rec], ok: bool) {
        let Some(e) = self.extracts.remove(&token) else {
            return;
        };
        if let Some(id) = e.ask
            && self.pending.remove(&id).is_some()
        {
            self.out.ask_done.push((e.sid.clone(), id));
        }
        let made = recs.iter().rev().find_map(Rec::made_path);
        if let Some(path) = made.filter(|_| ok && e.track)
            && self.sessions.contains_key(&e.sid)
        {
            let path = path.to_path_buf();
            self.hover(&e.sid, &path);
            self.out.dirty.insert(e.sid);
        }
    }
}
