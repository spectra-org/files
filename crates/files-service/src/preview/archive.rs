//! An archive's listing by `7zz l -ba -slt` (zip, 7z, tar and its
//! compressions, rar, iso, …): its paths, folders ending in `/`, and the
//! counts. A `.tar.gz` lists the `.tar` inside (7-Zip opens one layer).

use std::path::Path;

use super::media::Meta;
use super::tool::run;

const MAX: usize = 1000;

#[derive(Debug, Default, PartialEq)]
pub struct Listing {
    pub lines: Vec<String>,
    pub files: usize,
    pub folders: usize,
    pub size: u64,
}

/// `7zz l -ba -slt` output: blocks of `Key = value` lines.
pub fn parse(out: &str) -> Listing {
    let mut l = Listing::default();
    let mut entry = |path: &str, dir: bool, size: u64| {
        if path.is_empty() {
            return;
        }
        if dir {
            l.folders += 1;
        } else {
            l.files += 1;
            l.size += size;
        }
        if l.lines.len() < MAX {
            l.lines
                .push(format!("{path}{}", if dir { "/" } else { "" }));
        }
    };
    let (mut path, mut dir, mut size) = (String::new(), false, 0u64);
    for line in out.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            entry(&path, dir, size);
            (path, dir, size) = (String::new(), false, 0);
            continue;
        }
        let Some((k, v)) = line.split_once(" = ") else {
            continue;
        };
        match k {
            "Path" => path = v.to_string(),
            "Folder" => dir = v == "+",
            "Attributes" => dir |= v.starts_with('D'),
            "Size" => size = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    l
}

pub async fn list(path: &Path) -> Result<(Vec<String>, Meta), String> {
    let out = run(
        "7zz",
        &[
            "l".as_ref(),
            "-ba".as_ref(),
            "-slt".as_ref(),
            "-p".as_ref(),
            path.as_os_str(),
        ],
    )
    .await?;
    let l = parse(&String::from_utf8_lossy(&out));
    let meta = vec![
        ("Files".into(), l.files.to_string()),
        ("Folders".into(), l.folders.to_string()),
        ("Unpacked".into(), super::size(l.size)),
    ];
    Ok((l.lines, meta))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing() {
        let l = parse(
            "Path = docs\nFolder = +\nSize = 0\n\nPath = docs/a.txt\nFolder = -\nSize = 12\nAttributes = A\n\nPath = b.bin\nSize = 30\nAttributes = A -rw-r--r--\n",
        );
        assert_eq!(l.lines, ["docs/", "docs/a.txt", "b.bin"]);
        assert_eq!((l.files, l.folders, l.size), (2, 1, 42));
    }
}
