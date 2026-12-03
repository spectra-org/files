//! Every preview type from sample files made here (no binaries in git).
//! A tool that is not installed skips its case (the dev shell and the
//! flake's test check have them all).

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

fn job(dir: &Path, name: &str) -> Job {
    let path = dir.join(name);
    Job {
        entry: crate::fs::stat(&path).unwrap(),
        picture: dir.join(format!("{name}.preview.png")),
        path,
    }
}

fn made(dir: &Path, name: &str, tool: &str, args: &[&str]) -> Option<Job> {
    if !installed(tool) {
        eprintln!("skipped {name}: no {tool}");
        return None;
    }
    let ok = Command::new(tool)
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "{tool} {args:?}");
    Some(job(dir, name))
}

fn has(p: &Preview, label: &str) -> bool {
    p.meta.iter().any(|(k, _)| k == label)
}

fn png(p: &Preview) -> bool {
    std::fs::read(&p.image).is_ok_and(|b| b.starts_with(b"\x89PNG"))
}

/// A one-page PDF written by hand (with its xref offsets).
pub fn pdf(path: &Path) {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
        "<< /Length 44 >>\nstream\nBT /F1 24 Tf 40 100 Td (Hello PDF) Tj ET\nendstream",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ];
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for o in offsets {
        out += &format!("{o:010} 00000 n \n");
    }
    out += &format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    );
    std::fs::write(path, out).unwrap();
}

pub const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80"><rect width="120" height="80" fill="#8aadf4"/><circle cx="60" cy="40" r="25" fill="#eed49f"/></svg>"##;

pub const CODE: &str =
    "// The answer.\nfn main() {\n    let answer = 42;\n    println!(\"{answer}\");\n}\n";

fn run(j: Job) -> Preview {
    spectra_rt::block_on(make(j))
}

#[test]
fn text_code_empty_and_the_card() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("main.rs"), CODE).unwrap();
    let p = run(job(d, "main.rs"));
    assert_eq!(p.kind, "text");
    assert_eq!(p.lines.len(), 5);
    assert!(
        p.tokens[1].iter().any(|r| r.0 == "keyword"),
        "{:?}",
        p.tokens
    );
    std::fs::write(d.join("notes.txt"), "plain\twords").unwrap();
    let p = run(job(d, "notes.txt"));
    assert_eq!(
        (p.kind.as_str(), p.lines[0].as_str()),
        ("text", "plain  words")
    );
    assert!(p.tokens.is_empty());
    std::fs::write(d.join("x.json"), br#"{"a":[1,2]}"#).unwrap();
    assert_eq!(run(job(d, "x.json")).lines.len(), 6);
    std::fs::write(d.join("e.txt"), "").unwrap();
    assert_eq!(run(job(d, "e.txt")).kind, "empty");
    std::fs::write(d.join("blob.bin"), [0u8, 159, 146, 150, 255, 1, 2]).unwrap();
    let p = run(job(d, "blob.bin"));
    assert_eq!(p.kind, "file");
    assert!(
        has(&p, "Type") && has(&p, "Size") && has(&p, "Mime"),
        "{:?}",
        p.meta
    );
    std::fs::write(d.join("Sans.ttf"), b"\0\x01\0\0 not a real font").unwrap();
    assert_eq!(run(job(d, "Sans.ttf")).kind, "font");
}

#[test]
fn photo_with_exif() {
    let t = tempfile::tempdir().unwrap();
    super::exif::tests::jpeg_with_exif(&t.path().join("photo.jpg"));
    let p = run(job(t.path(), "photo.jpg"));
    assert_eq!(p.kind, "image");
    assert_eq!(PathBuf::from(&p.image), t.path().join("photo.jpg"));
    assert!(has(&p, "Camera"), "{:?}", p.meta);
    std::fs::write(
        t.path().join("dot.png"),
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x84\0\0\x02\x58\x08\x06\0\0\0",
    )
    .unwrap();
    let p = run(job(t.path(), "dot.png"));
    assert_eq!(
        p.meta[0],
        ("Dimensions".into(), "900 × 600".into()),
        "the real size, not the decoded one"
    );
}

#[test]
fn a_tool_that_fails_says_so_on_the_card() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join("clip.mp4"), b"not a video").unwrap();
    let p = run(job(t.path(), "clip.mp4"));
    assert_eq!(p.kind, "file");
    assert!(has(&p, "Preview"), "{:?}", p.meta);
}

#[test]
fn video_pdf_archive_svg_heic_avif() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    if let Some(j) = made(
        d,
        "clip.mp4",
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=10",
            "-t",
            "3",
            "-pix_fmt",
            "yuv420p",
            "clip.mp4",
        ],
    ) {
        let p = run(j);
        assert_eq!(p.kind, "video", "{:?}", p.meta);
        assert!(png(&p));
        assert!(
            p.meta.contains(&("Resolution".into(), "320 × 240".into())),
            "{:?}",
            p.meta
        );
        assert!(
            p.meta.contains(&("Duration".into(), "0:03".into())),
            "{:?}",
            p.meta
        );
    }
    pdf(&d.join("doc.pdf"));
    if installed("pdftoppm") {
        let p = run(job(d, "doc.pdf"));
        assert_eq!(p.kind, "pdf", "{:?}", p.meta);
        assert!(png(&p));
        assert!(
            p.meta.contains(&("Pages".into(), "1".into())),
            "{:?}",
            p.meta
        );
    }
    std::fs::create_dir_all(d.join("in/docs")).unwrap();
    std::fs::write(d.join("in/docs/a.txt"), "aaaa").unwrap();
    std::fs::write(d.join("in/b.txt"), "bb").unwrap();
    if let Some(j) = made(
        d,
        "pack.zip",
        "7zz",
        &["a", "-bd", "-bso0", "pack.zip", "./in/*"],
    ) {
        let p = run(j);
        assert_eq!(p.kind, "archive", "{:?}", p.meta);
        assert!(p.lines.contains(&"docs/".to_string()), "{:?}", p.lines);
        assert!(p.lines.contains(&"docs/a.txt".to_string()), "{:?}", p.lines);
        assert!(
            p.meta.contains(&("Files".into(), "2".into())),
            "{:?}",
            p.meta
        );
    }
    std::fs::write(d.join("logo.svg"), SVG).unwrap();
    if installed("resvg") {
        let p = run(job(d, "logo.svg"));
        assert_eq!(p.kind, "image");
        assert!(png(&p));
    }
    for ext in ["heic", "avif"] {
        let name = format!("pic.{ext}");
        if let Some(j) = made(
            d,
            &name,
            "magick",
            &["-size", "64x48", "gradient:blue-yellow", &name],
        ) {
            let p = run(j);
            assert_eq!(p.kind, "image", "{ext}: {:?}", p.meta);
            assert!(png(&p), "{ext}");
        }
    }
}

#[test]
fn a_missing_tool_is_named() {
    let r = spectra_rt::block_on(tool::run("spectra-no-such-tool", &["x"]));
    assert_eq!(r, Err("needs spectra-no-such-tool".to_string()));
}
