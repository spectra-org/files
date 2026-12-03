//! A file's mime type, by name first (`mime_guess`), else a look at its
//! first bytes; folders are `folder/directory` (yazi's rules say `folder/*`).
//! `file(1)` as yazi uses comes later; the name is enough for the rules.

use std::io::Read;
use std::path::Path;

use super::Entry;

pub fn mime_of(path: &Path, e: &Entry) -> String {
    if e.dir {
        return "folder/directory".into();
    }
    if e.size == 0 && e.mode & 0o170000 == 0o100000 {
        return "inode/empty".into();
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
        "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" => "archive",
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
