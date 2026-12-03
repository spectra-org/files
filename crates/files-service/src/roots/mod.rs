//! Where Files may look and write when it is limited (live checks). With
//! `SPECTRA_SANDBOX=1` (tools/sandbox): the temp HOME and XDG dirs plus
//! `SPECTRA_FILES_ROOTS` (`:`-separated); with only `SPECTRA_FILES_ROOTS`:
//! just those. The sandbox keeps the host's mounts visible, so without this
//! a check's trash view lists a real drive's trash. Limited, other mounts'
//! trashes, devices and capacities are not read, and every write outside
//! the roots is refused and logged. Without either variable: everything.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use spectra_files_core::paths::Env;

use crate::places::Device;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roots {
    /// None: not limited.
    only: Option<Vec<PathBuf>>,
}

/// The HOME and XDG variables whose dirs the sandbox makes temp ones.
const SANDBOX_DIRS: [&str; 6] = [
    "HOME",
    "XDG_RUNTIME_DIR",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
];

impl Roots {
    pub fn all() -> Roots {
        Roots { only: None }
    }

    /// Limited to these folders (resolved; `/` and relative ones dropped,
    /// so an empty list allows nothing).
    pub fn only(dirs: impl IntoIterator<Item = PathBuf>) -> Roots {
        let mut out: Vec<PathBuf> = Vec::new();
        for d in dirs {
            match resolve_root(&d) {
                Some(r) if !out.contains(&r) => out.push(r),
                Some(_) => {}
                None => eprintln!(
                    "spectra-files: ignoring root {:?}: not an absolute folder below /",
                    d
                ),
            }
        }
        Roots { only: Some(out) }
    }

    pub fn from_env(env: Env) -> Roots {
        let set = |k: &str| env(k).filter(|v| !v.is_empty());
        let listed: Vec<PathBuf> = set("SPECTRA_FILES_ROOTS")
            .map(|v| std::env::split_paths(&v).collect())
            .unwrap_or_default();
        let sandbox = set("SPECTRA_SANDBOX").is_some_and(|v| v == "1");
        if sandbox {
            let mine = SANDBOX_DIRS
                .iter()
                .filter_map(|k| set(k))
                .map(PathBuf::from);
            Roots::only(mine.chain(listed))
        } else if set("SPECTRA_FILES_ROOTS").is_some() {
            Roots::only(listed)
        } else {
            Roots::all()
        }
    }

    /// The process's own, read once from its environment.
    pub fn process() -> &'static Roots {
        static R: OnceLock<Roots> = OnceLock::new();
        R.get_or_init(|| {
            let r = Roots::from_env(&spectra_files_core::paths::env);
            if let Some(l) = &r.only {
                eprintln!(
                    "spectra-files: limited to {} root(s): {}",
                    l.len(),
                    l.iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            r
        })
    }

    /// The roots when limited.
    pub fn limited(&self) -> Option<&[PathBuf]> {
        self.only.as_deref()
    }

    /// `p` (not following its last part: a link is itself) is under a root.
    pub fn allows(&self, p: &Path) -> bool {
        let Some(only) = &self.only else {
            return true;
        };
        resolve(p).is_some_and(|r| only.iter().any(|root| r.starts_with(root)))
    }

    /// `Ok` when allowed, else a loud refusal (logged) as the error.
    pub fn guard(&self, what: &str, p: &Path) -> std::io::Result<()> {
        if self.allows(p) {
            return Ok(());
        }
        eprintln!(
            "spectra-files: REFUSED {what} {}: outside the allowed roots (SPECTRA_SANDBOX / SPECTRA_FILES_ROOTS)",
            p.display()
        );
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "outside the folders this check may touch",
        ))
    }

    /// A device is shown (and mounted, unmounted, ejected) when it is
    /// mounted under a root, or would be (a volume's `file://` activation
    /// root, as fstab's have). One with no local place at all (a server not
    /// connected, a volume only a private bus' monitor offers) stays.
    pub fn device_allowed(&self, d: &Device) -> bool {
        if self.only.is_none() {
            return true;
        }
        if let Some(p) = &d.path {
            return self.allows(p);
        }
        match d.uri.strip_prefix("file://") {
            Some(p) => self.allows(&crate::trash::list::decode(p)),
            None => true,
        }
    }
}

/// An absolute path without `..`, its folder's links resolved (as far as
/// it exists); the last part is kept as named.
fn resolve(p: &Path) -> Option<PathBuf> {
    if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let p: PathBuf = p.components().collect();
    let (Some(parent), Some(name)) = (p.parent(), p.file_name()) else {
        return Some(p);
    };
    Some(existing(parent)?.join(name))
}

/// The nearest existing ancestor resolved, the rest appended.
fn existing(p: &Path) -> Option<PathBuf> {
    let mut rest: Vec<&std::ffi::OsStr> = Vec::new();
    let mut cur = p;
    loop {
        if let Ok(c) = cur.canonicalize() {
            return Some(rest.iter().rev().fold(c, |acc, n| acc.join(n)));
        }
        rest.push(cur.file_name()?);
        cur = cur.parent()?;
    }
}

fn resolve_root(p: &Path) -> Option<PathBuf> {
    if !p.is_absolute() || p.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let r = existing(p)?;
    (r.parent().is_some()).then_some(r)
}

#[cfg(test)]
mod tests;
