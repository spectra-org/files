use std::path::PathBuf;

use super::*;

fn paths(l: &[&str]) -> Vec<PathBuf> {
    l.iter().map(PathBuf::from).collect()
}

#[test]
fn a_copy_offers_what_nautilus_and_other_apps_read() {
    let items = offer(&paths(&["/home/me/a b.txt", "/srv/é.png"]), false);
    let get = |m: &str| String::from_utf8(items.iter().find(|(k, _)| k == m).unwrap().1.clone());
    assert_eq!(
        get("x-special/gnome-copied-files").unwrap(),
        "copy\nfile:///home/me/a%20b.txt\nfile:///srv/%C3%A9.png"
    );
    assert_eq!(
        get("text/uri-list").unwrap(),
        "file:///home/me/a%20b.txt\r\nfile:///srv/%C3%A9.png\r\n"
    );
    assert_eq!(
        get("text/plain;charset=utf-8").unwrap(),
        "/home/me/a b.txt\n/srv/é.png"
    );
    assert!(
        items
            .iter()
            .all(|(k, _)| k != "application/x-kde-cutselection")
    );
}

#[test]
fn a_cut_says_so_for_gnome_and_kde() {
    let items = offer(&paths(&["/a"]), true);
    let first = String::from_utf8(items[0].1.clone()).unwrap();
    assert_eq!(first, "cut\nfile:///a");
    assert!(
        items
            .iter()
            .any(|(k, v)| k == "application/x-kde-cutselection" && v == b"1")
    );
}

#[test]
fn what_we_offer_we_read_back() {
    let clip = FakeClipboard::default();
    clip.write(offer(&paths(&["/home/me/a b.txt", "/x/é"]), true))
        .unwrap();
    assert_eq!(
        read(&clip).unwrap(),
        Content::Files {
            paths: paths(&["/home/me/a b.txt", "/x/é"]),
            cut: true
        }
    );
}

#[test]
fn files_from_a_kde_app() {
    let clip = FakeClipboard::with(&[
        (
            "text/uri-list",
            b"# comment\r\nfile:///a/b%20c\r\nfile://localhost/d\r\n",
        ),
        ("application/x-kde-cutselection", b"1"),
    ]);
    assert_eq!(
        read(&clip).unwrap(),
        Content::Files {
            paths: paths(&["/a/b c", "/d"]),
            cut: true
        }
    );
}

#[test]
fn files_win_over_a_picture_and_text() {
    let clip = FakeClipboard::with(&[
        ("image/png", b"png"),
        ("text/plain", b"x"),
        ("text/uri-list", b"file:///a\r\n"),
    ]);
    assert!(matches!(
        read(&clip).unwrap(),
        Content::Files { cut: false, .. }
    ));
}

#[test]
fn a_picture_prefers_png() {
    let clip = FakeClipboard::with(&[
        ("image/jpeg", b"jpg"),
        ("image/png", b"png"),
        ("text/html", b"<img>"),
    ]);
    assert_eq!(
        read(&clip).unwrap(),
        Content::Image {
            ext: "png".into(),
            data: b"png".to_vec()
        }
    );
    let clip = FakeClipboard::with(&[("image/jpeg", b"jpg"), ("image/webp", b"w")]);
    assert_eq!(
        read(&clip).unwrap(),
        Content::Image {
            ext: "jpg".into(),
            data: b"jpg".to_vec()
        }
    );
    let clip = FakeClipboard::with(&[("image/x-icon", b"ico")]);
    assert!(matches!(read(&clip).unwrap(), Content::Image { .. }));
}

#[test]
fn text_only_is_text_and_nothing_is_empty() {
    let clip = FakeClipboard::with(&[("text/plain;charset=utf-8", "héllo".as_bytes())]);
    assert_eq!(read(&clip).unwrap(), Content::Text("héllo".into()));
    assert_eq!(read(&FakeClipboard::default()).unwrap(), Content::Empty);
    let clip = FakeClipboard::with(&[("text/plain", b"")]);
    assert_eq!(read(&clip).unwrap(), Content::Empty);
}

#[test]
fn files_on_a_server_are_refused() {
    let clip = FakeClipboard::with(&[("text/uri-list", b"smb://nas/x\r\n")]);
    assert_eq!(read(&clip).unwrap(), Content::Remote);
}

#[test]
fn a_broken_clipboard_is_an_error() {
    let clip = FakeClipboard::default();
    *clip.broken.lock().unwrap() = Some("no compositor".into());
    assert_eq!(read(&clip).unwrap_err(), "no compositor");
}

#[test]
fn pasted_names_carry_the_time() {
    let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 24)
        .unwrap()
        .and_hms_opt(14, 3, 12)
        .unwrap();
    assert_eq!(
        pasted_name("image", at, "png"),
        "Pasted image 2026-12-24 14-03-12.png"
    );
}
