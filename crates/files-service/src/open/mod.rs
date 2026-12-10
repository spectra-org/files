//! Opening files, yazi's model: the rules (`[open]`) give opener names by
//! mime type or file name, first match wins; an opener's `run` is a shell
//! line with `%s` (the files), `%s1` (the first), `%d` / `%d1` (their
//! folders), shell-quoted, run by `sh -c` in the current folder. `block`
//! openers (an editor) get a terminal window (`[files] terminal`). Every
//! start goes through the `Spawner` port: tests use `FakeSpawner` and never
//! open anything for real.

mod glob;
pub mod scope;
mod spawner;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use spectra_files_core::config::{OpenRule, Opener};

pub use glob::glob_match;
pub use spawner::{FakeSpawner, Lines, Spawn, Spawner, SystemSpawner};

/// A mime type as yazi's rules read it (its `mime-local` plugin): `x-`
/// dropped from the type and the subtype, `vnd.` from the subtype
/// (`application/x-7z-compressed` → `application/7z-compressed`).
pub fn yazi_mime(mime: &str) -> String {
    let Some((t, s)) = mime.split_once('/') else {
        return mime.to_string();
    };
    let t = t.strip_prefix("x-").unwrap_or(t);
    let s = s.strip_prefix("x-").unwrap_or(s);
    let s = s.strip_prefix("vnd.").unwrap_or(s);
    format!("{t}/{s}")
}

/// The opener names for one file, by the rules.
pub fn matching<'a>(rules: &'a [OpenRule], name: &str, mime: &str, dir: bool) -> &'a [String] {
    let mime = &yazi_mime(mime);
    for r in rules {
        let by_mime = r.mime.as_deref().is_some_and(|m| glob_match(m, mime));
        let by_name = r.url.as_deref().is_some_and(|u| {
            if let Some(d) = u.strip_suffix('/') {
                dir && glob_match(d, name)
            } else {
                glob_match(u, name)
            }
        });
        if by_mime || by_name {
            return &r.use_;
        }
    }
    &[]
}

/// The openers behind those names (missing names and other OSes skipped).
pub fn openers(all: &BTreeMap<String, Vec<Opener>>, names: &[String]) -> Vec<Opener> {
    names
        .iter()
        .filter_map(|n| all.get(n))
        .flatten()
        .filter(|o| {
            o.for_os
                .as_deref()
                .is_none_or(|f| matches!(f, "unix" | "linux"))
        })
        .cloned()
        .collect()
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The shell line with the files filled in.
pub fn expand(run: &str, files: &[PathBuf]) -> String {
    let q = |p: &Path| quote(&p.to_string_lossy());
    let dir = |p: &Path| p.parent().unwrap_or(Path::new("/")).to_path_buf();
    let all = files.iter().map(|p| q(p)).collect::<Vec<_>>().join(" ");
    let dirs = files
        .iter()
        .map(|p| q(&dir(p)))
        .collect::<Vec<_>>()
        .join(" ");
    let first = files.first().map(|p| q(p)).unwrap_or_default();
    let first_dir = files.first().map(|p| q(&dir(p))).unwrap_or_default();
    // One pass, so a file name with `%s` in it is never filled in again.
    let mut out = String::new();
    let mut it = run.chars().peekable();
    while let Some(c) = it.next() {
        let kind = match (c, it.peek()) {
            ('%', Some('s')) => 's',
            ('%', Some('d')) => 'd',
            _ => {
                out.push(c);
                continue;
            }
        };
        it.next();
        let one = it.next_if_eq(&'1').is_some();
        out.push_str(match (kind, one) {
            ('s', true) => &first,
            ('s', false) => &all,
            (_, true) => &first_dir,
            _ => &dirs,
        });
    }
    out
}

/// What to start for an opener on these files.
pub fn command(o: &Opener, files: &[PathBuf], cwd: &Path, terminal: &[String]) -> Spawn {
    let line = expand(&o.run, files);
    let mut argv: Vec<String> = Vec::new();
    if o.block {
        argv.extend(terminal.iter().cloned());
    }
    argv.extend(["sh".into(), "-c".into(), line]);
    Spawn {
        argv,
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
