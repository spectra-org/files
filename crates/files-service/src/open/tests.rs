use std::path::{Path, PathBuf};

use spectra_files_core::config::{Config, default_rules};

use super::*;

#[test]
fn globs() {
    assert!(glob_match("{audio,video}/*", "video/mp4"));
    assert!(glob_match(
        "application/{zip,7z*}",
        "application/7z-compressed"
    ));
    assert!(!glob_match("text/*", "image/png"));
    assert!(glob_match("*.MD", "notes.md"));
    assert!(glob_match("a?c", "abc"));
    // Browsers send case-insensitive suffixes as classes.
    assert!(glob_match("*.[iI][cC][sS]", "Termine.ICS"));
    assert!(glob_match("*.[a-c]", "x.b"));
    assert!(!glob_match("*.[!a-c]", "x.b"));
    assert!(glob_match("*.[!a-c]", "x.d"));
    assert!(glob_match("a[", "a["));
    assert!(!glob_match("*.[iI][cC][sS]", "x.ic"));
}

#[test]
fn rules_pick_openers_first_match_wins() {
    let r = default_rules();
    assert_eq!(
        matching(&r, "a.txt", "text/plain", false),
        ["edit", "reveal"]
    );
    assert_eq!(
        matching(&r, "x", "folder/directory", true),
        ["edit", "open", "reveal"]
    );
    assert_eq!(
        matching(&r, "p.png", "image/png", false),
        ["open", "reveal"]
    );
    assert_eq!(
        matching(&r, "z.bin", "application/octet-stream", false),
        ["open", "reveal"]
    );
    let all = Config::default().openers();
    let o = openers(&all, &["edit".into(), "reveal".into()]);
    assert_eq!(o.len(), 2);
    assert!(o[0].block);
}

#[test]
fn commands_fill_in_files_and_blocking_ones_get_a_terminal() {
    let files = [PathBuf::from("/d/it's.txt"), PathBuf::from("/e/b")];
    assert_eq!(expand("xdg-open %s1", &files), "xdg-open '/d/it'\\''s.txt'");
    assert_eq!(
        expand("x %d1 %s", &files),
        "x '/d' '/d/it'\\''s.txt' '/e/b'"
    );
    let all = Config::default().openers();
    let term = vec!["xdg-terminal-exec".to_string()];
    let c = command(&all["edit"][0], &files[..1], Path::new("/d"), &term);
    assert_eq!(c.argv[0], "xdg-terminal-exec");
    assert_eq!(c.argv[1..3], ["sh", "-c"]);
    assert!(c.argv[3].starts_with("${EDITOR:-vi} '/d/it"));
    let c = command(&all["open"][0], &files[..1], Path::new("/d"), &term);
    assert_eq!(c.argv[0], "sh");
    let f = FakeSpawner::default();
    f.spawn(&c).unwrap();
    assert_eq!(f.taken(), vec![c]);
}

#[test]
fn archives_get_yazis_extract_first() {
    let r = default_rules();
    // Their types as Files reads them by name, matched as yazi reads them
    // (no `x-`, no `vnd.`).
    let t = tempfile::tempdir().unwrap();
    for name in [
        "a.zip",
        "a.7z",
        "a.rar",
        "a.tar",
        "a.tar.gz",
        "a.tgz",
        "a.tar.xz",
        "a.tar.bz2",
        "a.tar.zst",
        "a.gz",
        "a.xz",
        "a.bz2",
        "a.zst",
        "a.lzma",
        "a.cpio",
        "a.cab",
        "a.cbz",
    ] {
        let p = t.path().join(name);
        std::fs::write(&p, "not empty").unwrap();
        let mime = crate::fs::mime_of(&p, &crate::fs::stat(&p).unwrap());
        assert_eq!(
            matching(&r, name, &mime, false),
            ["extract", "reveal"],
            "{name}: {mime}"
        );
    }
    let all = Config::default().openers();
    let o = &openers(&all, &["extract".into()])[0];
    assert_eq!(o.run, "ya pub extract --list %s");
    assert_eq!(o.desc, "Extract here");
    assert_eq!(
        yazi_mime("application/x-7z-compressed"),
        "application/7z-compressed"
    );
    assert_eq!(yazi_mime("application/vnd.rar"), "application/rar");
    assert_eq!(yazi_mime("x-epoc/x-sisx-app"), "epoc/sisx-app");
}
