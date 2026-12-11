use super::file::{load, parse_files_toml, parse_spectra_toml, source};
use super::*;
use std::ffi::OsString;

#[test]
fn defaults_are_yazis() {
    let c = Config::default();
    assert_eq!(c.mgr.ratio, vec![1, 4, 3]);
    assert_eq!(c.mgr.scrolloff, 5);
    assert!(c.mgr.sort_dir_first && !c.mgr.show_hidden);
    assert_eq!(c.tasks.file_workers, 3);
    assert_eq!(c.yazi_config, YaziConfig::Off);
    assert_eq!(c.modes.sharing, Sharing::Hide);
    assert_eq!(c.terminal, vec!["xdg-terminal-exec".to_string()]);
    c.validate().unwrap();
}

#[test]
fn files_toml_first_then_spectra_then_defaults() {
    let t = tempfile::tempdir().unwrap();
    let cfg = t.path().join("spectra");
    std::fs::create_dir_all(&cfg).unwrap();
    let home = t.path().to_string_lossy().to_string();
    let env =
        |k: &str| -> Option<OsString> { (k == "XDG_CONFIG_HOME").then(|| home.clone().into()) };
    assert_eq!(source(&env), Source::Default);
    std::fs::write(cfg.join("config.toml"), "[files.mgr]\nshow_hidden = true\n").unwrap();
    let c = load(&source(&env)).unwrap();
    assert!(c.mgr.show_hidden && !c.enable);
    std::fs::write(cfg.join("files.toml"), "[mgr]\nscrolloff = 3\n").unwrap();
    let c = load(&source(&env)).unwrap();
    assert!(c.enable, "enable defaults to true in files.toml");
    assert_eq!(c.mgr.scrolloff, 3);
}

#[test]
fn a_yazi_keymap_snippet_pastes_in() {
    let c = parse_files_toml(
        r#"
[keymap.mgr]
prepend_keymap = [
  { on = ["g", "p"], run = "cd ~/Projects", desc = "Go to projects" },
  { on = "<C-x>", run = ["toggle", "arrow 1"] },
]
"#,
    )
    .unwrap();
    let k = &c.keymap.mgr.prepend_keymap;
    assert_eq!(k[0].on, vec!["g", "p"]);
    assert_eq!(k[0].run, vec!["cd ~/Projects"]);
    assert_eq!(k[1].on, vec!["<C-x>"]);
    assert_eq!(k[1].run, vec!["toggle", "arrow 1"]);
}

#[test]
fn openers_and_rules_merge_like_yazi() {
    let c = parse_files_toml(
        r#"
[opener]
edit = [{ run = "nvim %s", block = true }]
[open]
prepend_rules = [{ url = "*.md", use = "edit" }]
"#,
    )
    .unwrap();
    let o = c.openers();
    assert_eq!(o["edit"][0].run, "nvim %s");
    assert_eq!(o["open"][0].run, "xdg-open %s1");
    let rules = c.open.effective();
    assert_eq!(rules[0].url.as_deref(), Some("*.md"));
    assert_eq!(rules.last().unwrap().url.as_deref(), Some("*"));
}

#[test]
fn bad_values_name_the_key() {
    for (text, key) in [
        ("[mgr]\nratio = [1, 0, 3]\n", "ratio"),
        ("[mgr]\nscrolloff = 99\n", "scrolloff"),
        ("[tasks]\nfile_workers = 0\n", "file_workers"),
        ("terminal = []\n", "terminal"),
        ("[mgr]\nsort_by = \"colour\"\n", "colour"),
    ] {
        let e = format!("{:#}", parse_files_toml(text).unwrap_err());
        assert!(e.contains(key), "{text}: {e}");
    }
    assert!(parse_spectra_toml("[bar]\nx = 1\n").is_ok_and(|c| !c.enable));
}

#[test]
fn places_and_remote() {
    let c = parse_files_toml(
        "[places]\nbookmarks = [{ path = \"~/Notes\" }]\n[remote]\npoll_secs = 10\n",
    )
    .unwrap();
    assert_eq!(
        c.places.ssh_hosts,
        super::SshHosts::Suggest,
        "suggestions only unless said"
    );
    assert_eq!(c.places.recent_max, 5);
    assert!(c.notify.safe_to_remove && c.notify.task_secs == 5);
    let s = parse_files_toml("[places]\nssh_hosts = \"places\"\nservers = [{ uri = \"sftp+sudo://admin@nas/\", sftp_server = \"/usr/libexec/sftp-server\" }]\n").unwrap();
    assert_eq!(s.places.ssh_hosts, super::SshHosts::Places);
    assert!(
        parse_files_toml(
            "[places]\nservers = [{ uri = \"sftp+sudo://nas/\", sftp_server = \"x; rm\" }]\n"
        )
        .is_err()
    );
    assert_eq!(c.remote.poll_secs, 10);
    assert_eq!(c.remote.preview_max, 64 * 1024 * 1024);
    assert!(
        parse_files_toml("[places]\nservers = [{ uri = \"smb://me:pw@nas/x\" }]\n").is_err(),
        "no password"
    );
    assert!(parse_files_toml("[places]\nservers = [{ uri = \"nas\" }]\n").is_err());
    let c = parse_files_toml("[icons]\nvendor = \"inventory_2\"\n").unwrap();
    assert_eq!(c.icons["vendor"], "inventory_2");
}

#[test]
fn downloads_sorts_newest_first_grouped_by_default() {
    let c = Config::default();
    assert_eq!(c.sort.remember, Remember::State);
    assert_eq!(c.mgr.groups, Groups::Off);
    let d = &c.sort.folder[..];
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].path, "download");
    assert_eq!(d[0].by, Some(SortBy::Btime));
    assert_eq!(d[0].reverse, Some(true));
    assert_eq!(d[0].dir_first, Some(false));
    assert_eq!(d[0].groups, Some(Groups::Date));
    assert!(!d[0].subfolders);
}

#[test]
fn folder_sorts_replace_the_default() {
    let c = parse_files_toml(
        "[sort]\nremember = \"session\"\n[[sort.folder]]\npath = \"~/Pictures/Screens\"\nby = \"mtime\"\nreverse = true\n",
    )
    .unwrap();
    assert_eq!(c.sort.remember, Remember::Session);
    assert_eq!(c.sort.folder.len(), 1);
    let r = &c.sort.folder[0];
    assert_eq!(
        (r.by, r.reverse, r.dir_first, r.groups),
        (Some(SortBy::Mtime), Some(true), None, None)
    );
    let none = parse_files_toml("[sort]\nfolder = []\n").unwrap();
    assert!(none.sort.folder.is_empty());
    assert!(
        parse_files_toml("[[sort.folder]]\nby = \"mtime\"\n").is_err(),
        "path is required"
    );
}

#[test]
fn pickers_remember_per_app_by_default() {
    assert_eq!(Config::default().picker.remember, PickRemember::App);
    let c = parse_files_toml("[picker]\nremember = \"shared\"\n").unwrap();
    assert_eq!(c.picker.remember, PickRemember::Shared);
    assert!(parse_files_toml("[picker]\nremember = \"always\"\n").is_err());
}

#[test]
fn the_official_clients_name_is_a_folder_name() {
    assert_eq!(Config::default().nextcloud.client, "Nextcloud");
    let c = parse_files_toml("[nextcloud]\nclient = \"MyCloud\"\n").unwrap();
    assert_eq!(c.nextcloud.client, "MyCloud");
    for bad in ["\"\"", "\"a/b\"", "\"..\""] {
        let c = parse_files_toml(&format!("[nextcloud]\nclient = {bad}\n"));
        assert!(c.is_err() || c.unwrap().validate().is_err(), "{bad}");
    }
}
