//! One task's work: yazi's paste (copy or move), link, hardlink, trash and
//! delete, on a list of files; or a process (a shell command, an editor)
//! run to its end.

use std::path::{Path, PathBuf};

use crate::clipboard::Clipboard;
use crate::open::{Spawn, Spawner};
use crate::ops::{self, Ctl};
use crate::roots::Roots;
use crate::trash::Trash;
use crate::undo::{self, Rec};

/// How many output lines a process task keeps (the last ones).
pub const KEEP_LINES: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// `p` after `y` (copy) or `x` (move); `force`: `P` replaces.
    Paste {
        srcs: Vec<PathBuf>,
        dir: PathBuf,
        cut: bool,
        force: bool,
    },
    /// Ctrl+V (and `p` with nothing yanked here): the system clipboard's files, picture or text into `dir`; `fallback`: what Files itself yanked, used when the clipboard holds nothing (`token`: the manager's, which hovers the result).
    PasteClip {
        dir: PathBuf,
        force: bool,
        fallback: Option<(Vec<PathBuf>, bool)>,
        token: u64,
    },
    /// `-` and `_`: symlinks to the yanked files.
    Link {
        srcs: Vec<PathBuf>,
        dir: PathBuf,
        relative: bool,
    },
    /// `Ctrl+-`.
    Hardlink {
        srcs: Vec<PathBuf>,
        dir: PathBuf,
    },
    Trash {
        paths: Vec<PathBuf>,
    },
    Delete {
        paths: Vec<PathBuf>,
    },
    /// A shell command (`;` captures its output, `:` runs in a terminal)
    /// or the editor of a bulk rename or create (`token`: the manager
    /// carries on once it ends).
    Process {
        spawn: Spawn,
        capture: bool,
        kind: &'static str,
        title: String,
        token: Option<u64>,
    },
    /// Files handed to a phone through the connect app or kdeconnectd (shell decisions 170, 179):
    /// `device` its id, `name` for the title.
    PhoneSend {
        socket: PathBuf,
        bus: crate::places::connect::kde::Bus,
        device: String,
        name: String,
        paths: Vec<PathBuf>,
    },
    /// An undo (or a redo: the inverse of an undo) of one journal entry
    /// (`token`: the journal's, which hears how it went).
    Undo {
        entry: undo::Entry,
        redo: bool,
        token: u64,
    },
    /// "Extract here" (yazi's `extract` plugin): one archive into `to`;
    /// `noisy`: the only one, so its password may be asked (`token`: the
    /// manager's, which asks it and hovers the result).
    Extract {
        archive: PathBuf,
        to: PathBuf,
        noisy: bool,
        token: u64,
    },
}

pub(super) fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(super) fn what(ps: &[PathBuf]) -> String {
    match ps {
        [one] => name(one),
        _ => format!("{} files", ps.len()),
    }
}

impl Job {
    pub fn kind(&self) -> &'static str {
        match self {
            Job::Paste { cut: false, .. } => "copy",
            Job::Paste { cut: true, .. } => "move",
            Job::PasteClip { .. } => "paste",
            Job::Link { .. } => "link",
            Job::Hardlink { .. } => "hardlink",
            Job::Trash { .. } => "trash",
            Job::Delete { .. } => "delete",
            Job::Process { kind, .. } => kind,
            Job::Undo { redo: false, .. } => "undo",
            Job::Undo { redo: true, .. } => "redo",
            Job::Extract { .. } => "extract",
            Job::PhoneSend { .. } => "phone",
        }
    }

    pub fn title(&self) -> String {
        match self {
            Job::Paste { srcs, dir, cut, .. } => format!(
                "{} {} → {}",
                if *cut { "Move" } else { "Copy" },
                what(srcs),
                name(dir)
            ),
            Job::PasteClip { dir, .. } => format!("Paste from the clipboard → {}", name(dir)),
            Job::Link { srcs, dir, .. } => format!("Link {} → {}", what(srcs), name(dir)),
            Job::Hardlink { srcs, dir } => format!("Hardlink {} → {}", what(srcs), name(dir)),
            Job::Trash { paths } => format!("Trash {}", what(paths)),
            Job::Delete { paths } => format!("Delete {}", what(paths)),
            Job::Process { title, .. } => title.clone(),
            Job::PhoneSend { name, paths, .. } => format!("Send {} to {name}", what(paths)),
            Job::Undo { entry, redo, .. } => {
                format!("{} {}", if *redo { "Redo" } else { "Undo" }, entry.what)
            }
            Job::Extract { archive, .. } => format!("Extract {}", name(archive)),
        }
    }

    pub fn measure(&self) -> (u64, u64) {
        match self {
            Job::Paste {
                srcs, cut: false, ..
            } => ops::measure(srcs),
            Job::Delete { paths } => ops::measure(paths),
            Job::Paste { srcs, .. } | Job::Link { srcs, .. } | Job::Hardlink { srcs, .. } => {
                (0, srcs.len() as u64)
            }
            Job::Trash { paths } | Job::PhoneSend { paths, .. } => (0, paths.len() as u64),
            Job::PasteClip { .. } => (0, 0),
            Job::Process { .. } => (0, 0),
            Job::Undo { entry, .. } => (0, entry.recs.len() as u64),
            Job::Extract { archive, .. } => (std::fs::metadata(archive).map_or(0, |m| m.len()), 1),
        }
    }

    /// How the undo list names it ("copy of a.txt → docs"); None: not
    /// undoable (a delete for good, a process).
    pub fn label(&self) -> Option<String> {
        match self {
            Job::Paste { .. } | Job::Link { .. } | Job::Hardlink { .. } | Job::Trash { .. } => {
                let t = self.title();
                let (verb, rest) = t.split_once(' ')?;
                Some(format!("{} of {rest}", verb.to_lowercase()))
            }
            Job::PasteClip { dir, .. } => Some(format!("paste from the clipboard → {}", name(dir))),
            Job::Extract { archive, .. } => Some(format!("extraction of {}", name(archive))),
            _ => None,
        }
    }

    /// The manager's token of a process it waits for.
    pub fn token(&self) -> Option<u64> {
        match self {
            Job::Process { token, .. } => *token,
            Job::Undo { token, .. } => Some(*token),
            Job::PasteClip { token, .. } => Some(*token),
            Job::Extract { token, .. } => Some(*token),
            _ => None,
        }
    }

    /// What it writes or removes, each as it would be named (a paste's
    /// targets before `unique` renames them; that keeps the folder).
    fn writes(&self) -> Vec<(&'static str, PathBuf)> {
        match self {
            Job::Paste { srcs, dir, cut, .. } => srcs
                .iter()
                .flat_map(|s| {
                    let to = (if *cut { "move to" } else { "copy to" }, dir.join(name(s)));
                    (*cut).then(|| ("move", s.clone())).into_iter().chain([to])
                })
                .collect(),
            Job::Link { srcs, dir, .. } => srcs
                .iter()
                .map(|s| ("link at", dir.join(name(s))))
                .collect(),
            Job::Hardlink { srcs, dir } => srcs
                .iter()
                .map(|s| ("hardlink at", dir.join(name(s))))
                .collect(),
            Job::Trash { paths } => paths.iter().map(|p| ("trash", p.clone())).collect(),
            Job::Delete { paths } => paths.iter().map(|p| ("delete", p.clone())).collect(),
            Job::Extract { to, .. } => vec![("extract to", to.clone())],
            // An undo guards each step itself (`undo::apply`).
            // What a clipboard paste writes is known once it read the clipboard.
            Job::PasteClip { .. } => Vec::new(),
            Job::Process { .. } | Job::Undo { .. } | Job::PhoneSend { .. } => Vec::new(),
        }
    }

    /// Runs it; stops at the first error, as yazi's tasks do. Nothing is
    /// done when any file it would write or remove is outside `roots`.
    pub fn run(
        self,
        ctl: &Ctl,
        trash: Option<&Trash>,
        spawner: Option<&dyn Spawner>,
        clip: Option<&dyn Clipboard>,
        roots: &Roots,
    ) -> Result<(), String> {
        let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
        for (what, p) in self.writes() {
            roots.guard(what, &p).map_err(|e| err(&p, e))?;
        }
        let bump = || ctl.files.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        match self {
            Job::Paste {
                srcs,
                dir,
                cut,
                force,
            } => paste(&srcs, &dir, cut, force, ctl, trash, roots)?,
            Job::PasteClip {
                dir,
                force,
                fallback,
                ..
            } => super::clip::run(&dir, force, fallback, ctl, clip, trash, roots)?,
            Job::Link {
                srcs,
                dir,
                relative,
            } => {
                for s in &srcs {
                    ctl.cancelled().map_err(|e| err(s, e))?;
                    let dst = ops::unique(&dir.join(name(s)));
                    ops::symlink(s, &dst, relative).map_err(|e| err(s, e))?;
                    ctl.record(Rec::linked(&dst));
                    bump();
                }
            }
            Job::Hardlink { srcs, dir } => {
                for s in &srcs {
                    ctl.cancelled().map_err(|e| err(s, e))?;
                    let dst = ops::unique(&dir.join(name(s)));
                    hardlink(s, &dst).map_err(|e| err(s, e))?;
                    ctl.record(Rec::made(&dst));
                    bump();
                }
            }
            Job::Trash { paths } => {
                let t = trash.ok_or("no trash: XDG_DATA_HOME and HOME are unset")?;
                for p in &paths {
                    ctl.cancelled().map_err(|e| err(p, e))?;
                    let file = t.put(p, roots).map_err(|e| err(p, e))?;
                    ctl.record(Rec::trashed(p, &file));
                    bump();
                }
            }
            Job::Delete { paths } => {
                for p in &paths {
                    ops::remove(p, ctl).map_err(|e| err(p, e))?;
                }
            }
            Job::Extract {
                archive, to, noisy, ..
            } => {
                let title = format!("Password for \"{}\":", name(&archive));
                let mut ask =
                    |retry: bool| ctl.ask(&title, if retry { "Wrong password." } else { "" });
                let made = crate::archive::extract(&archive, &to, ctl, roots, &mut ask, noisy)?;
                ctl.files.store(1, std::sync::atomic::Ordering::Relaxed);
                if made.is_none() {
                    // Esc on the password: nothing made, the task cancelled.
                    ctl.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Err("cancelled".into());
                }
            }
            Job::PhoneSend {
                socket,
                bus,
                device,
                paths,
                ..
            } => crate::places::connect::send::run(&socket, &bus, &device, &paths, ctl)?,
            Job::Undo { entry, .. } => {
                let mut done = Vec::new();
                let r = undo::apply::run(&entry, ctl, trash, roots, &mut done);
                ctl.recs.lock().unwrap().extend(done);
                r?;
            }
            Job::Process { spawn, capture, .. } => {
                let s = spawner.ok_or("no way to start processes")?;
                let mut keep = |l: String| {
                    let mut log = ctl.log.lock().unwrap();
                    log.push(l);
                    if log.len() > KEEP_LINES {
                        let cut = log.len() - KEEP_LINES;
                        log.drain(..cut);
                    }
                };
                let what = spawn.argv.first().cloned().unwrap_or_default();
                let out: Option<crate::open::Lines> = if capture { Some(&mut keep) } else { None };
                let code = s
                    .run(&spawn, ctl, out)
                    .map_err(|e| format!("{what}: {e}"))?;
                ctl.cancelled().map_err(|e| e.to_string())?;
                if code != 0 {
                    return Err(format!("exit status {code}"));
                }
            }
        }
        Ok(())
    }
}

/// `P` onto an existing file: the old one goes to the trash first (an undo
/// brings it back); where there is none (a server) it is deleted, and the
/// paste can't be undone.
/// Copies or moves `srcs` into `dir`; a name taken gets a new one (`force`: the
/// old file goes to the trash).
pub(super) fn paste(
    srcs: &[PathBuf],
    dir: &Path,
    cut: bool,
    force: bool,
    ctl: &Ctl,
    trash: Option<&Trash>,
    roots: &Roots,
) -> Result<(), String> {
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    for s in srcs {
        let mut dst = dir.join(name(s));
        if cut && dst == *s {
            continue;
        }
        if dst.symlink_metadata().is_ok() {
            if force && dst != *s {
                replace(&dst, ctl, trash, roots).map_err(|e| err(&dst, e))?;
            } else {
                dst = ops::unique(&dst);
            }
        }
        let r = if cut {
            ops::move_to(s, &dst, ctl)
        } else {
            ops::copy(s, &dst, ctl)
        };
        r.map_err(|e| err(s, e))?;
        ctl.record(if cut {
            Rec::moved(s, &dst)
        } else {
            Rec::made(&dst)
        });
    }
    Ok(())
}

pub(super) fn replace(
    dst: &Path,
    ctl: &Ctl,
    trash: Option<&Trash>,
    roots: &Roots,
) -> std::io::Result<()> {
    if let Some(t) = trash
        && !crate::trash::on_fuse(dst)
        && let Ok(file) = t.put(dst, roots)
    {
        ctl.record(Rec::trashed(dst, &file));
        return Ok(());
    }
    ops::remove(dst, &Ctl::default())?;
    *ctl.lost.lock().unwrap() = Some(format!("it replaced {} for good", name(dst)));
    Ok(())
}

/// A folder is made again with its files hardlinked (as yazi does).
fn hardlink(src: &Path, dst: &Path) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(src)?;
    if m.is_dir() {
        std::fs::create_dir(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            hardlink(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::hard_link(src, dst)
    }
}
