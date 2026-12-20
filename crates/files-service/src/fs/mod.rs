//! The local file system: listing a folder with what a row needs, the mime
//! type and icon kind of a file, sorting. The only place that reads folders.

pub mod icons;
mod mime;
mod owner;
mod sort;

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use spectra_files_core::model::Row;

pub use mime::{kind_of, mime_of, mimes_of};
pub use owner::{group_name, owner_name, parse_ids};
pub use sort::{SortOpts, sort, time_of};

/// One file of a listing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub link: bool,
    pub size: u64,
    pub mtime: i64,
    pub btime: i64,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub target: Option<String>,
    /// A folder's own icon kind (home, downloads, .git: `icons`).
    pub icon: Option<String>,
    /// A row of the Places folder (no file behind it).
    pub place: Option<Arc<spectra_files_core::model::Place>>,
    /// A row of the trash view: the trashed file (its path is `file`).
    pub trashed: Option<Arc<crate::trash::list::Trashed>>,
    /// A caption at the row's end (a trashed file's origin and date).
    pub sub: String,
    /// A save pick's file to save (158): no file behind it yet.
    pub save: bool,
}

impl Entry {
    pub fn hidden(&self) -> bool {
        self.name.starts_with('.') || self.place.as_ref().is_some_and(|p| p.hidden)
    }

    pub fn ext(&self) -> &str {
        match self.name.rfind('.') {
            Some(i) if i > 0 && !self.dir => &self.name[i + 1..],
            _ => "",
        }
    }

    /// Its row, the owner named by this computer (a server's files:
    /// `Manager::owner_view`).
    pub fn row(&self) -> Row {
        let mut r = self.row_bare();
        if self.place.is_none() {
            r.owner = owner_name(self.uid);
            r.group = group_name(self.gid);
        }
        r
    }

    /// Its row without an owner.
    pub fn row_bare(&self) -> Row {
        if let Some(p) = &self.place {
            return crate::manager::places::row(self, p);
        }
        Row {
            name: self.name.clone(),
            dir: self.dir,
            link: self.link,
            size: self.size,
            mtime: self.mtime,
            btime: self.btime,
            mode: self.mode,
            kind: self.icon.clone().unwrap_or_else(|| kind_of(self).into()),
            target: self.target.clone(),
            sub: self.sub.clone(),
            save: self.save,
            at: self
                .trashed
                .as_ref()
                .map(|t| t.file.to_string_lossy().into_owned()),
            ..Default::default()
        }
    }
}

fn secs(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}

/// The entry for `path` (links followed for `dir` and size, as yazi).
pub fn stat(path: &Path) -> std::io::Result<Entry> {
    let lmeta = std::fs::symlink_metadata(path)?;
    let link = lmeta.file_type().is_symlink();
    let meta = if link {
        std::fs::metadata(path).unwrap_or(lmeta.clone())
    } else {
        lmeta.clone()
    };
    Ok(Entry {
        place: None,
        trashed: None,
        sub: String::new(),
        save: false,
        icon: meta.is_dir().then(|| icons::folder_kind(path)).flatten(),
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned()),
        dir: meta.is_dir(),
        link,
        size: if meta.is_dir() { 0 } else { meta.len() },
        mtime: secs(meta.modified()),
        btime: secs(meta.created()),
        mode: meta.permissions().mode() | (lmeta.mode() & 0o170000),
        uid: meta.uid(),
        gid: meta.gid(),
        target: link.then(|| {
            std::fs::read_link(path)
                .map(|t| t.to_string_lossy().into_owned())
                .unwrap_or_default()
        }),
    })
}

/// Every entry of a folder, unsorted; unreadable entries are left out.
pub fn list(dir: &Path) -> std::io::Result<Vec<Arc<Entry>>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let Ok(e) = e else { continue };
        if let Ok(en) = stat(&e.path()) {
            out.push(Arc::new(en));
        }
    }
    Ok(out)
}

/// `~` and `~/…` against `home`; other paths relative to `cwd`.
pub fn expand(p: &str, home: &Path, cwd: &Path) -> PathBuf {
    let p = p.trim();
    let abs = if p == "~" {
        home.to_path_buf()
    } else if let Some(rest) = p.strip_prefix("~/") {
        home.join(rest)
    } else {
        cwd.join(p)
    };
    normalize(&abs)
}

/// `.` and `..` taken out without touching the disk.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    if out.as_os_str().is_empty() {
        out.push("/");
    }
    out
}

#[cfg(test)]
mod tests;
