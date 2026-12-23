//! The freedesktop trash (Trash spec 1.0): files on the home file system go
//! to `$XDG_DATA_HOME/Trash`, others to their mount's `.Trash/$uid` (when an
//! admin made it, sticky and not a link) or `.Trash-$uid`. Each trashed file
//! gets `info/<name>.trashinfo` (made first, exclusively: it reserves the
//! name) with its original path and the deletion time, then is moved into
//! `files/<name>`. Every trash reader (Nautilus, gio, trash-cli) restores
//! them. Never copies: a file that cannot be renamed into a trash fails
//! (then `D` deletes it). `directorysizes` is optional and not written.

mod info;
pub mod list;

use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub use info::{decode_path, encode_path, info_text};

use crate::roots::Roots;

#[derive(Clone, Debug)]
pub struct Trash {
    /// `$XDG_DATA_HOME/Trash` (or `~/.local/share/Trash`).
    pub home: PathBuf,
    pub uid: u32,
}

impl Trash {
    pub fn from_env(env: spectra_files_core::paths::Env) -> Option<Trash> {
        let data = env("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| env("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
        Some(Trash {
            home: data.join("Trash"),
            uid: rustix_uid(),
        })
    }

    /// Moves `path` into its trash; the trashed file's new path. The file
    /// and the trash it goes to must both be within `roots`.
    pub fn put(&self, path: &Path, roots: &Roots) -> std::io::Result<PathBuf> {
        roots.guard("trash", path)?;
        let meta = std::fs::symlink_metadata(path)?;
        let (dir, rel_base) = self.trash_for(path, meta.dev(), roots)?;
        let files = dir.join("files");
        let infos = dir.join("info");
        for d in [&dir, &files, &infos] {
            std::fs::create_dir_all(d)?;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let original = match &rel_base {
            Some(top) => path.strip_prefix(top).unwrap_or(path).to_path_buf(),
            None => path.to_path_buf(),
        };
        let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        for n in 1..10_000 {
            let candidate = if n == 1 {
                name.clone()
            } else {
                format!("{name}.{n}")
            };
            let info_path = infos.join(format!("{candidate}.trashinfo"));
            let mut f = match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&info_path)
            {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            };
            let target = files.join(&candidate);
            if target.symlink_metadata().is_ok() {
                drop(f);
                let _ = std::fs::remove_file(&info_path);
                continue;
            }
            f.write_all(info_text(&original, &date).as_bytes())?;
            drop(f);
            if let Err(e) = std::fs::rename(path, &target) {
                let _ = std::fs::remove_file(&info_path);
                return Err(e);
            }
            return Ok(target);
        }
        Err(std::io::Error::other("no free name in the trash"))
    }

    /// The trash dir for a file on device `dev`, and the top dir its info
    /// path is relative to (`None`: the home trash, absolute paths).
    fn trash_for(
        &self,
        path: &Path,
        dev: u64,
        roots: &Roots,
    ) -> std::io::Result<(PathBuf, Option<PathBuf>)> {
        let home_dev = nearest_dev(&self.home)?;
        if home_dev == dev {
            roots.guard("trash into", &self.home)?;
            return Ok((self.home.clone(), None));
        }
        let top = mount_top(path, dev);
        roots.guard("trash into", &top.join(format!(".Trash-{}", self.uid)))?;
        let admin = top.join(".Trash");
        if let Ok(m) = std::fs::symlink_metadata(&admin)
            && m.is_dir()
            && m.permissions().mode() & 0o1000 != 0
        {
            return Ok((admin.join(self.uid.to_string()), Some(top)));
        }
        let own = top.join(format!(".Trash-{}", self.uid));
        if !own.exists() {
            std::fs::create_dir(&own)?;
            std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok((own, Some(top)))
    }
}

/// The device of `p` or of its nearest existing parent.
fn nearest_dev(p: &Path) -> std::io::Result<u64> {
    let mut cur = p;
    loop {
        if let Ok(m) = std::fs::metadata(cur) {
            return Ok(m.dev());
        }
        cur = cur
            .parent()
            .ok_or_else(|| std::io::Error::other("no existing parent"))?;
    }
}

/// The highest parent of `p` still on device `dev` (its mount's top).
fn mount_top(p: &Path, dev: u64) -> PathBuf {
    let mut top = p.parent().unwrap_or(p).to_path_buf();
    while let Some(up) = top.parent() {
        match std::fs::metadata(up) {
            Ok(m) if m.dev() == dev => top = up.to_path_buf(),
            _ => break,
        }
    }
    top
}

pub fn rustix_uid() -> u32 {
    std::fs::metadata("/proc/self").map_or(0, |m| m.uid())
}

#[cfg(test)]
mod tests;

/// `p` is on a FUSE file system (GVfs' servers, sshfs): Files gives those
/// no trash, as Nautilus doesn't (a `.Trash-$uid` there would sit on the
/// server, out of sight).
pub fn on_fuse(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    const FUSE_SUPER_MAGIC: i64 = 0x6573_5546;
    let mut cur = p;
    while std::fs::symlink_metadata(cur).is_err() {
        match cur.parent() {
            Some(up) => cur = up,
            None => return false,
        }
    }
    let Ok(c) = std::ffi::CString::new(cur.as_os_str().as_bytes()) else {
        return false;
    };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a zeroed statfs the call fills.
    let r = unsafe { libc::statfs(c.as_ptr(), &mut s) };
    r == 0 && s.f_type as i64 == FUSE_SUPER_MAGIC
}
