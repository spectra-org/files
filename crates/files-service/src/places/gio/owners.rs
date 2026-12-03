//! A GVfs folder's owners from its backend, not its FUSE path (which says
//! the local user for every file): the folder's GVfs location listed once,
//! asynchronously on the GIO thread, for `unix::uid`/`unix::gid` (sftp,
//! nfs) and `owner::user`/`owner::group` (ftp, afp).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gio::glib;
use gio::prelude::*;

use super::{emit, with};
use crate::places::MountEvent;
use crate::places::owners::Owner;

const ATTRS: &str = "standard::name,unix::uid,unix::gid,owner::user,owner::group";
const BATCH: i32 = 256;

/// The GVfs location of a FUSE path, from the mount it is in (the deepest:
/// the unix mounts of `/` and `/run` hold it too).
fn location(dir: &Path) -> Option<gio::File> {
    let (root, base) = with(|s| {
        s.monitor
            .mounts()
            .into_iter()
            .filter_map(|m| {
                // A native root would list the FUSE folder again.
                let root = Some(m.root()).filter(|r| !r.is_native())?;
                let base = root.path().filter(|b| dir.starts_with(b))?;
                Some((root, base))
            })
            .max_by_key(|(_, b)| b.components().count())
    })
    .flatten()?;
    let rel = dir.strip_prefix(&base).ok()?;
    Some(if rel.as_os_str().is_empty() {
        root
    } else {
        root.resolve_relative_path(rel)
    })
}

fn owner(i: &gio::FileInfo) -> Owner {
    let id = |a: &str| i.has_attribute(a).then(|| i.attribute_uint32(a));
    let text = |a: &str| {
        i.attribute_string(a)
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    Owner {
        uid: id("unix::uid"),
        gid: id("unix::gid"),
        user: text("owner::user"),
        group: text("owner::group"),
    }
}

/// Lists `dir`'s location and emits its owners (none when it fails).
pub fn query(dir: PathBuf) {
    let Some(file) = location(&dir) else {
        return emit(MountEvent::Owners {
            dir,
            owners: HashMap::new(),
        });
    };
    glib::MainContext::default().spawn_local(async move {
        let mut owners = HashMap::new();
        let flags = gio::FileQueryInfoFlags::NONE;
        if let Ok(en) = file
            .enumerate_children_future(ATTRS, flags, glib::Priority::LOW)
            .await
        {
            while let Ok(batch) = en.next_files_future(BATCH, glib::Priority::LOW).await {
                if batch.is_empty() {
                    break;
                }
                for i in batch {
                    let o = owner(&i);
                    if o != Owner::default() {
                        owners.insert(i.name().to_string_lossy().into_owned(), o);
                    }
                }
            }
        }
        emit(MountEvent::Owners { dir, owners });
    });
}
