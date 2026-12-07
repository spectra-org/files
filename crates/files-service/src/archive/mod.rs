//! Archives, as yazi 26.9.1's built-in `extract` plugin: "Extract here"
//! (the `extract` opener, `ya pub extract --list %s`) unpacks each archive
//! with 7-Zip into a hidden folder beside it, then names the result after
//! the archive (`photos.zip` → `photos/`) or, when it holds one item only,
//! moves that item up instead; a name taken gets yazi's `_1`. A `.tar.gz`
//! comes out as one `.tar`, which is unpacked in turn. An encrypted archive
//! asks for its password (again while wrong) when it is the only one.

mod extract;
pub mod sevenzip;

pub use extract::extract;

/// Is this opener line yazi's extract (`ya pub extract [--list] %s`)? Files
/// runs it itself, as a task; any other line runs as a shell command.
pub fn is_extract(run: &str) -> bool {
    let mut w = run.split_whitespace();
    matches!(
        (w.next(), w.next(), w.next()),
        (Some("ya"), Some("pub"), Some("extract"))
    )
}

/// yazi's `trim_ext`: the archive's name less its archive extensions
/// (`a.tar.gz` → `a`), as long as something is left.
pub fn trim_ext(name: &str) -> String {
    const EXTS: &[&str] = &[
        "7z", "apk", "bz2", "bzip2", "cbr", "cbz", "exe", "gz", "gzip", "iso", "jar", "rar", "tar",
        "tgz", "xz", "zip", "zst",
    ];
    let mut name = name.to_string();
    while let Some(i) = name.rfind('.') {
        let ext = &name[i + 1..];
        let alnum = !ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric());
        if !alnum || !EXTS.contains(&ext.to_ascii_lowercase().as_str()) || i == 0 {
            break;
        }
        name.truncate(i);
    }
    name
}

#[cfg(test)]
mod tests;
