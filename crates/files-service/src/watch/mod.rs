//! Watching the folders on screen (inotify via `notify`, not recursive):
//! every session's folder, its parent and the hovered folder. A change says
//! which folder; the service reads it again (debounced by its tick).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use notify::{RecursiveMode, Watcher as _};

/// The port: which folders to watch now.
pub trait Watch: Send {
    fn set(&mut self, dirs: BTreeSet<PathBuf>);
}

pub struct NotifyWatch {
    inner: Option<notify::RecommendedWatcher>,
    on: BTreeSet<PathBuf>,
}

impl NotifyWatch {
    /// `changed` gets the folder whose listing changed.
    pub fn new(changed: impl Fn(PathBuf) + Send + 'static) -> NotifyWatch {
        let inner = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            let Ok(ev) = ev else { return };
            if matches!(ev.kind, notify::EventKind::Access(_)) {
                return;
            }
            let mut dirs = BTreeSet::new();
            for p in ev.paths {
                if let Some(d) = p.parent() {
                    dirs.insert(d.to_path_buf());
                }
                dirs.insert(p);
            }
            for d in dirs {
                changed(d);
            }
        })
        .map_err(|e| eprintln!("files: no folder watching: {e}"))
        .ok();
        NotifyWatch {
            inner,
            on: BTreeSet::new(),
        }
    }
}

impl Watch for NotifyWatch {
    fn set(&mut self, dirs: BTreeSet<PathBuf>) {
        let Some(w) = self.inner.as_mut() else { return };
        for gone in self.on.difference(&dirs) {
            let _ = w.unwatch(gone);
        }
        for new in dirs.difference(&self.on) {
            let _ = w.watch(Path::new(new), RecursiveMode::NonRecursive);
        }
        self.on = dirs;
    }
}

/// Watches nothing (tests drive `Manager::changed` themselves).
pub struct NoWatch;

impl Watch for NoWatch {
    fn set(&mut self, _: BTreeSet<PathBuf>) {}
}
