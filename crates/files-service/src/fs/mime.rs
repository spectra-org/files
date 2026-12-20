//! A file's mime type, by name first (`mime_guess`), else a look at its
//! first bytes; folders are `folder/directory` (yazi's rules say `folder/*`).
//! `file(1)` as yazi uses comes later; the name is enough for the rules.

use std::io::Read;
use std::path::Path;

use super::Entry;

/// Archives whose type by name (mime_guess) is not what `file(1)` says
/// and yazi's rules expect (`.rar` is `x-rar`, `.zst` has none).
fn archive_by_name(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "rar" | "cbr" => "application/x-rar",
        "cbz" => "application/zip",
        "tgz" => "application/gzip",
        "txz" => "application/x-xz",
        "tbz" | "tbz2" => "application/x-bzip2",
        "zst" | "tzst" => "application/zstd",
        "lzma" => "application/x-lzma",
        "cab" => "application/vnd.ms-cab-compressed",
        "xar" => "application/x-xar",
        "iso" => "application/x-iso9660-image",
        "deb" => "application/vnd.debian.binary-package",
        "rpm" => "application/x-rpm",
        _ => return None,
    })
}

pub fn mime_of(path: &Path, e: &Entry) -> String {
    if e.dir {
        return "folder/directory".into();
    }
    if e.size == 0 && e.mode & 0o170000 == 0o100000 {
        return "inode/empty".into();
    }
    if let Some(m) = archive_by_name(path) {
        return m.into();
    }
    if let Some(m) = mime_guess::from_path(path).first() {
        return m.essence_str().to_string();
    }
    // A server's file is not opened for its type (each read is a round trip).
    if crate::places::remote::is_remote(path) {
        return "application/octet-stream".into();
    }
    let mut buf = [0u8; 512];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    if n > 0 && std::str::from_utf8(&buf[..n]).is_ok() {
        "text/plain".into()
    } else {
        "application/octet-stream".into()
    }
}

/// The icon's kind, by extension (what a row shows; no disk access).
pub fn kind_of(e: &Entry) -> &'static str {
    if e.dir {
        return "folder";
    }
    let ext = e.ext().to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "heic" | "jxl"
        | "tif" | "tiff" | "ico" => "image",
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => "video",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => "audio",
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" | "txz" | "tbz2"
        | "lzma" | "cab" | "cpio" | "iso" | "cbz" | "cbr" => "archive",
        "pdf" => "pdf",
        "md" | "txt" | "rst" | "org" | "log" => "text",
        "rs" | "qml" | "js" | "ts" | "py" | "nix" | "c" | "h" | "cpp" | "go" | "java" | "sh"
        | "toml" | "json" | "yaml" | "yml" | "html" | "css" | "lua" | "fish" => "code",
        "doc" | "docx" | "odt" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" => "doc",
        "ttf" | "otf" | "woff" | "woff2" => "font",
        _ if e.mode & 0o111 != 0 && e.mode & 0o170000 == 0o100000 => "exec",
        _ => "file",
    }
}

/// Types that name the same files (an app may ask for either).
const ALIASES: &[&[&str]] = &[
    &["text/calendar", "text/x-vcalendar", "application/ics"],
    &["text/vcard", "text/x-vcard", "text/directory"],
];

/// Every type a file may have, for a pick's filter: all `mime_guess` knows
/// for its name (not only the first), what `mime_of` says, and their aliases.
pub fn mimes_of(path: &Path, e: &Entry) -> Vec<String> {
    let mut all = vec![mime_of(path, e)];
    if !e.dir {
        for m in mime_guess::from_path(path).iter() {
            all.push(m.essence_str().to_string());
        }
    }
    for group in ALIASES {
        if all.iter().any(|m| group.contains(&m.as_str())) {
            all.extend(group.iter().map(|m| m.to_string()));
        }
    }
    all.sort();
    all.dedup();
    all
}
