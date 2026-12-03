//! Text: the first 64 kB as lines (JSON pretty-printed), highlighted when a
//! grammar knows it; a file that is not text gets the card.

use std::io::Read;
use std::path::Path;

use spectra_files_core::protocol::Preview;

use crate::fs::Entry;

const TEXT_BYTES: usize = 64 * 1024;
const MAX_LINES: usize = 1000;

fn is_text_mime(m: &str) -> bool {
    m.starts_with("text/")
        || matches!(
            m,
            "application/json"
                | "application/javascript"
                | "application/toml"
                | "application/x-sh"
                | "application/xml"
                | "application/x-yaml"
                | "inode/empty"
        )
}

pub fn read(path: &Path, e: &Entry, mime: &str) -> Preview {
    let mut buf = Vec::with_capacity(TEXT_BYTES);
    if let Err(err) =
        std::fs::File::open(path).and_then(|f| f.take(TEXT_BYTES as u64).read_to_end(&mut buf))
    {
        return Preview {
            path: path.to_string_lossy().into_owned(),
            kind: "error".into(),
            mime: mime.into(),
            error: err.to_string(),
            ..Default::default()
        };
    }
    let text = match std::str::from_utf8(&buf) {
        Ok(t) => t.to_string(),
        // Cut in the middle of a character at the 64 kB end.
        Err(u) if u.error_len().is_none() => {
            String::from_utf8_lossy(&buf[..u.valid_up_to()]).into()
        }
        Err(_) => return super::card(path, e, mime, Vec::new(), ""),
    };
    if !is_text_mime(mime) && mime != "application/octet-stream" && !text.is_ascii() {
        return super::card(path, e, mime, Vec::new(), "");
    }
    let text = if mime == "application/json" {
        serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
            .unwrap_or(text)
    } else {
        text
    };
    let lines: Vec<String> = text
        .lines()
        .take(MAX_LINES)
        .map(|l| l.replace('\t', "  "))
        .collect();
    let tokens = super::code::highlight(&e.ext().to_ascii_lowercase(), &lines).unwrap_or_default();
    Preview {
        path: path.to_string_lossy().into_owned(),
        kind: "text".into(),
        mime: mime.into(),
        lines,
        tokens,
        ..Default::default()
    }
}
