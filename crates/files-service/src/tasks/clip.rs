//! A paste from the system clipboard: its files are copied (or moved: a
//! cut), a picture or text becomes a new file named for the time, as
//! Nautilus' Ctrl+V does for a picture. Never overwrites anything.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::job::{name, paste};
use crate::clipboard::{Clipboard, Content, pasted_name};
use crate::ops::{self, Ctl};
use crate::roots::Roots;
use crate::trash::Trash;
use crate::undo::Rec;

fn guarded(srcs: &[PathBuf], dir: &Path, cut: bool, roots: &Roots) -> Result<(), String> {
    for s in srcs {
        let to = (if cut { "move to" } else { "copy to" }, dir.join(name(s)));
        let moved = cut.then(|| ("move", s.clone()));
        for (what, p) in moved.into_iter().chain([(to.0, to.1)]) {
            roots
                .guard(what, &p)
                .map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(())
}

/// A new file in `dir` holding `data`; the name that was free.
fn make(
    dir: &Path,
    what: &str,
    ext: &str,
    data: &[u8],
    ctl: &Ctl,
    roots: &Roots,
) -> Result<(), String> {
    let base = pasted_name(what, chrono::Local::now().naive_local(), ext);
    let mut path = ops::unique_as(&dir.join(&base), false);
    let mut file = loop {
        roots
            .guard("create", &path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(f) => break f,
            // Taken between the look and the open: the next free name.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                path = ops::unique_as(&dir.join(&base), false);
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    };
    file.write_all(data)
        .and_then(|()| file.flush())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    ctl.bytes
        .fetch_add(data.len() as u64, std::sync::atomic::Ordering::Relaxed);
    ctl.files.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    ctl.record(Rec::made(&path));
    ctl.log
        .lock()
        .unwrap()
        .push(format!("Pasted {what} as {}", name(&path)));
    Ok(())
}

pub(super) fn run(
    dir: &Path,
    force: bool,
    fallback: Option<(Vec<PathBuf>, bool)>,
    ctl: &Ctl,
    clip: Option<&dyn Clipboard>,
    trash: Option<&Trash>,
    roots: &Roots,
) -> Result<(), String> {
    let read = match clip {
        Some(c) => crate::clipboard::read(c),
        None => Err("there is no clipboard here".into()),
    };
    match read {
        Ok(Content::Files { paths, cut }) => {
            guarded(&paths, dir, cut, roots)?;
            paste(&paths, dir, cut, force, ctl, trash, roots)?;
            // As Nautilus: what was cut is on the clipboard until it is moved.
            if cut && let Some(c) = clip {
                let _ = c.clear();
            }
            Ok(())
        }
        Ok(Content::Image { ext, data }) => make(dir, "image", &ext, &data, ctl, roots),
        Ok(Content::Text(t)) => make(dir, "text", "txt", t.as_bytes(), ctl, roots),
        Ok(Content::Remote) => Err("Only files on this computer can be pasted".into()),
        Ok(Content::Empty) | Err(_) if fallback.is_some() => {
            let (srcs, cut) = fallback.unwrap_or_default();
            guarded(&srcs, dir, cut, roots)?;
            paste(&srcs, dir, cut, force, ctl, trash, roots)
        }
        Ok(Content::Empty) => Err("The clipboard holds no files, picture or text".into()),
        Err(e) => Err(format!("Can't read the clipboard: {e}")),
    }
}
