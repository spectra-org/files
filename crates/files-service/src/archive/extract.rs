//! One archive's extraction (yazi's `extract.lua`: `entry`, `try_with`,
//! `tidy`), run on a task's thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::sevenzip::{self, Outcome};
use super::trim_ext;
use crate::ops::{self, Ctl};
use crate::places::Secret;
use crate::roots::Roots;
use crate::undo::Rec;

/// Asks for the password (`true`: the last one was wrong); None: Esc.
pub type AskPassword<'a> = &'a mut dyn FnMut(bool) -> Option<Secret>;

fn shown(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// Unpacks `from` into `to` (its folder, as yazi). `noisy`: the only
/// archive, so a password may be asked. Ok(None): the password ask was
/// left with Esc, nothing made. What it made is recorded in `ctl`.
pub fn extract(
    from: &Path,
    to: &Path,
    ctl: &Ctl,
    roots: &Roots,
    ask: AskPassword,
    noisy: bool,
) -> Result<Option<PathBuf>, String> {
    let mut password: Option<Secret> = None;
    loop {
        match try_with(from, to, password.as_ref(), ctl, roots, ask)? {
            Tried::Made(t) => return Ok(Some(t)),
            Tried::Encrypted if !noisy => {
                return Err(format!(
                    "'{}' is password-protected, please extract it individually and enter the password",
                    shown(from)
                ));
            }
            Tried::Encrypted => {
                // The failed try's progress does not count.
                ctl.bytes.store(0, Ordering::Relaxed);
                match ask(password.is_some()) {
                    Some(p) => password = Some(p),
                    None => return Ok(None),
                }
            }
        }
    }
}

enum Tried {
    Made(PathBuf),
    Encrypted,
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A new hidden folder beside the archive for 7-Zip to fill.
fn tmp_dir(to: &Path) -> std::io::Result<PathBuf> {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!(".tmp_extract_{}_{n}", std::process::id());
    let tmp = ops::unique_as(&to.join(name), true);
    std::fs::create_dir(&tmp)?;
    Ok(tmp)
}

fn try_with(
    from: &Path,
    to: &Path,
    password: Option<&Secret>,
    ctl: &Ctl,
    roots: &Roots,
    ask: AskPassword,
) -> Result<Tried, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    ctl.cancelled().map_err(|e| e.to_string())?;
    roots.guard("extract to", to).map_err(|e| err(to, e))?;
    let total = std::fs::metadata(from).map_err(|e| err(from, e))?.len();
    let tmp = tmp_dir(to).map_err(|e| err(to, e))?;
    let drop_tmp = || {
        let _ = ops::remove(&tmp, &Ctl::default());
    };
    match sevenzip::extract(from, &tmp, password, ctl, total) {
        Outcome::Encrypted => {
            drop_tmp();
            return Ok(Tried::Encrypted);
        }
        _ if ctl.cancel.load(Ordering::Relaxed) => {
            drop_tmp();
            return Err("cancelled".into());
        }
        Outcome::Done => {}
        // As yazi: what came out before the error is still tidied into
        // place (undo trashes it), then the task fails.
        Outcome::Failed(e) => {
            let _ = tidy(from, to, &tmp, ctl, roots, ask);
            return Err(format!("{}: {e}", shown(from)));
        }
    }
    tidy(from, to, &tmp, ctl, roots, ask).map(Tried::Made)
}

/// yazi's `tidy`: the result named after the archive, or its one item
/// moved up; a lone tar unpacked in turn.
fn tidy(
    from: &Path,
    to: &Path,
    tmp: &Path,
    ctl: &Ctl,
    roots: &Roots,
    ask: AskPassword,
) -> Result<PathBuf, String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let outs: Vec<std::fs::DirEntry> = std::fs::read_dir(tmp)
        .map_err(|e| err(tmp, e))?
        .flatten()
        .take(2)
        .collect();
    if outs.is_empty() {
        let _ = std::fs::remove_dir(tmp);
        return Err(format!("No files extracted from '{}'", shown(from)));
    }
    let only = (outs.len() == 1).then(|| &outs[0]);
    let only_dir = only.is_some_and(|o| o.file_type().is_ok_and(|t| t.is_dir()));
    if let Some(o) = only
        && !only_dir
        && sevenzip::kind(&o.path()).as_deref() == Some("tar")
    {
        let tar = o.path();
        let r = extract(&tar, to, ctl, roots, ask, false);
        let _ = std::fs::remove_file(&tar);
        let _ = std::fs::remove_dir(tmp);
        return r?.ok_or_else(|| "cancelled".into());
    }
    let name = match only {
        Some(o) => o.file_name().to_string_lossy().into_owned(),
        None => trim_ext(&shown(from)),
    };
    let target = ops::unique_as(&to.join(name), only.is_none() || only_dir);
    let src = only.map_or(tmp.to_path_buf(), |o| o.path());
    std::fs::rename(&src, &target).map_err(|e| err(&target, e))?;
    if only.is_some() {
        let _ = std::fs::remove_dir(tmp);
    }
    ctl.record(Rec::made(&target));
    Ok(target)
}
