//! The preview of a file (153): text and code (highlighted), images (Qt
//! reads them; EXIF basics here), SVG, HEIC, AVIF, JXL and TIFF as PNG,
//! a video's frame with its length and size, a PDF's first page, an
//! archive's listing, a font (the window draws a sample), audio facts, and
//! for anything else a card with its type, size and mime: never an empty
//! pane. `make` runs off the service's loop (`service::previews`: one job
//! per hovered file, dropped when the cursor moves on, cached by path,
//! mtime and size); pictures go to the service's runtime dir.

mod archive;
mod cache;
mod code;
mod exif;
mod media;
mod text;
mod tool;

use std::path::{Path, PathBuf};

use spectra_files_core::protocol::Preview;

use crate::fs::{self, Entry};

pub use cache::{Cache, Key};
pub use tool::installed;

/// What Qt reads itself.
const QT_IMAGES: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico"];
const CONVERT: [&str; 6] = ["heic", "heif", "avif", "jxl", "tif", "tiff"];
const VIDEOS: [&str; 10] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "mpg", "mpeg", "wmv", "flv",
];
const ARCHIVES: [&str; 21] = [
    "zip", "7z", "tar", "gz", "tgz", "xz", "txz", "bz2", "tbz2", "zst", "tzst", "rar", "iso",
    "jar", "apk", "deb", "rpm", "cab", "lz4", "lzma", "cpio",
];
const FONTS: [&str; 5] = ["ttf", "otf", "woff", "woff2", "ttc"];

/// What a preview job knows: the file, and where its picture goes.
#[derive(Clone, Debug)]
pub struct Job {
    pub path: PathBuf,
    pub entry: Entry,
    pub picture: PathBuf,
}

/// `4.1 MB` (as the window's `F.size`).
pub fn size(b: u64) -> String {
    let u = ["B", "kB", "MB", "GB", "TB"];
    let (mut v, mut i) = (b as f64, 0);
    while v >= 1000.0 && i < u.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    match i {
        0 => format!("{b} B"),
        _ if v < 10.0 => format!("{v:.1} {}", u[i]),
        _ => format!("{v:.0} {}", u[i]),
    }
}

fn type_name(e: &Entry) -> &'static str {
    match fs::kind_of(e) {
        "image" => "Image",
        "video" => "Video",
        "audio" => "Audio",
        "archive" => "Archive",
        "pdf" => "PDF document",
        "doc" => "Document",
        "font" => "Font",
        "exec" => "Program",
        "code" => "Source code",
        "text" => "Text",
        _ => "File",
    }
}

/// The card for anything without a better preview: type, size, mime, and
/// what else is known (`why`: why there is no picture).
pub fn card(
    path: &Path,
    e: &Entry,
    mime: &str,
    mut meta: Vec<(String, String)>,
    why: &str,
) -> Preview {
    let mut all = vec![
        ("Type".to_string(), type_name(e).to_string()),
        ("Size".to_string(), size(e.size)),
        ("Mime".to_string(), mime.to_string()),
    ];
    all.append(&mut meta);
    if !why.is_empty() {
        all.push(("Preview".into(), why.into()));
    }
    Preview {
        path: path.to_string_lossy().into_owned(),
        kind: "file".into(),
        mime: mime.into(),
        meta: all,
        ..Default::default()
    }
}

/// A picture made by a tool, or the card saying why not.
fn pictured(
    j: &Job,
    mime: &str,
    kind: &str,
    made: Result<Vec<(String, String)>, String>,
) -> Preview {
    match made {
        Ok(meta) if j.picture.exists() => Preview {
            path: j.path.to_string_lossy().into_owned(),
            kind: kind.into(),
            mime: mime.into(),
            image: j.picture.to_string_lossy().into_owned(),
            meta,
            ..Default::default()
        },
        Ok(meta) => card(&j.path, &j.entry, mime, meta, "no picture"),
        Err(why) => card(&j.path, &j.entry, mime, Vec::new(), &why),
    }
}

/// The preview of a file (not a folder).
pub async fn make(j: Job) -> Preview {
    let (path, e) = (&j.path, &j.entry);
    let mime = fs::mime_of(path, e);
    let ext = e.ext().to_ascii_lowercase();
    let ext = ext.as_str();
    if e.size == 0 {
        return Preview {
            path: path.to_string_lossy().into_owned(),
            kind: "empty".into(),
            mime,
            ..Default::default()
        };
    }
    if QT_IMAGES.contains(&ext) {
        let p = path.clone();
        // The real size (the window decodes it scaled), then EXIF.
        let meta = spectra_rt::spawn_blocking(move || {
            let mut m: Vec<(String, String)> = imagesize::size(&p)
                .map(|s| vec![("Dimensions".into(), format!("{} × {}", s.width, s.height))])
                .unwrap_or_default();
            m.extend(exif::basics(&p));
            m
        })
        .await
        .unwrap_or_default();
        return Preview {
            path: path.to_string_lossy().into_owned(),
            kind: "image".into(),
            mime,
            image: path.to_string_lossy().into_owned(),
            meta,
            ..Default::default()
        };
    }
    if ext == "svg" {
        return pictured(&j, &mime, "image", media::svg(path, &j.picture).await);
    }
    if CONVERT.contains(&ext) {
        let made = media::convert(path, &j.picture).await.map(|mut m| {
            m.extend(exif::basics(path));
            m
        });
        return pictured(&j, &mime, "image", made);
    }
    if VIDEOS.contains(&ext) || mime.starts_with("video/") {
        return pictured(&j, &mime, "video", media::video(path, &j.picture).await);
    }
    if ext == "pdf" || mime == "application/pdf" {
        return pictured(&j, &mime, "pdf", media::pdf(path, &j.picture).await);
    }
    if ARCHIVES.contains(&ext) {
        return match archive::list(path).await {
            Ok((lines, meta)) => Preview {
                path: path.to_string_lossy().into_owned(),
                kind: "archive".into(),
                mime,
                lines,
                meta,
                ..Default::default()
            },
            Err(why) => card(path, e, &mime, Vec::new(), &why),
        };
    }
    if FONTS.contains(&ext) {
        return Preview {
            path: path.to_string_lossy().into_owned(),
            kind: "font".into(),
            mime: mime.clone(),
            meta: vec![
                ("Type".into(), "Font".into()),
                ("Size".into(), size(e.size)),
            ],
            ..Default::default()
        };
    }
    if mime.starts_with("audio/") {
        return match media::audio(path).await {
            Ok(meta) => card(path, e, &mime, meta, ""),
            Err(why) => card(path, e, &mime, Vec::new(), &why),
        };
    }
    let (p, e2, m) = (path.clone(), e.clone(), mime.clone());
    spectra_rt::spawn_blocking(move || text::read(&p, &e2, &m))
        .await
        .unwrap_or_else(|_| card(path, e, &mime, Vec::new(), "could not read it"))
}

#[cfg(test)]
mod tests;
