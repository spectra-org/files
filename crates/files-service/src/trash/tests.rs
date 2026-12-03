use std::path::Path;

use super::*;

#[test]
fn encodes_like_the_spec() {
    assert_eq!(
        encode_path(Path::new("/home/me/a b/ü%.txt")),
        "/home/me/a%20b/%C3%BC%25.txt"
    );
    let t = info_text(Path::new("/x/y"), "2026-12-03T10:00:00");
    assert_eq!(
        t,
        "[Trash Info]\nPath=/x/y\nDeletionDate=2026-12-03T10:00:00\n"
    );
}

#[test]
fn trashes_into_the_home_trash_with_info_and_unique_names() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let work = t.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let trash = Trash {
        home: data.join("Trash"),
        uid: 1000,
    };
    for _ in 0..2 {
        std::fs::write(work.join("a.txt"), "x").unwrap();
        trash
            .put(&work.join("a.txt"), &crate::roots::Roots::all())
            .unwrap();
    }
    std::fs::create_dir(work.join("dir")).unwrap();
    std::fs::write(work.join("dir/in"), "y").unwrap();
    let got = trash
        .put(&work.join("dir"), &crate::roots::Roots::all())
        .unwrap();
    assert!(got.join("in").exists());
    assert!(!work.join("a.txt").exists() && !work.join("dir").exists());
    let files = data.join("Trash/files");
    assert!(files.join("a.txt").exists() && files.join("a.txt.2").exists());
    let info = std::fs::read_to_string(data.join("Trash/info/a.txt.2.trashinfo")).unwrap();
    let want = format!("Path={}\n", encode_path(&work.join("a.txt")));
    assert!(
        info.starts_with("[Trash Info]\n") && info.contains(&want),
        "{info}"
    );
    assert!(info.contains("DeletionDate=20"), "{info}");
}

#[test]
fn a_missing_file_fails_and_leaves_no_info() {
    let t = tempfile::tempdir().unwrap();
    let trash = Trash {
        home: t.path().join("Trash"),
        uid: 1000,
    };
    assert!(
        trash
            .put(&t.path().join("nope"), &crate::roots::Roots::all())
            .is_err()
    );
    assert!(!t.path().join("Trash/info").exists());
}
