//! yazi's search and jumps as child processes: `s` (fd, by name), `S`
//! (ripgrep, by content), `z` (the files under a folder, fd's list for our
//! fuzzy list) and `Z` (zoxide's list). The argv follow yazi 26.9.1's
//! (`external/fd.rs`, `rg.rs`): hidden files as the tab shows them,
//! `.gitignore` respected. `run` reads their output on a thread; the
//! package puts fd, rg and zoxide on PATH.

pub mod run;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::fs::{self, Entry};

/// A search engine (yazi's `search --via`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    Fd,
    Rg,
}

impl Via {
    pub fn parse(s: &str) -> Option<Via> {
        match s {
            "fd" => Some(Via::Fd),
            "rg" => Some(Via::Rg),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Via::Fd => "fd",
            Via::Rg => "rg",
        }
    }
}

/// How a run's output is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parse {
    /// fd's `-0` paths: hits with their entry.
    Fd,
    /// rg's `path\0line:text` lines: hits with their first match.
    Rg,
    /// fd's `-0` paths as items (folders keep their `/`).
    Files,
    /// One item per line (zoxide's folders).
    Lines,
}

/// A process whose output streams into a search or a fuzzy list.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub id: u64,
    pub argv: Vec<String>,
    pub cwd: PathBuf,
    pub parse: Parse,
    /// Set on top of the service's (tests: a throwaway `_ZO_DATA_DIR`).
    pub env: Vec<(String, String)>,
}

/// One file found: its entry named by its path from the searched folder,
/// and rg's matching line (`12: text`).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub entry: Entry,
    pub line: Option<String>,
}

/// What a run produced since it was last asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Batch {
    pub hits: Vec<Hit>,
    pub items: Vec<String>,
    pub done: bool,
    /// Why it ended without results ("needs fd", a bad pattern).
    pub error: Option<String>,
}

fn hidden_flag(hidden: bool) -> String {
    if hidden { "--hidden" } else { "--no-hidden" }.into()
}

/// The search's argv: yazi's, with `-0` (fd) and the first matching line
/// per file (rg, which yazi lists by name only).
pub fn search_argv(via: Via, subject: &str, hidden: bool, args: &[String]) -> Vec<String> {
    let mut a: Vec<String> = match via {
        Via::Fd => ["fd", "--regex", "--color=never", "-0"]
            .map(String::from)
            .to_vec(),
        Via::Rg => [
            "rg",
            "--color=never",
            "--smart-case",
            "--max-count=1",
            "--line-number",
            "--no-heading",
            "--with-filename",
            "--null",
            "--max-columns=240",
            "--max-columns-preview",
        ]
        .map(String::from)
        .to_vec(),
    };
    a.push(hidden_flag(hidden));
    a.extend(args.iter().cloned());
    a.push("--".into());
    a.push(subject.into());
    if via == Via::Rg {
        a.push("./".into());
    }
    a
}

/// The most files `z` lists (a home folder can hold millions; the window
/// matches what it has in its own JS engine).
pub const FILES_MAX: usize = 100_000;

/// `z`: every file and folder under the folder (as fzf would walk it, but
/// with fd's ignore rules and the tab's hidden files; `.git` left out).
pub fn files_argv(hidden: bool) -> Vec<String> {
    let max = format!("--max-results={FILES_MAX}");
    let mut a: Vec<String> = [
        "fd",
        "--color=never",
        "-0",
        "--exclude",
        ".git",
        max.as_str(),
    ]
    .map(String::from)
    .to_vec();
    a.push(hidden_flag(hidden));
    a
}

/// `Z`: zoxide's folders, best first, without the one you are in (as
/// yazi's zoxide plugin).
pub fn zoxide_argv(cwd: &Path) -> Vec<String> {
    vec![
        "zoxide".into(),
        "query".into(),
        "--list".into(),
        "--exclude".into(),
        cwd.to_string_lossy().into_owned(),
    ]
}

/// `zoxide add <dir>` (entering a folder, `[zoxide] update_db`).
pub fn zoxide_add_argv(dir: &Path) -> Vec<String> {
    vec![
        "zoxide".into(),
        "add".into(),
        "--".into(),
        dir.to_string_lossy().into_owned(),
    ]
}

/// A path as fd prints it, relative: `./a/b/` → `a/b` and whether it is a
/// folder.
fn relative(raw: &str) -> Option<(&str, bool)> {
    let p = raw.strip_prefix("./").unwrap_or(raw);
    let dir = p.ends_with('/');
    let p = p.trim_end_matches('/');
    (!p.is_empty()).then_some((p, dir))
}

/// The entry of `rel` under `cwd`, named `rel`.
fn entry(cwd: &Path, rel: &str) -> Option<Entry> {
    let mut e = fs::stat(&cwd.join(rel)).ok()?;
    e.name = rel.to_string();
    Some(e)
}

/// One record of a run's output (without its separator).
pub fn parse(how: Parse, cwd: &Path, rec: &[u8], b: &mut Batch) {
    let s = String::from_utf8_lossy(rec);
    match how {
        Parse::Fd => {
            if let Some((rel, _)) = relative(&s)
                && let Some(entry) = entry(cwd, rel)
            {
                b.hits.push(Hit { entry, line: None });
            }
        }
        Parse::Rg => {
            let Some((path, rest)) = s.split_once('\0') else {
                return;
            };
            let Some((rel, _)) = relative(path) else {
                return;
            };
            let line = match rest.split_once(':') {
                Some((n, text)) => format!("{n}: {}", text.trim()),
                None => rest.trim().to_string(),
            };
            if let Some(entry) = entry(cwd, rel) {
                b.hits.push(Hit {
                    entry,
                    line: Some(line),
                });
            }
        }
        Parse::Files => {
            if let Some((rel, dir)) = relative(&s) {
                b.items.push(if dir {
                    format!("{rel}/")
                } else {
                    rel.to_string()
                });
            }
        }
        Parse::Lines => {
            let l = s.trim();
            if !l.is_empty() {
                b.items.push(l.to_string());
            }
        }
    }
}

/// The record separator: NUL for fd's `-0`, a newline otherwise.
pub fn separator(how: Parse) -> u8 {
    match how {
        Parse::Fd | Parse::Files => 0,
        Parse::Rg | Parse::Lines => b'\n',
    }
}
