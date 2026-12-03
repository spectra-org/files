//! What a file looked like right after an operation, so its undo can tell
//! whether anything touched it since. `shallow`: the same object (device,
//! inode, kind; a file's size and modification time too), enough before
//! moving it back, which never loses anything. `deep`: a folder's whole
//! tree as well (names, kinds, sizes, times, inodes), before trashing a
//! copy or a new file: only what the operation made, unchanged, goes.

use std::hash::{Hash, Hasher};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fp {
    dev: u64,
    ino: u64,
    kind: u8,
    size: u64,
    mtime: (i64, i64),
    /// A hash of a folder's tree (deep only; 0 otherwise).
    tree: u64,
}

fn kind(m: &std::fs::Metadata) -> u8 {
    let t = m.file_type();
    if t.is_symlink() {
        2
    } else if t.is_dir() {
        1
    } else {
        0
    }
}

fn of(m: &std::fs::Metadata) -> Fp {
    let k = kind(m);
    // A folder's own size and time change with its entries: the tree says
    // those (deep); moving it back is fine whatever is in it (shallow).
    let (size, mtime) = if k == 1 {
        (0, (0, 0))
    } else {
        (m.size(), (m.mtime(), m.mtime_nsec()))
    };
    Fp {
        dev: m.dev(),
        ino: m.ino(),
        kind: k,
        size,
        mtime,
        tree: 0,
    }
}

impl Fp {
    /// The object at `p` (a link itself, not followed).
    pub fn shallow(p: &Path) -> std::io::Result<Fp> {
        Ok(of(&std::fs::symlink_metadata(p)?))
    }

    /// The object and, for a folder, everything in it.
    pub fn deep(p: &Path) -> std::io::Result<Fp> {
        let m = std::fs::symlink_metadata(p)?;
        let mut fp = of(&m);
        if fp.kind == 1 {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            walk(p, Path::new(""), &mut h)?;
            fp.tree = h.finish();
        }
        Ok(fp)
    }
}

fn walk(dir: &Path, rel: &Path, h: &mut impl Hasher) -> std::io::Result<()> {
    let mut names: Vec<_> = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<_, _>>()?;
    names.sort();
    for n in names {
        let p = dir.join(&n);
        let m = std::fs::symlink_metadata(&p)?;
        let r = rel.join(&n);
        r.hash(h);
        (kind(&m), m.ino(), m.size(), m.mtime(), m.mtime_nsec()).hash(h);
        if m.is_dir() {
            walk(&p, &r, h)?;
        }
    }
    Ok(())
}
