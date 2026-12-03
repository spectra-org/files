//! A photo's EXIF basics (kamadak-exif; JPEG, TIFF, HEIF, PNG, WebP): the
//! camera, when it was taken, exposure, aperture, ISO, focal length. The
//! GPS position is never read: a preview on a shared screen or a
//! screenshot would give away where you live.

use std::path::Path;

use exif::{In, Reader, Tag};

use super::media::Meta;

pub fn basics(path: &Path) -> Meta {
    let Ok(file) = std::fs::File::open(path) else {
        return Meta::new();
    };
    let Ok(ex) = Reader::new().read_from_container(&mut std::io::BufReader::new(file)) else {
        return Meta::new();
    };
    let get = |t: Tag| {
        ex.get_field(t, In::PRIMARY)
            .map(|f| f.display_value().with_unit(&ex).to_string())
            .map(|s| s.trim_matches('"').trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let mut meta = Meta::new();
    let camera = [get(Tag::Make), get(Tag::Model)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    if !camera.is_empty() {
        meta.push(("Camera".into(), camera));
    }
    for (label, tag) in [
        ("Taken", Tag::DateTimeOriginal),
        ("Exposure", Tag::ExposureTime),
        ("Aperture", Tag::FNumber),
        ("ISO", Tag::PhotographicSensitivity),
        ("Focal length", Tag::FocalLength),
        ("Lens", Tag::LensModel),
    ] {
        if let Some(v) = get(tag) {
            meta.push((label.into(), v));
        }
    }
    meta
}

#[cfg(test)]
pub mod tests {
    use exif::experimental::Writer;
    use exif::{Field, Rational, Value};

    use super::*;

    /// A JPEG made here: SOI, an APP1 EXIF segment, EOI (enough for the
    /// reader; no picture needed).
    pub fn jpeg_with_exif(path: &Path) {
        let fields = [
            Field {
                tag: Tag::Make,
                ifd_num: In::PRIMARY,
                value: Value::Ascii(vec![b"Fujifilm".to_vec()]),
            },
            Field {
                tag: Tag::Model,
                ifd_num: In::PRIMARY,
                value: Value::Ascii(vec![b"X100V".to_vec()]),
            },
            Field {
                tag: Tag::FNumber,
                ifd_num: In::PRIMARY,
                value: Value::Rational(vec![Rational { num: 28, denom: 10 }]),
            },
            Field {
                tag: Tag::PhotographicSensitivity,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![400]),
            },
            Field {
                tag: Tag::GPSLatitude,
                ifd_num: In::PRIMARY,
                value: Value::Rational(vec![Rational { num: 52, denom: 1 }; 3]),
            },
        ];
        let mut w = Writer::new();
        for f in &fields {
            w.push_field(f);
        }
        let mut tiff = std::io::Cursor::new(Vec::new());
        w.write(&mut tiff, false).unwrap();
        let tiff = tiff.into_inner();
        let mut j = vec![0xff, 0xd8, 0xff, 0xe1];
        j.extend(((tiff.len() + 8) as u16).to_be_bytes());
        j.extend(b"Exif\0\0");
        j.extend(&tiff);
        j.extend([0xff, 0xd9]);
        std::fs::write(path, j).unwrap();
    }

    #[test]
    fn camera_and_settings_never_the_place() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("photo.jpg");
        jpeg_with_exif(&p);
        let m = basics(&p);
        assert_eq!(m[0], ("Camera".into(), "Fujifilm X100V".into()));
        assert!(
            m.iter().any(|(k, v)| k == "Aperture" && v.contains("2.8")),
            "{m:?}"
        );
        assert!(m.iter().any(|(k, v)| k == "ISO" && v == "400"), "{m:?}");
        assert!(!format!("{m:?}").contains("52"), "{m:?}");
        assert!(basics(&t.path().join("none.jpg")).is_empty());
    }
}
