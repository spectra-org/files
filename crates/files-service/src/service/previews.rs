//! Previews off the service's loop: one job per hovered file
//! (`preview::make`, its tools as child processes), its result back as
//! `In::Preview`; a job whose file is no longer hovered by any session is
//! dropped (its tool killed). Results are cached by path, mtime and size.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use spectra_files_core::protocol::Preview;
use spectra_rt::JoinHandle;
use spectra_rt::sync::mpsc::UnboundedSender;

use super::core::In;
use crate::fs::Entry;
use crate::preview::{self, Cache, Job, Key};

pub struct Previews {
    /// `[remote] preview_max`: bigger files on a server get only the card.
    pub remote_max: u64,
    cache: Cache,
    jobs: HashMap<PathBuf, (Key, JoinHandle<()>)>,
    tx: UnboundedSender<In>,
}

impl Previews {
    /// Pictures go to `dir`.
    pub fn new(dir: PathBuf, tx: UnboundedSender<In>) -> Previews {
        Previews {
            remote_max: 64 * 1024 * 1024,
            cache: Cache::new(dir),
            jobs: HashMap::new(),
            tx,
        }
    }

    /// The preview when it is ready; else its job starts (once) and `None`.
    pub fn want(&mut self, path: &Path, e: &Entry) -> Option<Preview> {
        if crate::places::remote::is_remote(path)
            && let Some(why) = remote_skip(e, self.remote_max)
        {
            let mime = crate::fs::mime_of(path, e);
            return Some(preview::card(path, e, &mime, Vec::new(), &why));
        }
        let key = Key::of(path)?;
        if let Some(p) = self.cache.get(&key) {
            return Some(p);
        }
        if self.jobs.get(path).is_some_and(|(k, _)| *k == key) {
            return None;
        }
        let job = Job {
            path: path.to_path_buf(),
            entry: e.clone(),
            picture: key.picture(self.cache.dir()),
        };
        let (tx, k) = (self.tx.clone(), key.clone());
        let h = spectra_rt::spawn(async move {
            let p = preview::make(job).await;
            let _ = tx.send(In::Preview(k, Box::new(p)));
        });
        if let Some((_, old)) = self.jobs.insert(path.to_path_buf(), (key, h)) {
            old.abort();
        }
        None
    }

    pub fn done(&mut self, key: Key, p: Preview) {
        if self.jobs.get(&key.path).is_some_and(|(k, _)| *k == key) {
            self.jobs.remove(&key.path);
        }
        self.cache.put(key, p);
    }

    /// Drops every job not for one of `hovered`.
    pub fn keep(&mut self, hovered: &[PathBuf]) {
        self.jobs.retain(|p, (_, h)| {
            let keep = hovered.contains(p);
            if !keep {
                h.abort();
            }
            keep
        });
    }

    /// Jobs running (tests).
    pub fn running(&self) -> usize {
        self.jobs.len()
    }
}

/// Why a file on a server gets no preview (light previews over slow links):
/// too big, or a kind whose preview reads much of the file (a video's frame,
/// an archive's listing).
pub fn remote_skip(e: &Entry, max: u64) -> Option<String> {
    if e.size > max {
        return Some(format!(
            "not over the network (over {})",
            preview::size(max)
        ));
    }
    match crate::fs::kind_of(e) {
        "video" | "archive" => Some("not over the network (o opens it)".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spectra_rt::sync::mpsc;

    #[spectra_rt::test]
    async fn off_the_loop_cached_and_dropped_when_left() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("a.rs");
        std::fs::write(&f, "fn a() {}\n").unwrap();
        let e = crate::fs::stat(&f).unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut p = Previews::new(t.path().join("pics"), tx);
        assert!(p.want(&f, &e).is_none(), "a job, not the loop");
        assert!(p.want(&f, &e).is_none());
        assert_eq!(p.running(), 1, "one job per file");
        let Some(In::Preview(k, got)) = rx.recv().await else {
            panic!("no preview");
        };
        p.done(k, *got);
        assert_eq!(p.running(), 0);
        assert_eq!(p.want(&f, &e).unwrap().kind, "text", "cached");
        std::fs::write(&f, "fn b() { changed(); }\n").unwrap();
        assert!(p.want(&f, &e).is_none(), "changed: a new job");
        p.keep(&[]);
        assert_eq!(p.running(), 0, "the cursor moved on: dropped");
    }
}
