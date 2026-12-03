use std::path::{Component, Path, PathBuf};

/// `dst`, or the first free `stem_N.ext` beside it (yazi's paste names).
pub fn unique(dst: &Path) -> PathBuf {
    if dst.symlink_metadata().is_err() {
        return dst.to_path_buf();
    }
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && !dst.is_dir() => (&name[..i], &name[i..]),
        _ => (name.as_str(), ""),
    };
    for n in 1.. {
        let c = dst.with_file_name(format!("{stem}_{n}{ext}"));
        if c.symlink_metadata().is_err() {
            return c;
        }
    }
    unreachable!()
}

/// `to` as seen from the folder `from` (both absolute).
pub fn relative(from: &Path, to: &Path) -> PathBuf {
    let a: Vec<Component> = from.components().collect();
    let b: Vec<Component> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in common..a.len() {
        out.push("..");
    }
    for c in &b[common..] {
        out.push(c);
    }
    out
}
