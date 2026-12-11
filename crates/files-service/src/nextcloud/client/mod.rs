//! The official Nextcloud desktop client as Files sees it (179): the second
//! adapter of the sync port, used while Spectra's own service does not
//! answer. Its socket (`link`) speaks the line protocol of the client's
//! Dolphin and Nautilus plugins (`wire`); this keeps what it said: the
//! synced roots (`REGISTER_PATH`), the statuses of the rows on screen, and
//! its menu for the hovered rows. Actions are the client's: Files only
//! sends the item's command, the client opens its own dialogs.

pub mod link;
pub mod wire;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use spectra_files_core::model::NcItem;
use wire::{Line, Status};

/// What the link says to the core.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Up,
    Line(String),
    Down,
}

/// Statuses asked per folder at most (a huge folder shows the first ones).
const MAX_ASK: usize = 5000;

#[derive(Default)]
pub struct Client {
    /// The client's socket answers.
    pub up: bool,
    /// Its version (`VERSION:` answer).
    pub version: String,
    /// The synced folders' roots.
    pub roots: Vec<PathBuf>,
    /// Statuses by full path (only of folders followed and the roots).
    states: HashMap<PathBuf, (Status, bool)>,
    /// The folders whose entries were asked.
    followed: HashSet<PathBuf>,
    /// The menus that came, by path; and the ones asked, in order.
    menus: HashMap<PathBuf, Vec<NcItem>>,
    asked: VecDeque<PathBuf>,
    building: Option<Vec<NcItem>>,
    /// Lines for the link, sent after every input.
    pub outbox: Vec<String>,
    /// Bumped whenever a row's state or a menu may have changed.
    pub rev: u64,
}

impl Client {
    /// The synced folder `path` is in (the deepest root).
    pub fn root_of(&self, path: &Path) -> Option<&Path> {
        if !self.up {
            return None;
        }
        self.roots
            .iter()
            .filter(|r| path.starts_with(r))
            .max_by_key(|r| r.as_os_str().len())
            .map(PathBuf::as_path)
    }

    fn row(&self, path: &Path) -> Option<(String, bool)> {
        let (s, shared) = self.states.get(path)?;
        Some((s.row()?.into(), *shared))
    }

    /// A row's state (`None`: outside every root, or not answered yet).
    pub fn state_of(&self, dir: &Path, name: &str) -> Option<(String, bool)> {
        let p = dir.join(name);
        self.root_of(&p)?;
        self.row(&p)
    }

    /// A root's own state (its row in its parent, a place).
    pub fn root_state(&self, path: &Path) -> Option<&'static str> {
        if !self.up || !self.roots.iter().any(|r| r == path) {
            return None;
        }
        self.states.get(path).and_then(|(s, _)| s.row())
    }

    fn ask(&mut self, verb: &str, path: &Path) {
        if let Some(l) = wire::command(verb, path) {
            self.outbox.push(l);
        }
    }

    /// The folders on screen with their entries' names: each one inside a
    /// root has its entries' statuses asked once (the client then pushes
    /// their changes).
    pub fn follow(&mut self, dirs: &[(PathBuf, Vec<String>)]) {
        if !self.up {
            return;
        }
        let want: Vec<&(PathBuf, Vec<String>)> = dirs
            .iter()
            .filter(|(d, _)| self.root_of(d).is_some())
            .collect();
        let keep: HashSet<PathBuf> = want.iter().map(|(d, _)| d.clone()).collect();
        for (d, names) in want {
            if self.followed.contains(d) {
                continue;
            }
            for n in names.iter().take(MAX_ASK) {
                self.ask("RETRIEVE_FILE_STATUS", &d.join(n));
            }
        }
        if keep != self.followed {
            let roots = self.roots.clone();
            self.states.retain(|p, _| {
                roots.iter().any(|r| r == p) || p.parent().is_some_and(|d| keep.contains(d))
            });
            self.followed = keep;
        }
    }

    /// The menus wanted now (the hovered rows inside a root): asked once
    /// each, the rest dropped.
    pub fn want_menus(&mut self, paths: &[PathBuf]) {
        if !self.up {
            return;
        }
        self.menus.retain(|p, _| paths.contains(p));
        for p in paths {
            if self.root_of(p).is_some()
                && !self.menus.contains_key(p)
                && !self.asked.contains(p)
                && let Some(l) = wire::command("GET_MENU_ITEMS", p)
            {
                self.outbox.push(l);
                self.asked.push_back(p.clone());
            }
        }
    }

    /// The client's menu for `path` (`None`: not come yet).
    pub fn menu(&self, path: &Path) -> Option<&[NcItem]> {
        self.menus.get(path).map(Vec::as_slice)
    }

    /// Runs a menu item: its command back to the client, the menu asked
    /// again (it may change, a lock for one).
    pub fn run(&mut self, command: &str, path: &Path) -> bool {
        if self.root_of(path).is_none() {
            return false;
        }
        let Some(l) = wire::command(command, path) else {
            return false;
        };
        self.outbox.push(l);
        self.menus.remove(path);
        true
    }

    pub fn event(&mut self, ev: Event) {
        match ev {
            Event::Up => {
                *self = Client {
                    up: true,
                    rev: self.rev + 1,
                    ..Default::default()
                };
                self.outbox.push("VERSION:\n".into());
            }
            Event::Down => {
                *self = Client {
                    rev: self.rev + 1,
                    ..Default::default()
                };
            }
            Event::Line(l) => self.line(wire::parse(&l)),
        }
    }

    fn line(&mut self, l: Line) {
        match l {
            Line::Version(v) => self.version = v,
            Line::Register(root) => {
                if !self.roots.contains(&root) {
                    self.ask("RETRIEVE_FOLDER_STATUS", &root);
                    self.roots.push(root);
                    // Folders on screen in it are asked again.
                    self.followed.clear();
                    self.rev += 1;
                }
            }
            Line::Unregister(root) => {
                self.roots.retain(|r| r != &root);
                self.states.retain(|p, _| !p.starts_with(&root));
                self.followed.retain(|d| !d.starts_with(&root));
                self.menus.retain(|p, _| !p.starts_with(&root));
                self.rev += 1;
            }
            Line::UpdateView(root) => {
                self.followed.retain(|d| !d.starts_with(&root));
                if self.roots.contains(&root) {
                    self.ask("RETRIEVE_FOLDER_STATUS", &root);
                }
                self.menus.retain(|p, _| !p.starts_with(&root));
                self.rev += 1;
            }
            Line::Status {
                status,
                shared,
                path,
            } => {
                if status == Status::Nop {
                    self.states.remove(&path);
                } else {
                    self.states.insert(path, (status, shared));
                }
                self.rev += 1;
            }
            Line::MenuBegin => self.building = Some(Vec::new()),
            Line::MenuItem {
                command,
                disabled,
                text,
            } => {
                if let Some(b) = &mut self.building {
                    b.push(NcItem {
                        command,
                        text,
                        disabled,
                    });
                }
            }
            Line::MenuEnd => {
                let items = self.building.take().unwrap_or_default();
                if let Some(p) = self.asked.pop_front() {
                    self.menus.insert(p, items);
                    self.rev += 1;
                }
            }
            Line::Other => {}
        }
    }
}

#[cfg(test)]
mod tests;
