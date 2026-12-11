use super::*;

fn up(roots: &[&str]) -> Client {
    let mut c = Client::default();
    c.event(Event::Up);
    for r in roots {
        c.event(Event::Line(format!("REGISTER_PATH:{r}")));
    }
    c.outbox.clear();
    c
}

fn line(c: &mut Client, l: &str) {
    c.event(Event::Line(l.into()));
}

#[test]
fn up_asks_the_version_and_a_root_its_status() {
    let mut c = Client::default();
    c.event(Event::Up);
    assert_eq!(c.outbox, ["VERSION:\n"]);
    line(&mut c, "REGISTER_PATH:/h/Nextcloud");
    assert_eq!(c.outbox[1], "RETRIEVE_FOLDER_STATUS:/h/Nextcloud\n");
    line(&mut c, "STATUS:SYNC:/h/Nextcloud");
    assert_eq!(c.root_state(Path::new("/h/Nextcloud")), Some("syncing"));
    assert_eq!(
        c.state_of(Path::new("/h"), "Nextcloud"),
        Some(("syncing".into(), false))
    );
    assert_eq!(c.state_of(Path::new("/h"), "Other"), None);
}

#[test]
fn followed_folders_ask_each_entry_once_and_take_pushes() {
    let mut c = up(&["/h/Nc"]);
    let dirs = vec![
        (
            PathBuf::from("/h/Nc/Docs"),
            vec!["a.txt".into(), "b.md".into()],
        ),
        (PathBuf::from("/h"), vec!["x".into()]),
    ];
    c.follow(&dirs);
    assert_eq!(
        c.outbox,
        [
            "RETRIEVE_FILE_STATUS:/h/Nc/Docs/a.txt\n",
            "RETRIEVE_FILE_STATUS:/h/Nc/Docs/b.md\n"
        ],
        "outside every root: nothing asked"
    );
    c.outbox.clear();
    c.follow(&dirs);
    assert!(c.outbox.is_empty(), "asked once");
    let d = Path::new("/h/Nc/Docs");
    line(&mut c, "STATUS:OK+SWM:/h/Nc/Docs/a.txt");
    line(&mut c, "STATUS:IGNORE:/h/Nc/Docs/b.md");
    assert_eq!(c.state_of(d, "a.txt"), Some(("synced".into(), true)));
    assert_eq!(c.state_of(d, "b.md"), Some(("ignored".into(), false)));
    line(&mut c, "STATUS:ERROR:/h/Nc/Docs/b.md");
    assert_eq!(c.state_of(d, "b.md"), Some(("error".into(), false)));
    // Everything changed under the root: asked again.
    line(&mut c, "UPDATE_VIEW:/h/Nc");
    c.outbox.clear();
    c.follow(&dirs);
    assert_eq!(c.outbox.len(), 2);
    // The root goes: nothing shows.
    line(&mut c, "UNREGISTER_PATH:/h/Nc");
    assert_eq!(c.state_of(d, "a.txt"), None);
}

#[test]
fn menus_come_in_the_order_asked() {
    let mut c = up(&["/h/Nc"]);
    let a = PathBuf::from("/h/Nc/a.txt");
    let b = PathBuf::from("/h/Nc/b.txt");
    c.want_menus(&[a.clone(), b.clone(), PathBuf::from("/h/out.txt")]);
    assert_eq!(
        c.outbox,
        [
            "GET_MENU_ITEMS:/h/Nc/a.txt\n",
            "GET_MENU_ITEMS:/h/Nc/b.txt\n"
        ]
    );
    for l in [
        "GET_MENU_ITEMS:BEGIN",
        "MENU_ITEM:SHARE::Share options",
        "MENU_ITEM:DISABLED:d:Resharing this file is not allowed",
        "GET_MENU_ITEMS:END",
        "GET_MENU_ITEMS:BEGIN",
        "MENU_ITEM:ACTIVITY::Activity",
        "GET_MENU_ITEMS:END",
    ] {
        line(&mut c, l);
    }
    let m = c.menu(&a).unwrap();
    assert_eq!(
        (m[0].command.as_str(), m[0].text.as_str()),
        ("SHARE", "Share options")
    );
    assert!(m[1].disabled);
    assert_eq!(c.menu(&b).unwrap()[0].command, "ACTIVITY");
    c.outbox.clear();
    assert!(c.run("SHARE", &a));
    assert_eq!(c.outbox, ["SHARE:/h/Nc/a.txt\n"]);
    assert!(c.menu(&a).is_none(), "asked again after a run");
    assert!(
        !c.run("SHARE", Path::new("/h/out.txt")),
        "outside every root"
    );
    c.want_menus(std::slice::from_ref(&b));
    assert!(
        c.menu(&a).is_none() && c.menu(&b).is_some(),
        "only the hovered kept"
    );
}

#[test]
fn down_forgets_everything() {
    let mut c = up(&["/h/Nc"]);
    line(&mut c, "STATUS:OK:/h/Nc");
    c.event(Event::Down);
    assert!(!c.up && c.roots.is_empty());
    assert_eq!(c.root_state(Path::new("/h/Nc")), None);
}
