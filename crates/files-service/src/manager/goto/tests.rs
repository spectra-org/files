use std::path::{Path, PathBuf};

use spectra_files_core::model::Ask;
use spectra_files_core::protocol::MAIN;

use super::parse::{Location, complete, parse};
use crate::manager::Manager;

fn at(text: &str) -> Result<Location, String> {
    parse(text, Path::new("/home/me"), Path::new("/home/me/docs"))
}

fn path(p: &str) -> Result<Location, String> {
    Ok(Location::Path(PathBuf::from(p)))
}

#[test]
fn plain_paths_home_and_relative() {
    assert_eq!(at("/etc/nixos"), path("/etc/nixos"));
    assert_eq!(at("~"), path("/home/me"));
    assert_eq!(at("~/Pictures/x.png"), path("/home/me/Pictures/x.png"));
    assert_eq!(at("notes"), path("/home/me/docs/notes"));
    assert_eq!(at("../pics/"), path("/home/me/pics"));
    assert_eq!(at(""), Ok(Location::Empty));
    assert_eq!(at("  \n"), Ok(Location::Empty));
}

#[test]
fn what_people_paste() {
    assert_eq!(at("/srv/media\n"), path("/srv/media"), "a trailing newline");
    assert_eq!(at("  /srv/media \t"), path("/srv/media"));
    assert_eq!(
        at("'/srv/my media'"),
        path("/srv/my media"),
        "single quotes"
    );
    assert_eq!(
        at("\"~/My Files\""),
        path("/home/me/My Files"),
        "double quotes"
    );
    assert_eq!(
        at("'/a\""),
        path("/home/me/docs/'/a\""),
        "unmatched quotes stay"
    );
    assert_eq!(
        at("/first/line\n/second/line\n"),
        path("/first/line"),
        "several lines: the first"
    );
}

#[test]
fn file_urls_are_decoded() {
    assert_eq!(
        at("file:///home/me/My%20Files/a%C3%A9.txt"),
        path("/home/me/My Files/aé.txt")
    );
    assert_eq!(at("file://localhost/etc/hosts"), path("/etc/hosts"));
    assert_eq!(at("'file:///tmp/x'"), path("/tmp/x"));
    assert!(at("file://nas/share/x").is_err(), "another computer's file");
    // Not UTF-8: the bytes as they are.
    use std::os::unix::ffi::OsStrExt;
    let Ok(Location::Path(p)) = at("file:///tmp/%FF") else {
        panic!("a path")
    };
    assert_eq!(p.as_os_str().as_bytes(), b"/tmp/\xff");
}

#[test]
fn server_addresses_go_to_connect() {
    for s in [
        "sftp://me@nas/srv",
        "smb://nas/photos",
        "davs://cloud.example.org/remote.php/dav",
        "ftp://host",
        "sftp+sudo://admin@nas/etc",
        "sudo:///etc",
    ] {
        let Ok(Location::Server(u)) = at(s) else {
            panic!("{s}: a server")
        };
        assert_eq!(u.text().trim_end_matches('/'), s.trim_end_matches('/'));
    }
    let Ok(Location::Server(u)) = at(" 'smb://nas/photos'\n") else {
        panic!("quoted")
    };
    assert_eq!(u.host, "nas");
    assert!(at("https://example.org").is_err(), "not a file location");
}

#[test]
fn completes_the_last_folder_among_subfolders() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    for d in ["Documents", "Downloads", "desk", ".dots", "Music"] {
        std::fs::create_dir(h.join(d)).unwrap();
    }
    std::fs::write(h.join("Doc.txt"), "").unwrap();
    let none = |_: &spectra_files_core::uri::Uri| None;
    let c = |s: &str| complete(s, h, h, none);
    assert_eq!(c("~/Do"), ["~/Documents/", "~/Downloads/"], "folders only");
    assert_eq!(
        c("~/do"),
        ["~/Documents/", "~/Downloads/"],
        "any case when none match"
    );
    assert_eq!(c("~/de"), ["~/desk/"], "its own case first");
    assert_eq!(
        c("~/"),
        ["~/desk/", "~/Documents/", "~/Downloads/", "~/Music/"]
    );
    assert_eq!(c("~/."), ["~/.dots/"], "hidden ones when asked for");
    assert_eq!(c("Mu"), ["Music/"], "relative to the folder");
    let abs = format!("{}/Mu", h.display());
    assert_eq!(c(&abs), [format!("{}/Music/", h.display())]);
    assert_eq!(
        c("'~/Do"),
        ["~/Documents/", "~/Downloads/"],
        "a quote opened"
    );
    assert!(c("~/nothing/x").is_empty());
}

#[test]
fn completes_on_a_mounted_server() {
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(t.path().join("srv/media")).unwrap();
    let root = t.path().to_path_buf();
    let local = move |u: &spectra_files_core::uri::Uri| {
        (u.host == "nas").then(|| root.join(u.path.trim_start_matches('/')))
    };
    assert_eq!(
        complete(
            "sftp://me@nas/srv/me",
            Path::new("/h"),
            Path::new("/h"),
            local
        ),
        ["sftp://me@nas/srv/media/"]
    );
}

fn tree() -> (tempfile::TempDir, PathBuf) {
    super::super::tests::tree()
}

fn mgr(h: &Path) -> Manager {
    super::super::tests::mgr(h)
}

fn bar_ask(m: &mut Manager) -> (u64, String, bool) {
    let a = m.out.take().asks.pop().expect("the bar").1;
    let Ask::Input {
        id,
        value,
        origin,
        select,
        complete,
        ..
    } = a
    else {
        panic!("an input")
    };
    assert_eq!((origin.as_str(), complete.as_str()), ("bar", "folders"));
    (id, value, select)
}

#[test]
fn ctrl_l_opens_the_bar_with_the_folder_all_selected() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.run(MAIN, "goto");
    let (id, value, select) = bar_ask(&mut m);
    assert_eq!((value.as_str(), select), (h.to_str().unwrap(), true));
    m.answer(id, true, &format!("'{}/docs/b.md'\n", h.display()));
    let t = m.tab(MAIN).unwrap();
    assert_eq!(t.cwd, h.join("docs"), "a file: its folder");
    assert_eq!(t.hovered().unwrap().name, "b.md", "with the file hovered");
}

#[test]
fn a_missing_path_keeps_the_bar_open_with_the_text() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.run(MAIN, "goto");
    let (id, ..) = bar_ask(&mut m);
    m.answer(id, true, "~/nope");
    let out = m.out.take();
    let (_, n) = out.notices.last().expect("an error");
    assert_eq!(n.level, "error");
    assert!(n.text.contains("nope"), "{}", n.text);
    let Some((_, Ask::Input { value, select, .. })) = out.asks.last() else {
        panic!("the bar again")
    };
    assert_eq!((value.as_str(), *select), ("~/nope", false));
    assert_eq!(m.tab(MAIN).unwrap().cwd, h);
}

#[test]
fn the_cd_prompt_takes_the_same() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.run(MAIN, "cd --interactive");
    let a = m.out.take().asks.pop().unwrap().1;
    let Ask::Input { id, complete, .. } = a else {
        panic!()
    };
    assert_eq!(complete, "folders", "Tab completes there too");
    let url = format!("file://{}/pics/x.png", h.display()).replace("pics", "p%69cs");
    m.answer(id, true, &format!("\"{url}\""));
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("pics"));
    assert_eq!(m.tab(MAIN).unwrap().hovered().unwrap().name, "x.png");
}

#[test]
fn goto_with_text_and_servers() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.run(MAIN, "goto ~/docs");
    assert_eq!(m.tab(MAIN).unwrap().cwd, h.join("docs"));
    m.out.take();
    m.run(MAIN, "goto sftp://me@nas/srv");
    let out = m.out.take();
    assert!(
        matches!(
            &out.mounts[..],
            [crate::places::MountCmd::Connect { uri, .. }] if uri == "sftp://me@nas/srv"
        ),
        "as Connect to server: {:?}",
        out.mounts
    );
}

#[test]
fn tab_asks_the_service_for_folders() {
    let (_t, h) = tree();
    let mut m = mgr(&h);
    m.run(MAIN, "goto");
    let (id, ..) = bar_ask(&mut m);
    m.complete(id, "~/d");
    let more = m.out.take().ask_more;
    assert_eq!(
        more,
        [(MAIN.to_string(), id, vec!["~/docs/".to_string()], true)]
    );
    // Not a path ask: nothing.
    m.run(MAIN, "filter");
    let Ask::Input { id, .. } = m.out.take().asks.pop().unwrap().1 else {
        panic!()
    };
    m.complete(id, "~/d");
    assert!(m.out.take().ask_more.is_empty());
}
