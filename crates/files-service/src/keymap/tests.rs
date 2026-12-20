use spectra_files_core::config::file::parse_files_toml;

fn parse(t: &str) -> spectra_files_core::Config {
    parse_files_toml(t).unwrap()
}

use super::*;

/// The parity test (153): every command of yazi's default keymap is run by
/// the service or the window, or is on the short "not supported" list. A
/// yazi update that adds a command fails here until it is decided.
#[test]
fn every_yazi_default_command_is_decided() {
    let mut unsupported = Vec::new();
    let mut unknown = Vec::new();
    for (layer, entries) in defaults() {
        for e in entries {
            for r in &e.run {
                let (l, r) = (layer.clone(), r.clone());
                match classify(&l, &r) {
                    Where::Unsupported("unknown command") => unknown.push(format!("{l}: {r}")),
                    Where::Unsupported(why) => unsupported.push(format!("{l}: {r} ({why})")),
                    _ => {}
                }
            }
        }
    }
    unsupported.sort();
    unsupported.dedup();
    assert!(unknown.is_empty(), "neither run nor listed: {unknown:#?}");
    if std::env::var_os("FILES_PARITY_PRINT").is_some() {
        println!("not supported in phase 1:\n{}", unsupported.join("\n"));
    }
    assert!(unsupported.len() < 30, "{unsupported:#?}");
}

#[test]
fn service_commands_are_really_run() {
    // Every service command the keymap names is one the manager knows.
    for (layer, entries) in defaults() {
        for e in entries {
            for r in &e.run {
                if classify(&layer, r) == Where::Service {
                    let name = crate::manager::cmd::parse(r).name;
                    assert!(crate::manager::COMMANDS.contains(&name.as_str()), "{r}");
                }
            }
        }
    }
}

#[test]
fn config_merges_like_yazi() {
    let cfg = parse(
        r#"
[keymap.mgr]
prepend_keymap = [
  { on = ["g", "p"], run = "cd ~/Projects", desc = "Go to projects" },
  { on = "k", run = "arrow -2" },
  { on = "<C-z>", run = "noop" },
]
append_keymap = [{ on = "k", run = "arrow -9" }]
[keymap.help]
keymap = [{ on = "<Esc>", run = "close" }]
"#,
    );
    let t = merged(&cfg.keymap);
    let mgr = &t["mgr"];
    assert_eq!(mgr[0].on, ["g", "p"]);
    let k: Vec<_> = mgr.iter().filter(|b| b.on == ["k"]).collect();
    assert_eq!(k.len(), 1);
    assert_eq!(k[0].run, ["arrow -2"], "prepend wins");
    assert!(!mgr.iter().any(|b| b.on == ["<C-z>"]), "noop unbinds");
    assert_eq!(t["help"].len(), 1, "keymap replaces the layer");
    // With Ctrl+z (suspend, never) unbound every mgr key works.
    assert!(mgr.iter().all(|b| b.unsupported.is_none()));
    assert!(mgr.iter().any(|b| b.run == ["pick_accept"]));
}

/// The keys test and the gallery read this table (FILES_BLESS=1 writes it).
#[test]
fn the_fixture_is_the_default_table() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/files-keys-test/keymap.json");
    let want = json(&KeymapConfig::default()) + "\n";
    if std::env::var_os("FILES_BLESS").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    assert!(
        std::fs::read_to_string(&path).ok().as_deref() == Some(want.as_str()),
        "tools/files-keys-test/keymap.json is stale: FILES_BLESS=1 cargo test"
    );
}

#[test]
fn defaults_have_every_layer() {
    let d = defaults();
    for l in LAYERS.iter().chain(&OWN_LAYERS) {
        assert!(!d[*l].is_empty(), "{l}");
    }
    assert!(d["mgr"].len() > 100);
}

/// vim's `u` and Ctrl+r undo and redo; yazi's Ctrl+r (invert selection)
/// moves to Alt+r, and a config can take it back.
#[test]
fn u_and_ctrl_r_undo_and_redo_and_invert_moves_to_alt_r() {
    let run_of = |cfg: &spectra_files_core::Config, on: &str| {
        merged(&cfg.keymap)["mgr"]
            .iter()
            .find(|b| b.on == [on])
            .map(|b| b.run[0].clone())
    };
    let d = parse("");
    assert_eq!(run_of(&d, "u").as_deref(), Some("undo"));
    assert_eq!(run_of(&d, "<C-r>").as_deref(), Some("redo"));
    assert_eq!(run_of(&d, "<A-r>").as_deref(), Some("toggle_all"));
    let yazi = parse(
        "[keymap.mgr]\nprepend_keymap = [{ on = \"<C-r>\", run = \"toggle_all\" }, { on = \"U\", run = \"redo\" }]\n",
    );
    assert_eq!(run_of(&yazi, "<C-r>").as_deref(), Some("toggle_all"));
    assert_eq!(run_of(&yazi, "U").as_deref(), Some("redo"));
}

/// Delete trashes and Shift+Delete deletes, as `d` and `D`, in the file
/// list only: an input line's Delete still deletes the character.
#[test]
fn delete_removes_in_the_list_and_deletes_a_character_in_input() {
    let t = merged(&parse("").keymap);
    let run_of = |layer: &str, on: &str| {
        t[layer]
            .iter()
            .find(|b| b.on == [on])
            .map(|b| b.run[0].clone())
    };
    assert_eq!(run_of("mgr", "<Delete>").as_deref(), Some("remove"));
    assert_eq!(
        run_of("mgr", "<S-Delete>").as_deref(),
        Some("remove --permanently")
    );
    assert_eq!(
        run_of("input", "<Delete>").as_deref(),
        Some("backspace --under")
    );
}
