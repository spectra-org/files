use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::Ordering;

use super::{Ctl, remove};

const CHUNK: usize = 1 << 20;

/// Copies `src` to `dst` (a folder with everything in it; links as links;
/// permissions and modified times kept). `dst` must not exist.
pub fn copy(src: &Path, dst: &Path, ctl: &Ctl) -> std::io::Result<()> {
    ctl.cancelled()?;
    if dst.starts_with(src) {
        return Err(std::io::Error::other("cannot copy a folder into itself"));
    }
    let m = std::fs::symlink_metadata(src)?;
    let ft = m.file_type();
    if ft.is_symlink() {
        std::os::unix::fs::symlink(std::fs::read_link(src)?, dst)?;
    } else if ft.is_dir() {
        std::fs::create_dir(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            copy(&e.path(), &dst.join(e.file_name()), ctl)?;
        }
        std::fs::set_permissions(dst, std::fs::Permissions::from_mode(m.permissions().mode()))?;
    } else {
        let mut r = std::fs::File::open(src)?;
        let mut w = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dst)?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            if let Err(e) = ctl.cancelled() {
                drop(w);
                let _ = std::fs::remove_file(dst);
                return Err(e);
            }
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n])?;
            ctl.bytes.fetch_add(n as u64, Ordering::Relaxed);
        }
        w.set_permissions(m.permissions())?;
        if let Ok(t) = m.modified() {
            let _ = w.set_modified(t);
        }
    }
    ctl.files.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

/// Moves `src` to `dst`: a rename, else (another file system) a copy and
/// then the delete of the original.
pub fn move_to(src: &Path, dst: &Path, ctl: &Ctl) -> std::io::Result<()> {
    ctl.cancelled()?;
    if dst.starts_with(src) && dst != src {
        return Err(std::io::Error::other("cannot move a folder into itself"));
    }
    match std::fs::rename(src, dst) {
        Ok(()) => {
            let (b, f) = super::measure(&[dst.to_path_buf()]);
            ctl.bytes.fetch_add(b, Ordering::Relaxed);
            ctl.files.fetch_add(f, Ordering::Relaxed);
            Ok(())
        }
        Err(e) if e.raw_os_error() == Some(18) => {
            copy(src, dst, ctl)?;
            remove(src, &Ctl::default())
        }
        Err(e) => Err(e),
    }
}
