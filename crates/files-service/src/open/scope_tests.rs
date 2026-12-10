use super::*;
use crate::open::Spawner;

fn argv(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn unit_name_follows_the_xdg_scheme() {
    assert_eq!(unit_name("mpv", 0xab), "app-spectra-mpv-000000ab.scope");
    assert_eq!(
        unit_name("org.gnome.Nautilus.desktop", 1),
        "app-spectra-org.gnome.Nautilus-00000001.scope"
    );
    // `-` separates the scheme's fields; `/` and spaces are not allowed.
    assert_eq!(
        unit_name("xdg-open", 2),
        "app-spectra-xdg\\x2dopen-00000002.scope"
    );
    assert_eq!(unit_name("", 4), "app-spectra-app-00000004.scope");
    assert!(unit_name(&"-".repeat(500), 5).len() <= 255);
}

#[test]
fn app_name_is_the_program_never_a_path() {
    assert_eq!(
        app_name(&argv(&["sh", "-c", "xdg-open '/home/a/x y.pdf'"])),
        "xdg-open"
    );
    assert_eq!(
        app_name(&argv(&["xdg-terminal-exec", "sh", "-c", "$EDITOR '/a'"])),
        "xdg-terminal-exec"
    );
    assert_eq!(
        app_name(&argv(&["/usr/bin/fish", "-c", "/opt/mpv/bin/mpv a"])),
        "mpv"
    );
    assert_eq!(app_name(&argv(&["kitty", "/bin/fish"])), "kitty");
    assert_eq!(app_name(&[]), "");
}

#[test]
fn scoped_argv_runs_the_program_through_systemd_run() {
    assert_eq!(
        scoped_argv(
            "app-spectra-x-00000001.scope",
            Path::new("/run/m"),
            &argv(&["sh", "-c", "xdg-open '/a'"])
        ),
        argv(&[
            "systemd-run",
            "--user",
            "--scope",
            "--slice=app.slice",
            "--unit=app-spectra-x-00000001.scope",
            "--collect",
            "--quiet",
            "--",
            "sh",
            "-c",
            "rm -f \"$0\"; exec \"$@\"",
            "/run/m",
            "sh",
            "-c",
            "xdg-open '/a'",
        ])
    );
}

fn exe(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn probe_needs_systemd_run_and_the_user_manager() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    let run = dir.path().join("run");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(run.join("systemd")).unwrap();
    let path = std::ffi::OsString::from(format!("/nonexistent:{}", bin.display()));
    assert!(!probe(Some(&path), Some(&run)));
    exe(&bin.join("systemd-run"), "#!/bin/sh\n");
    assert!(!probe(Some(&path), Some(&run)));
    std::fs::write(run.join("systemd/private"), "").unwrap();
    assert!(probe(Some(&path), Some(&run)));
    assert!(!probe(Some(&path), None));
    assert!(!probe(None, Some(&run)));
}

/// A stub systemd-run (`fake`, logs its argv to `dir`/sr.log) and a stub
/// xdg-open (appends its argument to `dir`/opened) first on PATH; the
/// opener's `sh -c "xdg-open '<file>'"`, as `open::command` makes it.
fn rig(dir: &Path, fake: &str) -> Spawn {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    exe(&bin.join("systemd-run"), fake);
    exe(
        &bin.join("xdg-open"),
        "#!/bin/sh\necho \"$1\" >>\"$(dirname \"$0\")/../opened\"\n",
    );
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Spawn {
        argv: argv(&["sh", "-c", "xdg-open '/a b.pdf'"]),
        cwd: dir.to_path_buf(),
        env: vec![("PATH".into(), path)],
    }
}

fn opened(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("opened"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

fn markers(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".spectra-launch-")
        })
        .count()
}

/// Logs its argv, drops the options up to `--` and execs the rest, as
/// `systemd-run --scope` does once the scope is made.
const WORKING: &str = "#!/bin/sh\necho \"$@\" >\"$(dirname \"$0\")/../sr.log\"\nwhile [ \"$1\" != -- ]; do shift; done; shift\nexec \"$@\"\n";

#[test]
fn an_opener_goes_through_its_own_scope() {
    let dir = tempfile::tempdir().unwrap();
    let s = rig(dir.path(), WORKING);
    let st = run_with(&s, &app_name(&s.argv), Some((dir.path(), 9))).unwrap();
    assert!(st.success());
    assert_eq!(opened(dir.path()), ["/a b.pdf"]);
    assert_eq!(markers(dir.path()), 0);
    let log = std::fs::read_to_string(dir.path().join("sr.log")).unwrap();
    assert!(log.starts_with(
        "--user --scope --slice=app.slice --unit=app-spectra-xdg\\x2dopen-00000009.scope"
    ));
}

#[test]
fn a_failing_systemd_run_opens_it_directly() {
    let dir = tempfile::tempdir().unwrap();
    let s = rig(
        dir.path(),
        "#!/bin/sh\necho 'Failed to connect to bus' >&2\nexit 1\n",
    );
    assert!(
        run_with(&s, "xdg-open", Some((dir.path(), 10)))
            .unwrap()
            .success()
    );
    assert_eq!(opened(dir.path()), ["/a b.pdf"]);
    assert_eq!(markers(dir.path()), 0);
}

#[test]
fn a_program_failing_in_its_scope_is_not_started_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = rig(dir.path(), WORKING);
    s.argv[2] = "xdg-open x; exit 3".into();
    let st = run_with(&s, "xdg-open", Some((dir.path(), 11))).unwrap();
    assert_eq!(st.code(), Some(3));
    assert_eq!(opened(dir.path()), ["x"]);
}

#[test]
fn without_systemd_it_opens_directly_in_its_own_group() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = rig(dir.path(), "#!/bin/sh\nexit 99\n");
    assert!(run_with(&s, "xdg-open", None).unwrap().success());
    assert_eq!(opened(dir.path()), ["/a b.pdf"]);
    assert!(!dir.path().join("sr.log").exists());
    s.argv = argv(&[
        "sh",
        "-c",
        "set -- $(cat /proc/$$/stat); [ \"$5\" = \"$$\" ]",
    ]);
    assert!(run_with(&s, "sh", None).unwrap().success());
}

#[test]
fn an_empty_command_is_an_error() {
    let s = Spawn {
        argv: Vec::new(),
        cwd: "/".into(),
        env: Vec::new(),
    };
    assert!(run_with(&s, "x", None).is_err());
    assert!(super::super::SystemSpawner.open(&s).is_err());
}
