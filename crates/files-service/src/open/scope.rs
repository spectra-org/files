//! Starting a program for the user outside the service's cgroup: in its
//! own transient systemd scope under `app.slice`, named
//! `app-spectra-<id>-<random>.scope` (the XDG scheme other launchers use),
//! so a restart of the files service does not kill what it opened. Without
//! a systemd user manager (or `systemd-run`), or when systemd-run fails
//! before the program runs, it starts directly, in its own process group.
//! The same rule as the shell's `spectra_core::launch` and the kit's
//! `AppScope.qml` (shell decision 169); keep them alike.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use super::Spawn;

/// The scope's unit name. The id is escaped like `systemd-escape`, `-`
/// included (it separates the scheme's fields); a trailing `.desktop` goes.
pub fn unit_name(name: &str, random: u32) -> String {
    let id = name.strip_suffix(".desktop").unwrap_or(name);
    let id = if id.is_empty() { "app" } else { id };
    let mut esc = String::new();
    for b in id.bytes() {
        // "app-spectra-" + id + "-xxxxxxxx.scope" stays within 255 bytes.
        if esc.len() > 200 {
            break;
        }
        if b.is_ascii_alphanumeric() || b == b':' || b == b'_' || b == b'.' {
            esc.push(b as char);
        } else {
            let _ = write!(esc, "\\x{b:02x}");
        }
    }
    format!("app-spectra-{esc}-{random:08x}.scope")
}

/// What names the scope: the program, or for `<shell> -c <line>` the
/// line's first word (an opener's `xdg-open`, not `sh`); no folders.
pub fn app_name(argv: &[String]) -> String {
    let word = match argv {
        [_, c, line, ..] if c == "-c" => line.split_whitespace().next().unwrap_or(""),
        [bin, ..] => bin.as_str(),
        [] => "",
    };
    let word = word.trim_matches(|c| c == '\'' || c == '"');
    word.rsplit('/').next().unwrap_or(word).to_string()
}

/// `argv` run by `systemd-run` in the scope `unit`. `--scope` makes the
/// scope, then execs in place (same pid, environment and cwd): a small
/// `sh` that deletes `marker` and execs the program. A marker still there
/// after systemd-run ended means the program never ran.
pub fn scoped_argv(unit: &str, marker: &Path, argv: &[String]) -> Vec<String> {
    let mut out: Vec<String> = [
        "systemd-run",
        "--user",
        "--scope",
        "--slice=app.slice",
        &format!("--unit={unit}"),
        "--collect",
        "--quiet",
        "--",
        "sh",
        "-c",
        "rm -f \"$0\"; exec \"$@\"",
        &marker.to_string_lossy(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    out.extend(argv.iter().cloned());
    out
}

/// Whether a scope can be made: `systemd-run` on `path` and a user
/// manager (its private socket in `runtime_dir`).
pub fn probe(path: Option<&OsStr>, runtime_dir: Option<&Path>) -> bool {
    let manager = runtime_dir.is_some_and(|d| d.join("systemd/private").exists());
    let run = path.is_some_and(|p| {
        std::env::split_paths(p).any(|d| {
            std::fs::metadata(d.join("systemd-run"))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    });
    manager && run
}

fn random() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
    );
    h.finish() as u32
}

/// Runs `s` until it ends: in a scope named after `name` when `scope`
/// gives the marker's folder and the scope's random part, else (or when
/// systemd-run fails before the program runs) directly.
pub fn run_with(s: &Spawn, name: &str, scope: Option<(&Path, u32)>) -> std::io::Result<ExitStatus> {
    if let Some((dir, random)) = scope {
        let unit = unit_name(name, random);
        let marker = dir.join(format!(".spectra-launch-{random:08x}"));
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker);
        if made.is_ok() {
            let scoped = Spawn {
                argv: scoped_argv(&unit, &marker, &s.argv),
                ..s.clone()
            };
            let status = super::spawner::command(&scoped)?
                .spawn()
                .and_then(|mut c| c.wait());
            if !marker.exists() {
                return status;
            }
            let _ = std::fs::remove_file(&marker);
            let why = match status {
                Ok(s) => s.to_string(),
                Err(e) => e.to_string(),
            };
            eprintln!("files: systemd-run failed for {unit} ({why}); starting it directly");
        }
    }
    super::spawner::command(s)?.spawn()?.wait()
}

/// `run_with` a scope when systemd is there (markers in the runtime dir).
pub fn run(s: &Spawn, name: &str) -> std::io::Result<ExitStatus> {
    let rt = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let systemd = probe(std::env::var_os("PATH").as_deref(), rt.as_deref());
    match rt.filter(|_| systemd) {
        Some(dir) => run_with(s, name, Some((&dir, random()))),
        None => run_with(s, name, None),
    }
}

#[cfg(test)]
#[path = "scope_tests.rs"]
mod tests;
