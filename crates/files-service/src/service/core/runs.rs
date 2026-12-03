//! Searches and fuzzy lists running (`search::run`): started and stopped as
//! the manager says, their output drained into it after every input, so a
//! big result streams in batches (the run pokes the loop with `In::Wake`).

use std::collections::HashMap;

use spectra_files_core::protocol::ServerMsg;
use spectra_rt::sync::mpsc::UnboundedSender;

use super::{Core, In};
use crate::search::run::{self, Handle};

#[derive(Default)]
pub struct Runs {
    map: HashMap<u64, Handle>,
}

impl Runs {
    pub fn start(&mut self, r: crate::search::Run, tx: UnboundedSender<In>) {
        let id = r.id;
        let h = run::start(r, move || {
            let _ = tx.send(In::Wake);
        });
        self.map.insert(id, h);
    }

    pub fn stop(&mut self, id: u64) {
        if let Some(h) = self.map.remove(&id) {
            h.stop();
        }
    }
}

impl Core {
    /// What the runs found goes to the manager.
    pub(super) fn drain_runs(&mut self) {
        let mut done = Vec::new();
        for (id, h) in &self.runs.map {
            if let Some(b) = h.take() {
                if b.done {
                    done.push(*id);
                }
                self.m.found(*id, b);
            }
        }
        for id in done {
            self.runs.map.remove(&id);
        }
    }

    /// The manager's starts, stops, fuzzy items and `zoxide add`s.
    pub(super) fn runs_out(
        &mut self,
        start: Vec<crate::search::Run>,
        stop: Vec<u64>,
        more: Vec<(String, u64, Vec<String>, bool)>,
        zoxide: Vec<std::path::PathBuf>,
    ) {
        for id in stop {
            self.runs.stop(id);
        }
        for r in start {
            match &self.io.tx {
                Some(tx) => self.runs.start(r, tx.clone()),
                None => eprintln!("files: no loop to run {}", r.argv[0]),
            }
        }
        for (sid, id, items, done) in more {
            let m = ServerMsg::AskMore { id, items, done };
            for c in self.of(&sid) {
                self.send(c, &m);
            }
        }
        for dir in zoxide {
            let s = crate::open::Spawn {
                argv: crate::search::zoxide_add_argv(&dir),
                cwd: dir,
                env: Vec::new(),
            };
            if let Err(e) = self.spawner.spawn(&s) {
                eprintln!("files: could not start zoxide: {e}");
            }
        }
    }
}
