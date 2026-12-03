//! Pictures made from files: a video's frame (ffmpeg) with its length and
//! size (ffprobe), an audio file's facts, a PDF's first page (pdftoppm)
//! and page count (pdfinfo), an SVG (resvg), HEIC, AVIF, JXL or TIFF
//! (magick). Each writes one PNG to `out`.

use std::path::Path;

use serde::Deserialize;

use super::tool::run;

/// The longest side of a made picture, in pixels.
pub const SIDE: u32 = 1200;

pub type Meta = Vec<(String, String)>;

#[derive(Deserialize, Default)]
struct Probe {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
}

#[derive(Deserialize, Default)]
struct Stream {
    #[serde(default)]
    codec_type: String,
    #[serde(default)]
    codec_name: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
}

#[derive(Deserialize, Default)]
struct Format {
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    bit_rate: Option<String>,
}

/// `1:02:03`, `4:05`.
pub fn duration(secs: f64) -> String {
    let s = secs.round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// ffprobe's JSON as facts, and the length in seconds.
pub fn probe_meta(json: &[u8]) -> (Meta, f64) {
    let p: Probe = serde_json::from_slice(json).unwrap_or_default();
    let secs = p
        .format
        .duration
        .as_deref()
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0);
    let mut meta = Meta::new();
    if secs > 0.0 {
        meta.push(("Duration".into(), duration(secs)));
    }
    if let Some(v) = p.streams.iter().find(|s| s.codec_type == "video") {
        if v.width > 0 {
            meta.push(("Resolution".into(), format!("{} × {}", v.width, v.height)));
        }
        meta.push(("Video".into(), v.codec_name.clone()));
    }
    if let Some(a) = p.streams.iter().find(|s| s.codec_type == "audio") {
        meta.push(("Audio".into(), a.codec_name.clone()));
    }
    if let Some(b) = p
        .format
        .bit_rate
        .as_deref()
        .and_then(|b| b.parse::<u64>().ok())
    {
        meta.push(("Bitrate".into(), format!("{} kb/s", b / 1000)));
    }
    (meta, secs)
}

async fn ffprobe(path: &Path) -> Result<(Meta, f64), String> {
    let json = run(
        "ffprobe",
        &[
            "-v".as_ref(),
            "error".as_ref(),
            "-print_format".as_ref(),
            "json".as_ref(),
            "-show_format".as_ref(),
            "-show_streams".as_ref(),
            path.as_os_str(),
        ],
    )
    .await?;
    Ok(probe_meta(&json))
}

/// A frame a tenth in (past a black first frame), and the facts.
pub async fn video(path: &Path, out: &Path) -> Result<Meta, String> {
    let (meta, secs) = ffprobe(path).await?;
    let at = format!("{:.2}", secs * 0.1);
    let scale = format!("scale='min({SIDE},iw)':-2");
    run(
        "ffmpeg",
        &[
            "-v".as_ref(),
            "error".as_ref(),
            "-nostdin".as_ref(),
            "-ss".as_ref(),
            at.as_ref(),
            "-i".as_ref(),
            path.as_os_str(),
            "-frames:v".as_ref(),
            "1".as_ref(),
            "-vf".as_ref(),
            scale.as_ref(),
            "-y".as_ref(),
            out.as_os_str(),
        ],
    )
    .await?;
    Ok(meta)
}

pub async fn audio(path: &Path) -> Result<Meta, String> {
    Ok(ffprobe(path).await?.0)
}

/// `pdfinfo`'s page count and size.
pub fn pdf_meta(info: &str) -> Meta {
    let mut meta = Meta::new();
    for l in info.lines() {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let v = v.trim();
        match k {
            "Pages" => meta.push(("Pages".into(), v.into())),
            "Page size" => meta.push((
                "Page size".into(),
                v.split(" pts").next().unwrap_or(v).replace(" x ", " × ") + " pt",
            )),
            _ => {}
        }
    }
    meta
}

pub async fn pdf(path: &Path, out: &Path) -> Result<Meta, String> {
    let prefix = out.with_extension("");
    let side = SIDE.to_string();
    run(
        "pdftoppm",
        &[
            "-png".as_ref(),
            "-f".as_ref(),
            "1".as_ref(),
            "-l".as_ref(),
            "1".as_ref(),
            "-singlefile".as_ref(),
            "-scale-to".as_ref(),
            side.as_ref(),
            path.as_os_str(),
            prefix.as_os_str(),
        ],
    )
    .await?;
    let info = run("pdfinfo", &[path.as_os_str()])
        .await
        .unwrap_or_default();
    Ok(pdf_meta(&String::from_utf8_lossy(&info)))
}

pub async fn svg(path: &Path, out: &Path) -> Result<Meta, String> {
    let side = SIDE.to_string();
    run(
        "resvg",
        &[
            "-w".as_ref(),
            side.as_ref(),
            path.as_os_str(),
            out.as_os_str(),
        ],
    )
    .await?;
    Ok(Meta::new())
}

/// HEIC, AVIF, JXL, TIFF: what Qt can't read, as PNG (its first frame,
/// turned upright).
pub async fn convert(path: &Path, out: &Path) -> Result<Meta, String> {
    let mut first = path.as_os_str().to_owned();
    first.push("[0]");
    let resize = format!("{SIDE}x{SIDE}>");
    let mut png = std::ffi::OsString::from("png:");
    png.push(out.as_os_str());
    run(
        "magick",
        &[
            first.as_os_str(),
            "-auto-orient".as_ref(),
            "-resize".as_ref(),
            resize.as_ref(),
            png.as_os_str(),
        ],
    )
    .await?;
    Ok(Meta::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts() {
        let (m, s) = probe_meta(
            br#"{"streams":[{"codec_type":"video","codec_name":"h264","width":1920,"height":1080},{"codec_type":"audio","codec_name":"aac"}],"format":{"duration":"3725.4","bit_rate":"8000000"}}"#,
        );
        assert_eq!(s, 3725.4);
        assert_eq!(
            m,
            [
                ("Duration", "1:02:05"),
                ("Resolution", "1920 × 1080"),
                ("Video", "h264"),
                ("Audio", "aac"),
                ("Bitrate", "8000 kb/s"),
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
        );
        assert_eq!(duration(65.0), "1:05");
        let p =
            pdf_meta("Title: x\nPages:           12\nPage size:       595.276 x 841.89 pts (A4)\n");
        assert_eq!(
            p,
            [("Pages", "12"), ("Page size", "595.276 × 841.89 pt")]
                .map(|(a, b)| (a.to_string(), b.to_string()))
        );
    }
}
