//! What a copy offers and how a paste reads the clipboard (Nautilus'
//! formats, which GTK, Qt and Electron apps understand too).

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use super::{Clipboard, Items};

const GNOME: &str = "x-special/gnome-copied-files";
const URIS: &str = "text/uri-list";
const KDE_CUT: &str = "application/x-kde-cutselection";
const TEXTS: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
/// Pictures, best first (png keeps everything a screenshot has).
const IMAGES: [(&str, &str); 8] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/webp", "webp"),
    ("image/avif", "avif"),
    ("image/gif", "gif"),
    ("image/bmp", "bmp"),
    ("image/tiff", "tiff"),
    ("image/svg+xml", "svg"),
];

/// What the clipboard holds, as a paste uses it.
#[derive(Debug, PartialEq)]
pub enum Content {
    /// Files to copy (or move: `cut`).
    Files {
        paths: Vec<PathBuf>,
        cut: bool,
    },
    Image {
        ext: String,
        data: Vec<u8>,
    },
    Text(String),
    /// Files on a server or another computer.
    Remote,
    /// Nothing a paste can use.
    Empty,
}

fn uri(p: &std::path::Path) -> String {
    format!("file://{}", crate::trash::encode_path(p))
}

/// The types a copy (`cut`: a cut) of these files offers: Nautilus' and
/// the URI list for other apps, the paths as plain text for terminals.
pub fn offer(paths: &[PathBuf], cut: bool) -> Items {
    let uris: Vec<String> = paths.iter().map(|p| uri(p)).collect();
    let gnome = format!("{}\n{}", if cut { "cut" } else { "copy" }, uris.join("\n"));
    let list: String = uris.iter().map(|u| format!("{u}\r\n")).collect();
    let text = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let mut items = vec![
        (GNOME.to_string(), gnome.into_bytes()),
        (URIS.to_string(), list.into_bytes()),
    ];
    if cut {
        items.push((KDE_CUT.to_string(), b"1".to_vec()));
    }
    items.push(("text/plain;charset=utf-8".into(), text.clone().into_bytes()));
    items.push(("text/plain".into(), text.into_bytes()));
    items
}

/// The local files of `file://` lines; `None` when there are lines but
/// none is a file on this computer.
fn files(lines: &str) -> Option<Vec<PathBuf>> {
    let mut seen = false;
    let mut out = Vec::new();
    for l in lines
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        seen = true;
        let Some(rest) = l.strip_prefix("file://") else {
            continue;
        };
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        if rest.starts_with('/') {
            out.push(PathBuf::from(OsString::from_vec(
                crate::trash::decode_path(rest),
            )));
        }
    }
    (!seen || !out.is_empty()).then_some(out)
}

fn text_of(clip: &dyn Clipboard, types: &[String]) -> Result<Option<String>, String> {
    let Some(t) = TEXTS.iter().find(|t| types.iter().any(|x| x == **t)) else {
        return Ok(None);
    };
    let s = String::from_utf8_lossy(&clip.read(t)?).into_owned();
    Ok((!s.is_empty()).then_some(s))
}

/// The picture type to take (png first), with its file extension.
fn image_type(types: &[String]) -> Option<(String, String)> {
    for (m, e) in IMAGES {
        if types.iter().any(|t| t == m) {
            return Some((m.into(), e.into()));
        }
    }
    let m = types.iter().find(|t| t.starts_with("image/"))?;
    let ext = mime_guess::get_mime_extensions_str(m)
        .and_then(|e| e.first())
        .map_or("img", |e| e);
    Some((m.clone(), ext.into()))
}

/// What a paste does with the clipboard: files first (from Files or any
/// file manager), then a picture, then text.
pub fn read(clip: &dyn Clipboard) -> Result<Content, String> {
    let types = clip.types()?;
    if types.iter().any(|t| t == GNOME) {
        let text = String::from_utf8_lossy(&clip.read(GNOME)?).into_owned();
        let (head, rest) = text.split_once('\n').unwrap_or((&text, ""));
        let cut = head.trim() == "cut";
        // A lone first line may already be a uri (some apps leave out the action).
        let body = if head.trim_start().starts_with("file://") {
            text.as_str()
        } else {
            rest
        };
        match files(body) {
            Some(paths) if !paths.is_empty() => return Ok(Content::Files { paths, cut }),
            None => return Ok(Content::Remote),
            _ => {}
        }
    }
    if types.iter().any(|t| t == URIS) {
        let text = String::from_utf8_lossy(&clip.read(URIS)?).into_owned();
        let cut = types.iter().any(|t| t == KDE_CUT) && clip.read(KDE_CUT).is_ok_and(|v| v == b"1");
        match files(&text) {
            Some(paths) if !paths.is_empty() => return Ok(Content::Files { paths, cut }),
            None => return Ok(Content::Remote),
            _ => {}
        }
    }
    if let Some((mime, ext)) = image_type(&types) {
        return Ok(Content::Image {
            ext,
            data: clip.read(&mime)?,
        });
    }
    Ok(text_of(clip, &types)?.map_or(Content::Empty, Content::Text))
}

/// "Pasted image 2026-12-24 14-03-12.png": the time keeps screenshots
/// pasted one after another apart (no `:`, which some file systems refuse).
pub fn pasted_name(what: &str, at: chrono::NaiveDateTime, ext: &str) -> String {
    format!("Pasted {what} {}.{ext}", at.format("%Y-%m-%d %H-%M-%S"))
}
