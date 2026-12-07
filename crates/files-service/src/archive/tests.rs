use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;

use super::sevenzip::last_percent;
use super::*;
use crate::ops::{Ctl, unique_as};
use crate::places::Secret;
use crate::roots::Roots;
use crate::undo::Rec;

fn installed() -> bool {
    Command::new("7zz")
        .arg("i")
        .stdout(std::process::Stdio::null())
        .status()
        .is_ok()
}

/// An archive made by 7zz in `dir` from `what` (paths under `dir/in`).
fn pack(dir: &Path, name: &str, args: &[&str], what: &[&str]) {
    let ok = Command::new("7zz")
        .args(["a", "-bso0", "-bsp0"])
        .args(args)
        .arg(dir.join(name))
        .args(what)
        .current_dir(dir.join("in"))
        .stdin(std::process::Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "7zz a {name}");
}

/// `dir/in` with `a.txt`, `docs/b.txt`, and `out/` to extract into.
fn fixture() -> Option<tempfile::TempDir> {
    if !installed() {
        eprintln!("skipped: no 7zz");
        return None;
    }
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir_all(d.join("in/docs")).unwrap();
    std::fs::create_dir_all(d.join("out")).unwrap();
    std::fs::write(d.join("in/a.txt"), "alpha").unwrap();
    std::fs::write(d.join("in/docs/b.txt"), "beta").unwrap();
    Some(t)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn no_password(_: bool) -> Option<Secret> {
    panic!("no password should be asked")
}

/// Extracts `archive` (in `d`) into `d/out` without a password.
fn run(d: &Path, archive: &str, ctl: &Ctl) -> Result<Option<PathBuf>, String> {
    let mut ask = no_password;
    extract(
        &d.join(archive),
        &d.join("out"),
        ctl,
        &Roots::all(),
        &mut ask,
        true,
    )
}

#[test]
fn trims_archive_extensions_as_yazi() {
    assert_eq!(trim_ext("photos.zip"), "photos");
    assert_eq!(trim_ext("src.tar.gz"), "src");
    assert_eq!(trim_ext("x.TAR.XZ"), "x");
    assert_eq!(trim_ext("v1.2.zip"), "v1.2");
    assert_eq!(trim_ext("notes.txt"), "notes.txt");
    assert_eq!(trim_ext("noext"), "noext");
    // Nothing would be left: kept.
    assert_eq!(trim_ext(".zip"), ".zip");
}

#[test]
fn knows_yazis_extract_opener() {
    assert!(is_extract("ya pub extract --list %s"));
    assert!(is_extract("  ya pub extract %s"));
    assert!(!is_extract("7zz x -y %s"));
    assert!(!is_extract("ya emit download %S"));
}

#[test]
fn unique_names_as_yazi_for_files_and_folders() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("a.txt"), "").unwrap();
    std::fs::create_dir(d.join("pics.d")).unwrap();
    assert_eq!(unique_as(&d.join("a.txt"), false), d.join("a_1.txt"));
    assert_eq!(unique_as(&d.join("pics.d"), true), d.join("pics.d_1"));
    // A new folder named as an existing file: `_N` at the end.
    assert_eq!(unique_as(&d.join("a.txt"), true), d.join("a.txt_1"));
    assert_eq!(unique_as(&d.join("free"), true), d.join("free"));
}

#[test]
fn reads_7zips_progress() {
    assert_eq!(last_percent("  0%\u{8}\u{8}\u{8}\u{8} 42% 3"), Some(42));
    assert_eq!(last_percent("  7% 1 - a.txt"), Some(7));
    assert_eq!(last_percent("Everything is Ok"), None);
}

#[test]
fn several_items_go_into_a_folder_named_after_the_archive() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "photos.zip", &[], &["a.txt", "docs"]);
    let ctl = Ctl::default();
    let made = run(d, "photos.zip", &ctl).unwrap().unwrap();
    assert_eq!(made, d.join("out/photos"));
    assert_eq!(names(&d.join("out")), ["photos"], "no temp folder left");
    assert_eq!(
        std::fs::read_to_string(d.join("out/photos/docs/b.txt")).unwrap(),
        "beta"
    );
    let recs = ctl.recs.lock().unwrap();
    assert!(
        matches!(recs.as_slice(), [Rec::Made { path, .. }] if *path == made),
        "{recs:?}"
    );
}

#[test]
fn a_single_item_moves_up_and_taken_names_get_a_number() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "docs.7z", &[], &["docs"]);
    pack(d, "one.zip", &[], &["a.txt"]);
    let ctl = Ctl::default();
    assert_eq!(run(d, "docs.7z", &ctl).unwrap(), Some(d.join("out/docs")));
    assert_eq!(names(&d.join("out/docs")), ["b.txt"], "not nested");
    // Again: the folder's name is taken.
    assert_eq!(run(d, "docs.7z", &ctl).unwrap(), Some(d.join("out/docs_1")));
    assert_eq!(run(d, "one.zip", &ctl).unwrap(), Some(d.join("out/a.txt")));
    assert_eq!(
        run(d, "one.zip", &ctl).unwrap(),
        Some(d.join("out/a_1.txt"))
    );
    assert_eq!(
        names(&d.join("out")),
        ["a.txt", "a_1.txt", "docs", "docs_1"]
    );
}

#[test]
fn a_compressed_tar_is_unpacked_in_turn() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    let ok = Command::new("tar")
        .args(["czf"])
        .arg(d.join("src.tar.gz"))
        .args(["a.txt", "docs"])
        .current_dir(d.join("in"))
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let ctl = Ctl::default();
    let made = run(d, "src.tar.gz", &ctl).unwrap().unwrap();
    assert_eq!(made, d.join("out/src"));
    assert_eq!(names(&d.join("out")), ["src"], "no .tar, no temp folder");
    assert_eq!(names(&made), ["a.txt", "docs"]);
}

#[test]
fn asks_the_password_again_while_it_is_wrong() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "enc.zip", &["-psecret"], &["a.txt", "docs"]);
    let mut asked = Vec::new();
    let mut answers = vec!["secret", "nope"];
    let mut ask = |retry: bool| {
        asked.push(retry);
        answers.pop().map(|s| Secret(s.into()))
    };
    let ctl = Ctl::default();
    let made = extract(
        &d.join("enc.zip"),
        &d.join("out"),
        &ctl,
        &Roots::all(),
        &mut ask,
        true,
    )
    .unwrap();
    assert_eq!(asked, [false, true]);
    assert_eq!(made, Some(d.join("out/enc")));
    assert_eq!(
        std::fs::read_to_string(d.join("out/enc/a.txt")).unwrap(),
        "alpha"
    );
    assert_eq!(names(&d.join("out")), ["enc"]);
}

#[test]
fn esc_on_the_password_leaves_nothing() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "enc.7z", &["-psecret", "-mhe=on"], &["a.txt"]);
    let mut ask = |_: bool| None;
    let r = extract(
        &d.join("enc.7z"),
        &d.join("out"),
        &Ctl::default(),
        &Roots::all(),
        &mut ask,
        true,
    );
    assert_eq!(r, Ok(None));
    assert!(names(&d.join("out")).is_empty());
}

#[test]
fn one_of_several_encrypted_says_to_extract_it_alone() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "enc.zip", &["-psecret"], &["a.txt"]);
    let mut ask = no_password;
    let e = extract(
        &d.join("enc.zip"),
        &d.join("out"),
        &Ctl::default(),
        &Roots::all(),
        &mut ask,
        false,
    )
    .unwrap_err();
    assert!(e.contains("password-protected"), "{e}");
    assert!(names(&d.join("out")).is_empty());
}

#[test]
fn cancel_stops_7zip_and_removes_the_partial_output() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    // 256 MiB of zeros: a tiny archive that takes a while to write out.
    let f = std::fs::File::create(d.join("in/zeros.bin")).unwrap();
    f.set_len(256 << 20).unwrap();
    pack(d, "big.7z", &["-mx1"], &["zeros.bin", "a.txt"]);
    std::fs::remove_file(d.join("in/zeros.bin")).unwrap();
    let ctl = std::sync::Arc::new(Ctl::default());
    let c = ctl.clone();
    let stop = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        c.cancel.store(true, Ordering::Relaxed);
    });
    let r = run(d, "big.7z", &ctl);
    stop.join().unwrap();
    assert_eq!(r, Err("cancelled".into()));
    assert!(
        names(&d.join("out")).is_empty(),
        "{:?}",
        names(&d.join("out"))
    );
    assert!(ctl.recs.lock().unwrap().is_empty());
}

#[test]
fn refused_outside_the_roots() {
    let Some(t) = fixture() else { return };
    let d = t.path();
    pack(d, "one.zip", &[], &["a.txt"]);
    let roots = Roots::only(vec![d.join("in")]);
    let mut ask = no_password;
    let r = extract(
        &d.join("one.zip"),
        &d.join("out"),
        &Ctl::default(),
        &roots,
        &mut ask,
        true,
    );
    assert!(r.is_err());
    assert!(names(&d.join("out")).is_empty());
}
