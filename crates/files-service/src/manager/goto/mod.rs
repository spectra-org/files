//! Going to a typed or pasted location: the path bar (`goto`, Ctrl+L)
//! and yazi's `cd --interactive` (`g <Space>`) take the same text
//! (`parse`): a folder opens, a file's folder opens with it hovered, a
//! server address connects as Connect to server does (or opens at once
//! while mounted). Tab asks here for the folders that complete it.

mod parse;

use std::path::{Path, PathBuf};

use spectra_files_core::model::Ask;
use spectra_files_core::uri::Uri;

use super::answer::Then;
use super::cmd::Cmd;
use super::{Manager, is_virtual};
use parse::Location;

impl Manager {
    /// `goto`: the path bar with this folder's location; `goto <text>`:
    /// there at once.
    pub(super) fn goto_cmd(&mut self, sid: &str, c: &Cmd) {
        if !c.args.is_empty() {
            let text = c.args.join(" ");
            if let Err(e) = self.go_to(sid, &text) {
                self.notice(sid, "error", e);
            }
            return;
        }
        let Some(t) = self.tab(sid) else { return };
        let cwd = t.cwd.clone();
        let value = if is_virtual(&cwd) {
            String::new()
        } else {
            self.location_of(&cwd)
                .map(|u| u.text())
                .unwrap_or_else(|| cwd.to_string_lossy().into_owned())
        };
        self.open_bar(sid, value, true);
    }

    /// The header's field (the window draws an input with origin `bar`
    /// there): `select`: all of it selected, so typing or a paste
    /// replaces it.
    pub(super) fn open_bar(&mut self, sid: &str, value: String, select: bool) {
        let id = self.ask_id();
        self.ask(sid, id, Then::Cd { bar: true }, |id| {
            let n = value.chars().count();
            let mut a = Ask::input(id, "Location:", value, n, "bar", false);
            if let Ask::Input {
                select: s,
                complete,
                ..
            } = &mut a
            {
                *s = select;
                *complete = "folders".into();
            }
            a
        });
    }

    /// An answer to the bar or the `cd` prompt; the bar opens again with
    /// the text when it leads nowhere.
    pub(super) fn cd_answer(&mut self, sid: &str, bar: bool, value: &str) {
        if let Err(e) = self.go_to(sid, value) {
            self.notice(sid, "error", e);
            if bar {
                self.open_bar(sid, value.trim_end().to_string(), false);
            }
        }
    }

    /// Goes where `text` says; Err: why not.
    pub(super) fn go_to(&mut self, sid: &str, text: &str) -> Result<(), String> {
        let Some(t) = self.tab(sid) else {
            return Ok(());
        };
        let cwd = t.cwd.clone();
        let home = self.home.clone();
        let base = if is_virtual(&cwd) { &home } else { &cwd };
        let p = match parse::parse(text, &home, base)? {
            Location::Empty => return Ok(()),
            Location::Path(p) => p,
            Location::Server(u) => match self.local_of(&u) {
                Some(p) => p,
                None => {
                    self.connect_value(sid, &u.text());
                    return Ok(());
                }
            },
        };
        if p == cwd {
            return Ok(());
        }
        match std::fs::metadata(&p) {
            Ok(m) if m.is_dir() => self.go(sid, &p, None),
            Ok(_) => self.reveal(sid, &p),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(format!("Not found: {}", parse::clean(text)));
            }
            Err(e) => return Err(format!("{}: {e}", parse::clean(text))),
        }
        Ok(())
    }

    /// Where a mounted server's location is on this computer (its GVfs
    /// or root FUSE folder); the longest mount that holds it.
    fn local_of(&self, u: &Uri) -> Option<PathBuf> {
        let want = u.normal();
        self.devices
            .iter()
            .filter_map(|d| {
                let root = d.path.as_ref()?;
                let du = Uri::parse(&d.uri)?.normal();
                let same = du.scheme == want.scheme
                    && du.host == want.host
                    && du.port == want.port
                    && (want.user.is_empty() || du.user == want.user);
                let rest = want.path.strip_prefix(&du.path)?;
                (same && (rest.is_empty() || rest.starts_with('/')))
                    .then(|| (du.path.len(), root.join(rest.trim_start_matches('/'))))
            })
            .max_by_key(|(n, _)| *n)
            .map(|(_, p)| p)
    }

    /// Tab in a path ask: the folders that complete `value`, sent back as
    /// the ask's items.
    pub fn complete(&mut self, id: u64, value: &str) {
        let Some((sid, Then::Cd { .. })) = self.pending.get(&id).cloned() else {
            return;
        };
        let Some(t) = self.tab(&sid) else { return };
        let home = self.home.clone();
        let base: PathBuf = if is_virtual(&t.cwd) {
            home.clone()
        } else {
            t.cwd.clone()
        };
        let items = parse::complete(value, &home, Path::new(&base), |u| self.local_of(u));
        self.out.ask_more.push((sid, id, items, true));
    }
}

#[cfg(test)]
mod tests;
