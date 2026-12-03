//! The `.trashinfo` file: `Path=` percent-encoded (RFC 2396, `/` kept),
//! `DeletionDate=` local time without a zone (the spec's format).

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub fn encode_path(p: &Path) -> String {
    let mut out = String::new();
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn info_text(original: &Path, date: &str) -> String {
    format!(
        "[Trash Info]\nPath={}\nDeletionDate={date}\n",
        encode_path(original)
    )
}
