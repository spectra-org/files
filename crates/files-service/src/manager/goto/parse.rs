//! What a typed or pasted location names (the path bar, `g <Space>`):
//! a path (`~`, relative to the folder, a `file://` URL), or a server
//! address for Connect to server; quotes, blank space and later lines
//! as copied from a terminal or a browser are dropped. And Tab's folder
//! completions of the last part.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use spectra_files_core::uri::{self, Uri};

use crate::fs;

#[derive(Debug, PartialEq)]
pub enum Location {
    Empty,
    Path(PathBuf),
    Server(Uri),
}

/// The first non-blank line, without blank space and one pair of quotes.
pub fn clean(text: &str) -> &str {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    let s = line.unwrap_or("");
    for q in ['\'', '"'] {
        if s.len() >= 2 && s.starts_with(q) && s.ends_with(q) {
            return s[1..s.len() - 1].trim();
        }
    }
    s
}

pub fn parse(text: &str, home: &Path, cwd: &Path) -> Result<Location, String> {
    let s = clean(text);
    if s.is_empty() {
        return Ok(Location::Empty);
    }
    if let Some(rest) = s.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        if !rest.starts_with('/') {
            return Err(format!("Not a file on this computer: {s}"));
        }
        let p = PathBuf::from(OsString::from_vec(decode(rest)));
        return Ok(Location::Path(fs::normalize(&p)));
    }
    if let Some((scheme, _)) = s.split_once("://") {
        let known = uri::SCHEMES.contains(&scheme)
            || scheme == "sudo"
            || scheme
                .strip_suffix("+sudo")
                .is_some_and(|b| uri::SCHEMES.contains(&b));
        return match uri::from_input(s) {
            Some(u) if known => Ok(Location::Server(u)),
            _ => Err(format!("Not a folder or a server address: {s}")),
        };
    }
    Ok(Location::Path(fs::expand(s, home, cwd)))
}

/// `%XX` as bytes; anything else as it is.
fn decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// The most Tab offers.
const MAX: usize = 200;

/// Tab: the subfolders of the typed folder whose names start with the
/// last part (its own case first, else any case; hidden ones only for a
/// `.`), each as the whole text to put in the field. A server address
/// completes while it is mounted (`local` finds its folder).
pub fn complete(
    text: &str,
    home: &Path,
    cwd: &Path,
    local: impl Fn(&Uri) -> Option<PathBuf>,
) -> Vec<String> {
    let s = text.trim_start().trim_start_matches(['\'', '"']);
    let (head, part) = match s.rfind('/') {
        Some(i) => s.split_at(i + 1),
        None if s == "~" => return vec!["~/".into()],
        None => ("", s),
    };
    let dir = if head.contains("://") {
        match head.strip_prefix("file://") {
            Some(_) => match parse(head, home, cwd) {
                Ok(Location::Path(p)) => Some(p),
                _ => None,
            },
            None => uri::from_input(head).and_then(|u| local(&u)),
        }
    } else {
        Some(fs::expand(
            if head.is_empty() { "." } else { head },
            home,
            cwd,
        ))
    };
    let Some(Ok(rd)) = dir.map(std::fs::read_dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') || part.starts_with('.'))
        .collect();
    names.sort_by_key(|n| (n.to_lowercase(), n.clone()));
    let mut hits: Vec<&String> = names.iter().filter(|n| n.starts_with(part)).collect();
    if hits.is_empty() {
        let low = part.to_lowercase();
        hits = names
            .iter()
            .filter(|n| n.to_lowercase().starts_with(&low))
            .collect();
    }
    hits.into_iter()
        .take(MAX)
        .map(|n| format!("{head}{n}/"))
        .collect()
}
