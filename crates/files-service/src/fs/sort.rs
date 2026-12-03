//! yazi's sort methods: by name (alphabetical or natural), times, size,
//! extension, random; folders first; case-insensitive unless `sensitive`.

use std::cmp::Ordering;
use std::sync::Arc;

use spectra_files_core::config::SortBy;

use super::Entry;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SortOpts {
    pub by: SortBy,
    pub reverse: bool,
    pub dir_first: bool,
    pub sensitive: bool,
}

fn name_cmp(a: &str, b: &str, sensitive: bool) -> Ordering {
    if sensitive {
        a.cmp(b)
    } else {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    }
}

/// Digits compare as numbers: `img2` before `img10`.
pub fn natural_cmp(a: &str, b: &str, sensitive: bool) -> Ordering {
    let (a, b) = if sensitive {
        (a.to_string(), b.to_string())
    } else {
        (a.to_lowercase(), b.to_lowercase())
    };
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n: String = std::iter::from_fn(|| x.next_if(|c| c.is_ascii_digit())).collect();
                let m: String = std::iter::from_fn(|| y.next_if(|c| c.is_ascii_digit())).collect();
                let (n, m) = (n.trim_start_matches('0'), m.trim_start_matches('0'));
                let o = n.len().cmp(&m.len()).then_with(|| n.cmp(m));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// A stable shuffle (the same each call, so the cursor stays put).
fn mix(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}

/// A row's time for a time sort: birth time falls back to modified
/// where the file system keeps none (FUSE, most NFS: 0).
pub fn time_of(e: &Entry, by: SortBy) -> i64 {
    match by {
        SortBy::Btime if e.btime > 0 => e.btime,
        _ => e.mtime,
    }
}

pub fn sort(list: &mut [Arc<Entry>], o: SortOpts) {
    list.sort_by(|a, b| {
        if o.dir_first && a.dir != b.dir {
            return b.dir.cmp(&a.dir);
        }
        let by = match o.by {
            SortBy::None => Ordering::Equal,
            SortBy::Alphabetical => name_cmp(&a.name, &b.name, o.sensitive),
            SortBy::Natural => natural_cmp(&a.name, &b.name, o.sensitive),
            SortBy::Mtime | SortBy::Btime => time_of(a, o.by).cmp(&time_of(b, o.by)),
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Extension => name_cmp(a.ext(), b.ext(), o.sensitive),
            SortBy::Random => mix(&a.name).cmp(&mix(&b.name)),
        }
        .then_with(|| natural_cmp(&a.name, &b.name, o.sensitive));
        if o.reverse { by.reverse() } else { by }
    });
}
