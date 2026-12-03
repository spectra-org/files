//! yazi's `shell` (`;`, `:`): a command line run by the login shell in the
//! current folder, with yazi's `%s`-style parameters (`splat`). Options as
//! yazi 26.9.1's: a template (the first word, or everything after `--`
//! as written), `--interactive` (asks for it first: "Shell:", the template
//! in the field, `--cursor=N` where the caret starts, Up and Down recall
//! earlier ones), `--block` (in a terminal window, `[files] terminal`, as
//! `block` openers), `--orphan` (detached: not a task), `--cwd`. Without
//! `--block` or `--orphan` it is a task whose output the task list shows
//! (`w`, then Tab). (yazi dropped `--confirm` in 0.3: ignored, as yazi does
//! with any option it does not know.)

mod splat;

use std::path::PathBuf;

use spectra_files_core::model::Ask;

pub use splat::{Snap, TabSnap, quote, splat};

use super::cmd::{self, Cmd};
use super::{Manager, Then};
use crate::open::Spawn;
use crate::tasks::Job;

/// How many commands the prompt remembers.
const HISTORY: usize = 100;

/// A command waiting for its line (`--interactive`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub block: bool,
    pub orphan: bool,
    pub cwd: PathBuf,
    pub snap: Snap,
}

/// The options and the template: everything after a bare `--` is the
/// template as written (quotes and all), else the first word.
pub fn parse(line: &str) -> (Cmd, String) {
    let mut q: Option<char> = None;
    let mut start: Option<usize> = None;
    let mut esc = false;
    let bytes: Vec<(usize, char)> = line.char_indices().collect();
    for (k, &(i, c)) in bytes.iter().enumerate() {
        if esc {
            esc = false;
            continue;
        }
        match (q, c) {
            (Some(o), c) if c == o => q = None,
            (Some('"') | None, '\\') => esc = true,
            (Some(_), _) => {}
            (None, '\'' | '"') => {
                q = Some(c);
                start.get_or_insert(i);
            }
            (None, c) if c.is_whitespace() => {
                if let Some(s) = start.take()
                    && &line[s..i] == "--"
                {
                    return (cmd::parse(&line[..s]), line[i..].trim_start().to_string());
                }
            }
            (None, _) => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
        if k + 1 == bytes.len()
            && let Some(s) = start
            && q.is_none()
            && &line[s..] == "--"
        {
            return (cmd::parse(&line[..s]), String::new());
        }
    }
    let c = cmd::parse(line);
    let t = c.arg(0).unwrap_or("").to_string();
    (c, t)
}

impl Manager {
    pub(super) fn shell(&mut self, sid: &str, line: &str) {
        let (c, template) = parse(line);
        let home = self.home.clone();
        let Some(t) = self.tab_mut(sid) else { return };
        let here = t.cwd.clone();
        t.commit_visual();
        let cwd = c
            .opt("cwd")
            .map(|p| crate::fs::expand(p, &home, &here))
            .unwrap_or(here);
        if super::is_virtual(&cwd) {
            self.notice(sid, "warn", "Not a folder here: open one first");
            return;
        }
        let p = Pending {
            block: c.flag("block"),
            orphan: c.flag("orphan"),
            cwd,
            snap: self.snap(sid),
        };
        if !c.flag("interactive") {
            self.shell_run(sid, &template, &p);
            return;
        }
        let len = template.chars().count();
        let cursor = c
            .opt("cursor")
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| n <= len)
            .unwrap_or(len);
        let title = if p.block { "Shell (block):" } else { "Shell:" };
        let history = self.shell_history.clone();
        let hint = hint(&p.snap);
        let id = self.ask_id();
        self.ask(sid, id, Then::Shell(Box::new(p)), |id| {
            let mut a = Ask::input(id, title, template, cursor, "top", false);
            if let Ask::Input {
                history: h,
                hint_empty,
                hint_percent,
                ..
            } = &mut a
            {
                *h = history;
                *hint_empty = "Up: earlier commands".into();
                *hint_percent = hint;
            }
            a
        });
    }

    /// The prompt's line: remembered, then run.
    pub(super) fn shell_answered(&mut self, sid: &str, value: &str, p: &Pending) {
        let v = value.trim();
        if v.is_empty() {
            return;
        }
        self.shell_history.retain(|h| h != v);
        self.shell_history.push(v.to_string());
        let over = self.shell_history.len().saturating_sub(HISTORY);
        self.shell_history.drain(..over);
        self.out.history = true;
        self.shell_run(sid, v, p);
    }

    fn shell_run(&mut self, sid: &str, template: &str, p: &Pending) {
        if template.trim().is_empty() {
            return;
        }
        let line = splat(template, &p.snap);
        let mut argv = vec![self.login_shell.clone(), "-c".into(), line];
        let title: String = template.chars().take(80).collect();
        if p.orphan && !p.block {
            self.out.spawns.push(Spawn {
                argv,
                cwd: p.cwd.clone(),
                env: Vec::new(),
            });
            return;
        }
        if p.block {
            if self.cfg.terminal.is_empty() {
                self.notice(sid, "warn", "No terminal set ([files] terminal)");
                return;
            }
            let mut t = self.cfg.terminal.clone();
            t.append(&mut argv);
            argv = t;
        }
        self.out.jobs.push(Job::Process {
            spawn: Spawn {
                argv,
                cwd: p.cwd.clone(),
                env: Vec::new(),
            },
            capture: !p.block,
            kind: "shell",
            title,
            token: None,
        });
    }

    /// What `%s` and the rest may name: every tab's selection (else its
    /// hovered file) and the yanked files.
    pub(super) fn snap(&self, sid: &str) -> Snap {
        let Some(s) = self.sessions.get(sid) else {
            return Snap::default();
        };
        Snap {
            tab: s.tab + 1,
            tabs: s
                .tabs
                .iter()
                .map(|t| TabSnap {
                    selected: t.selected.iter().cloned().collect(),
                    hovered: t.hovered_path(),
                })
                .collect(),
            yanked: self
                .yank
                .as_ref()
                .map(|y| y.paths.clone())
                .unwrap_or_default(),
        }
    }
}

/// What `%h` and `%s` name now, for the prompt's line once a `%` is typed
/// ("%h → a.txt (hovered) · %s → 3 files").
fn hint(s: &Snap) -> String {
    let name = |p: &std::path::Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let Some(t) = s.tabs.get(s.tab.wrapping_sub(1)) else {
        return String::new();
    };
    let hovered = t
        .hovered
        .as_deref()
        .map(name)
        .unwrap_or_else(|| "nothing".into());
    let sel = match t.selected.len() {
        0 => format!("{hovered} (selection)"),
        1 => format!("{} (selection)", name(&t.selected[0])),
        n => format!("{n} files"),
    };
    format!("%h → {hovered} (hovered) · %s → {sel}")
}

/// The login shell (`$SHELL`), else `sh`.
pub fn login_shell() -> String {
    std::env::var("SHELL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "sh".into())
}

#[cfg(test)]
mod tests;
