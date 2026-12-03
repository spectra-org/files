use std::path::Path;
use std::sync::Arc;

use spectra_files_core::config::SortBy;

use super::*;

fn names(l: &[Arc<Entry>]) -> Vec<&str> {
    l.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn lists_with_metadata_and_links() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    std::fs::create_dir(d.join("sub")).unwrap();
    std::fs::write(d.join("a.txt"), "abc").unwrap();
    std::os::unix::fs::symlink("sub", d.join("to-sub")).unwrap();
    let mut l = list(d).unwrap();
    sort(
        &mut l,
        SortOpts {
            by: SortBy::Alphabetical,
            reverse: false,
            dir_first: true,
            sensitive: false,
        },
    );
    assert_eq!(names(&l), ["sub", "to-sub", "a.txt"]);
    assert!(l[1].link && l[1].dir);
    assert_eq!(l[1].target.as_deref(), Some("sub"));
    assert_eq!(l[2].size, 3);
    assert_eq!(kind_of(&l[2]), "text");
    assert_eq!(mime_of(&d.join("a.txt"), &l[2]), "text/plain");
    assert_eq!(mime_of(&d.join("sub"), &l[0]), "folder/directory");
}

#[test]
fn sorts_like_yazi() {
    let mk = |n: &str, size: u64| {
        Arc::new(Entry {
            name: n.into(),
            size,
            ..Default::default()
        })
    };
    let mut l = vec![
        mk("img10.png", 1),
        mk("img2.png", 3),
        mk("B.txt", 2),
        mk("a.md", 0),
    ];
    let o = SortOpts {
        by: SortBy::Natural,
        reverse: false,
        dir_first: true,
        sensitive: false,
    };
    sort(&mut l, o);
    assert_eq!(names(&l), ["a.md", "B.txt", "img2.png", "img10.png"]);
    sort(
        &mut l,
        SortOpts {
            by: SortBy::Size,
            reverse: true,
            ..o
        },
    );
    assert_eq!(names(&l), ["img2.png", "B.txt", "img10.png", "a.md"]);
    sort(
        &mut l,
        SortOpts {
            by: SortBy::Extension,
            ..o
        },
    );
    assert_eq!(names(&l), ["a.md", "img2.png", "img10.png", "B.txt"]);
}

#[test]
fn paths_expand() {
    let h = Path::new("/home/me");
    let c = Path::new("/home/me/x");
    assert_eq!(expand("~", h, c), Path::new("/home/me"));
    assert_eq!(expand("~/Downloads", h, c), Path::new("/home/me/Downloads"));
    assert_eq!(expand("../y", h, c), Path::new("/home/me/y"));
    assert_eq!(expand("/etc/./a/..", h, c), Path::new("/etc"));
}
