use std::path::Path;
use std::sync::atomic::Ordering;

use super::*;

fn tree(d: &Path) {
    std::fs::create_dir_all(d.join("src/sub")).unwrap();
    std::fs::write(d.join("src/a.txt"), "hello").unwrap();
    std::fs::write(d.join("src/sub/b.bin"), vec![7u8; 3 << 20]).unwrap();
    std::os::unix::fs::symlink("a.txt", d.join("src/ln")).unwrap();
}

#[test]
fn copies_a_tree_with_progress() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    tree(d);
    let ctl = Ctl::default();
    copy(&d.join("src"), &d.join("dst"), &ctl).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("dst/a.txt")).unwrap(),
        "hello"
    );
    assert_eq!(
        std::fs::read(d.join("dst/sub/b.bin")).unwrap().len(),
        3 << 20
    );
    assert_eq!(
        std::fs::read_link(d.join("dst/ln")).unwrap(),
        Path::new("a.txt")
    );
    assert_eq!(ctl.bytes.load(Ordering::Relaxed), 5 + (3 << 20));
    assert_eq!(measure(&[d.join("src")]), (5 + (3 << 20), 5));
    assert!(copy(&d.join("src"), &d.join("src/sub/x"), &ctl).is_err());
}

#[test]
fn a_cancelled_copy_stops_and_leaves_no_half_file() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    tree(d);
    let ctl = Ctl::default();
    ctl.cancel.store(true, Ordering::Relaxed);
    assert!(copy(&d.join("src/sub/b.bin"), &d.join("b.bin"), &ctl).is_err());
    assert!(!d.join("b.bin").exists());
}

#[test]
fn moves_removes_and_links() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    tree(d);
    let ctl = Ctl::default();
    move_to(&d.join("src/a.txt"), &d.join("moved.txt"), &ctl).unwrap();
    assert!(d.join("moved.txt").exists() && !d.join("src/a.txt").exists());
    symlink(&d.join("moved.txt"), &d.join("src/rel"), true).unwrap();
    assert_eq!(
        std::fs::read_link(d.join("src/rel")).unwrap(),
        Path::new("../moved.txt")
    );
    symlink(&d.join("moved.txt"), &d.join("abs"), false).unwrap();
    assert_eq!(
        std::fs::read_link(d.join("abs")).unwrap(),
        d.join("moved.txt")
    );
    remove(&d.join("src"), &ctl).unwrap();
    assert!(!d.join("src").exists());
}

#[test]
fn names_like_yazi() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::write(d.join("a.txt"), "").unwrap();
    std::fs::write(d.join("a_1.txt"), "").unwrap();
    assert_eq!(unique(&d.join("a.txt")), d.join("a_2.txt"));
    assert_eq!(unique(&d.join("b.txt")), d.join("b.txt"));
    assert_eq!(
        relative(Path::new("/a/b"), Path::new("/a/c/d")),
        Path::new("../c/d")
    );
}
