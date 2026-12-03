//! yazi's search folder and jumps. `s`/`S` (`plugin fd`/`plugin rg`, or
//! `search --via=…` and `search_do`) ask for a pattern, then the tab shows
//! what fd or rg finds under its folder, streamed in as it comes, each row
//! named by its path from there: every key works on them; `h` or Esc
//! (`escape --search`, Ctrl+s) go back to the folder. `Z` (`plugin zoxide`)
//! and `z` (`plugin fzf`) open a fuzzy list (zoxide's folders, the files
//! under the folder) the window filters; the choice is entered or revealed.
//! Entering a folder feeds zoxide (`[zoxide] update_db`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_files_core::model::{Ask, SearchInfo};

use super::cmd::{Cmd, words};
use super::{Manager, Then};
use crate::fs::Entry;
use crate::search::{self, Batch, Parse, Run, Via};

/// A tab's search: what was asked and what came so far.
#[derive(Clone, Debug)]
pub struct Search {
    pub id: u64,
    pub via: Via,
    pub subject: String,
    pub args: Vec<String>,
    pub hits: Vec<Arc<Entry>>,
    /// rg's first matching line by hit name.
    pub lines: HashMap<String, String>,
    /// The folder's hovered name before, hovered again after.
    pub before: Option<String>,
    pub running: bool,
    pub error: String,
}

impl Search {
    pub fn info(&self) -> SearchInfo {
        SearchInfo {
            via: self.via.as_str().into(),
            subject: self.subject.clone(),
            running: self.running,
            error: self.error.clone(),
        }
    }
}

/// Who a run's output is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Owner {
    /// The tab whose search has this run's id.
    Search { sid: String },
    /// A fuzzy list's ask.
    /// A fuzzy list's ask; `dir` is where its run lists from.
    List { sid: String, ask: u64, dir: PathBuf },
}

impl Manager {
    pub(super) fn search_cmd(&mut self, sid: &str, name: &str, c: &Cmd) {
        let in_places = self
            .tab(sid)
            .is_some_and(|t| super::places::is_places(&t.cwd) || super::trash::is_trash(&t.cwd));
        let via = match (name, c.arg(0)) {
            ("plugin", Some("zoxide")) => return self.jump(sid, false),
            ("plugin", Some("fzf")) if !in_places => return self.jump(sid, true),
            ("plugin", Some(p)) => Via::parse(p),
            _ => c.opt("via").map_or(Some(Via::Fd), Via::parse),
        };
        let Some(via) = via else {
            let what = c.arg(0).or(c.opt("via")).unwrap_or("");
            return self.notice(sid, "warn", format!("{name} {what}: not supported"));
        };
        if in_places {
            return self.notice(sid, "warn", "No files to search here: open a folder first");
        }
        let args = c.opt("args").map(words).unwrap_or_default();
        if name == "search_do" {
            let subject = c.args.join(" ");
            return self.search_start(sid, via, &subject, args);
        }
        let id = self.ask_id();
        self.ask(sid, id, Then::Search { via, args }, |id| {
            Ask::input(
                id,
                &format!("Search via {}:", via.as_str()),
                String::new(),
                0,
                "top",
                false,
            )
        });
    }

    fn next_run(&mut self) -> u64 {
        self.next_run += 1;
        self.next_run
    }

    /// Starts a search in the current tab (one before it stops).
    pub(super) fn search_start(&mut self, sid: &str, via: Via, subject: &str, args: Vec<String>) {
        let Some(dir) = self.tab(sid).map(|t| t.cwd.clone()) else {
            return;
        };
        if !self.may_walk(sid, &dir) {
            return;
        }
        let id = self.next_run();
        let Some(t) = self.tab_mut(sid) else { return };
        let hidden = t.show_hidden;
        let cwd = t.cwd.clone();
        let before = match &t.search {
            Some(s) => s.before.clone(),
            None => t.hovered().map(|e| e.name.clone()),
        };
        t.search = Some(Search {
            id,
            via,
            subject: subject.to_string(),
            args: args.clone(),
            hits: Vec::new(),
            lines: HashMap::new(),
            before,
            running: true,
            error: String::new(),
        });
        t.visual = None;
        t.filter.clear();
        t.cursor = 0;
        t.offset = 0;
        t.items.clear();
        t.rev += 1;
        self.runs.insert(id, Owner::Search { sid: sid.into() });
        self.out.runs.push(Run {
            id,
            argv: self.walk_argv(search::search_argv(via, subject, hidden, &args)),
            cwd,
            parse: if via == Via::Fd { Parse::Fd } else { Parse::Rg },
            env: Vec::new(),
        });
        self.refresh_session(sid);
    }

    /// The same search again (hidden files shown or not now).
    pub(super) fn search_again(&mut self, sid: &str) {
        if let Some(s) = self.tab(sid).and_then(|t| t.search.clone()) {
            self.search_start(sid, s.via, &s.subject, s.args);
        }
    }

    /// Back to the folder (`h`, Esc, Ctrl+s); its run stops.
    pub(super) fn search_exit(&mut self, sid: &str) {
        let Some(t) = self.tab_mut(sid) else { return };
        let Some(s) = t.search.take() else {
            return;
        };
        if let Some(n) = s.before {
            t.hovered_in.insert(t.cwd.clone(), n);
        }
        t.visual = None;
        t.items.clear();
        t.rev += 1;
        self.refresh_session(sid);
    }

    /// `Z` (zoxide's folders) or `z` (`fzf`: the files under the folder).
    fn jump(&mut self, sid: &str, fzf: bool) {
        let Some(t) = self.tab(sid) else { return };
        let cwd = t.cwd.clone();
        let hidden = t.show_hidden;
        let run_cwd = if super::places::is_places(&cwd) || super::trash::is_trash(&cwd) {
            self.home.clone()
        } else {
            cwd.clone()
        };
        if fzf && !self.may_walk(sid, &run_cwd) {
            return;
        }
        let ask = self.ask_id();
        let id = self.next_run();
        let (argv, parse, title) = if fzf {
            (
                self.walk_argv(search::files_argv(hidden)),
                Parse::Files,
                "Jump to a file or folder",
            )
        } else {
            (search::zoxide_argv(&cwd), Parse::Lines, "Jump with zoxide")
        };
        self.runs.insert(
            id,
            Owner::List {
                sid: sid.into(),
                ask,
                dir: run_cwd.clone(),
            },
        );
        self.out.runs.push(Run {
            id,
            argv,
            cwd: run_cwd,
            parse,
            env: Vec::new(),
        });
        let base = fzf.then(|| cwd.clone());
        self.ask(sid, ask, Then::Jump { base: base.clone() }, |id| {
            Ask::Fuzzy {
                id,
                title: title.into(),
                items: Vec::new(),
                done: false,
                base: base
                    .map(|b| b.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                max: if fzf { search::FILES_MAX } else { 0 },
            }
        });
    }

    /// The fuzzy list's choice: `Z` enters the folder; `z` enters a folder
    /// or reveals a file (yazi's fzf plugin).
    pub(super) fn jump_to(&mut self, sid: &str, base: Option<PathBuf>, value: &str) {
        if value.is_empty() {
            return;
        }
        match base {
            None => self.cd(sid, Path::new(value)),
            Some(b) => {
                let p = b.join(value.trim_end_matches('/'));
                if p.is_dir() {
                    self.cd(sid, &p);
                } else {
                    self.reveal(sid, &p);
                }
            }
        }
    }

    /// What a run found since the last time.
    pub fn found(&mut self, id: u64, b: Batch) {
        let Some(owner) = self.runs.get(&id).cloned() else {
            return;
        };
        if b.done {
            self.runs.remove(&id);
        }
        match owner {
            Owner::List { sid, ask, dir } => {
                let mut items = b.items;
                // zoxide names any folder; fd only what is under `dir`.
                items.retain(|i| self.roots.allows(&dir.join(i.trim_end_matches('/'))));
                if !items.is_empty() || b.done {
                    self.out.ask_more.push((sid.clone(), ask, items, b.done));
                }
                if let Some(e) = b.error {
                    self.notice(&sid, "error", e);
                }
            }
            Owner::Search { sid } => {
                let Some(s) = self.sessions.get_mut(&sid) else {
                    return;
                };
                let current = s.tabs[s.tab].search.as_ref().is_some_and(|x| x.id == id);
                let roots = &self.roots;
                let Some((cwd, search)) = s.tabs.iter_mut().find_map(|t| {
                    let cwd = t.cwd.clone();
                    t.search.as_mut().filter(|x| x.id == id).map(|s| (cwd, s))
                }) else {
                    return;
                };
                for h in b.hits {
                    if !roots.allows(&cwd.join(&h.entry.name)) {
                        continue;
                    }
                    if let Some(l) = h.line {
                        search.lines.insert(h.entry.name.clone(), l);
                    }
                    search.hits.push(Arc::new(h.entry));
                }
                if b.done {
                    search.running = false;
                    search.error = b.error.unwrap_or_default();
                }
                if current {
                    self.refresh_session(&sid);
                }
            }
        }
    }

    /// Runs nobody waits for any more (the tab left its search, the list
    /// was answered) stop.
    pub(super) fn sweep_runs(&mut self) {
        let dead: Vec<u64> = self
            .runs
            .iter()
            .filter(|(id, o)| match o {
                Owner::Search { sid } => !self.sessions.get(sid).is_some_and(|s| {
                    s.tabs
                        .iter()
                        .any(|t| t.search.as_ref().is_some_and(|x| x.id == **id))
                }),
                Owner::List { ask, .. } => !self.pending.contains_key(ask),
            })
            .map(|(id, _)| *id)
            .collect();
        for id in dead {
            self.runs.remove(&id);
            self.out.stop_runs.push(id);
        }
    }

    /// A folder changed: hits under it that are gone leave the search.
    pub(super) fn search_changed(&mut self, dir: &Path) {
        let ids: Vec<String> = self.sessions.keys().cloned().collect();
        for sid in ids {
            let t = self.sessions.get_mut(&sid).unwrap().tab_mut();
            let cwd = t.cwd.clone();
            let Some(s) = t.search.as_mut().filter(|_| dir.starts_with(&cwd)) else {
                continue;
            };
            let before = s.hits.len();
            s.hits.retain(|e| {
                let p = cwd.join(&e.name);
                !p.starts_with(dir) || p.symlink_metadata().is_ok()
            });
            if s.hits.len() != before {
                self.refresh_session(&sid);
            }
        }
    }

    /// After a command: a folder entered goes to zoxide.
    pub(super) fn entered(&mut self, sid: &str, before: Option<PathBuf>) {
        let Some(now) = self.tab(sid).map(|t| t.cwd.clone()) else {
            return;
        };
        if !self.cfg.zoxide.update_db
            || before.as_ref() == Some(&now)
            || super::places::is_places(&now)
            || super::trash::is_trash(&now)
            || self.remote_root(&now).is_some()
            || !now.is_dir()
            || !self.roots.allows(&now)
        {
            return;
        }
        self.out.zoxide.push(now);
    }

    /// fd and rg walk only from a folder within the roots (live checks).
    fn may_walk(&mut self, sid: &str, dir: &Path) -> bool {
        if self.roots.guard("search in", dir).is_ok() {
            return true;
        }
        self.notice(sid, "error", "Outside the folders this check may touch");
        false
    }

    /// Limited, fd and rg stay on the file system they start on: a host
    /// mount below a root is not walked either.
    fn walk_argv(&self, mut argv: Vec<String>) -> Vec<String> {
        if self.roots.limited().is_some() && !argv.is_empty() {
            argv.insert(1, "--one-file-system".into());
        }
        argv
    }
}
