use std::collections::HashMap;
use std::ffi::OsString;

use super::*;

fn env_of(pairs: &[(&str, &str)]) -> HashMap<String, OsString> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), OsString::from(v)))
        .collect()
}

fn roots_of(pairs: &[(&str, &str)]) -> Roots {
    let m = env_of(pairs);
    Roots::from_env(&|k| m.get(k).cloned())
}

#[test]
fn unlimited_without_the_variables() {
    let r = roots_of(&[("HOME", "/home/me")]);
    assert_eq!(r.limited(), None);
    assert!(r.allows(Path::new("/mnt/data/.Trash-1000/files/x")));
    assert!(r.guard("delete", Path::new("/mnt/data/x")).is_ok());
}

#[test]
fn the_sandbox_limits_to_its_temp_dirs_and_the_listed_ones() {
    let t = tempfile::tempdir().unwrap();
    let (home, data, out) = (
        t.path().join("home"),
        t.path().join("data"),
        t.path().join("out"),
    );
    for d in [&home, &data, &out] {
        std::fs::create_dir_all(d).unwrap();
    }
    let r = roots_of(&[
        ("SPECTRA_SANDBOX", "1"),
        ("HOME", home.to_str().unwrap()),
        ("XDG_DATA_HOME", data.to_str().unwrap()),
        ("SPECTRA_FILES_ROOTS", out.to_str().unwrap()),
    ]);
    assert_eq!(r.limited().unwrap().len(), 3);
    assert!(r.allows(&home.join("work/new.txt")));
    assert!(r.allows(&data.join("Trash/files/x")));
    assert!(r.allows(&out.join("a")));
    assert!(!r.allows(Path::new("/mnt/data/.Trash-1000/files/x")));
    assert!(!r.allows(t.path()));
    assert!(!r.allows(&t.path().join("homework")));
    // `..` and relative paths never pass.
    assert!(!r.allows(&home.join("../elsewhere")));
    assert!(!r.allows(Path::new("work/x")));
    let e = r.guard("restore", Path::new("/mnt/data/x")).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn only_the_listed_roots_without_the_sandbox() {
    let t = tempfile::tempdir().unwrap();
    let r = roots_of(&[
        ("HOME", "/home/me"),
        ("SPECTRA_FILES_ROOTS", t.path().to_str().unwrap()),
    ]);
    assert!(r.allows(&t.path().join("x")));
    assert!(!r.allows(Path::new("/home/me/x")));
}

#[test]
fn slash_and_relative_roots_are_dropped() {
    let r = roots_of(&[("SPECTRA_SANDBOX", "1"), ("SPECTRA_FILES_ROOTS", "/:rel:/")]);
    assert_eq!(r.limited(), Some(&[][..]));
    assert!(!r.allows(Path::new("/tmp/x")));
    assert!(!r.allows(Path::new("/")));
}

#[test]
fn links_out_of_a_root_are_followed_except_the_last_part() {
    let t = tempfile::tempdir().unwrap();
    let (inside, outside) = (t.path().join("in"), t.path().join("out"));
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, inside.join("door")).unwrap();
    let r = Roots::only([inside.clone()]);
    // The link itself is inside (deleting it deletes only the link) ...
    assert!(r.allows(&inside.join("door")));
    // ... what is behind it is not.
    assert!(!r.allows(&inside.join("door/file")));
    assert!(!r.allows(&inside.join("door/new/deeper")));
    assert!(r.allows(&inside.join("not/yet/there")));
}

#[test]
fn devices_outside_are_hidden() {
    let t = tempfile::tempdir().unwrap();
    let r = Roots::only([t.path().to_path_buf()]);
    let dev = |path: Option<PathBuf>, uri: &str| Device {
        path,
        uri: uri.into(),
        ..Default::default()
    };
    assert!(r.device_allowed(&dev(Some(t.path().join("stick")), "")));
    assert!(!r.device_allowed(&dev(Some("/mnt/data".into()), "file:///mnt/data")));
    // fstab's, not mounted: its mount point is its activation root.
    assert!(!r.device_allowed(&dev(None, "file:///mnt/my%20data")));
    assert!(r.device_allowed(&dev(None, "")));
    assert!(r.device_allowed(&dev(None, "sftp://me@127.0.0.1/")));
    assert!(Roots::all().device_allowed(&dev(Some("/mnt/data".into()), "")));
}
