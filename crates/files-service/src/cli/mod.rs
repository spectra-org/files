//! `spectra-files`: the service, the window, the portal and a few commands
//! for scripts and checks. Arguments are read by hand (a handful of words,
//! as the other apps).

pub mod app;
mod control;
pub mod current;

use anyhow::{Context, bail};
use spectra_files_core::paths;

pub const USAGE: &str = "\
spectra-files: Spectra's file manager (works like yazi) and its service (153)

usage: spectra-files <command>
  serve                    run the service (the window and the portal start it)
  app [open|toggle|close|quit] [--qs <path>] [--shell-dir <dir>]
                           the window (started when none runs; close hides
                           it, quit ends the app)
  portal                   the FileChooser portal backend (xdg-desktop-portal
                           starts it; see programs.spectra.files.portal)
  status                   running tasks and open file dialogs (counts), and
                           whether it is limited to a live check's folders
  tasks                    the task list
  run [--session <id>] [--rows] <command>...
                           run commands in a session as its window would
                           (`run 'arrow next' yank`); for checks and scripts;
                           --rows also prints the rows shown (name, mode,
                           owner, group)
  preview <file> [<dir>]   a file's preview as JSON, as the window gets it
                           (pictures go to <dir>, default the current one)
  open <path>              the window at a folder, or at a file in its
                           folder (a Nextcloud conflict copy: its overlay)
  keymap                   the key table as JSON (yazi's defaults, your config
                           merged, what is not supported yet and why)
  quit                     stop the service (running tasks stop with it)

config: SPECTRA_FILES_CONFIG, else ~/.config/spectra/files.toml, else the
[files] table of Spectra's ~/.config/spectra/config.toml
";

#[derive(Debug, PartialEq)]
pub enum Cmd {
    Serve,
    App(spectra_qsapp::Args),
    Portal,
    Status,
    Tasks,
    Run {
        session: Option<String>,
        cmds: Vec<String>,
        rows: bool,
    },
    /// The window at a folder, or at a file in its folder (174).
    Open {
        path: String,
    },
    Keymap,
    Preview {
        file: String,
        dir: Option<String>,
    },
    Quit,
    Help,
}

pub fn parse(args: Vec<String>) -> anyhow::Result<Cmd> {
    let mut it = args.into_iter();
    let Some(cmd) = it.next() else {
        return Ok(Cmd::App(spectra_qsapp::Args::parse(Vec::<String>::new())?));
    };
    let c = match cmd.as_str() {
        "-h" | "--help" | "help" => Cmd::Help,
        "serve" => Cmd::Serve,
        "app" => Cmd::App(spectra_qsapp::Args::parse(it.by_ref())?),
        "portal" => Cmd::Portal,
        "status" => Cmd::Status,
        "tasks" => Cmd::Tasks,
        "run" => {
            let mut session = None;
            let mut cmds = Vec::new();
            let mut rows = false;
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--session" => session = Some(it.next().context("--session needs an id")?),
                    "--rows" => rows = true,
                    _ => cmds.push(a),
                }
            }
            if cmds.is_empty() {
                bail!("run needs a command");
            }
            Cmd::Run {
                session,
                cmds,
                rows,
            }
        }
        "open" => Cmd::Open {
            path: it.next().context("open needs a path")?,
        },
        "keymap" => Cmd::Keymap,
        "preview" => Cmd::Preview {
            file: it.next().context("preview needs a file")?,
            dir: it.next(),
        },
        "quit" => Cmd::Quit,
        other => bail!("unknown command {other:?}\n\n{USAGE}"),
    };
    if let Some(extra) = it.next() {
        bail!("{cmd}: unexpected {extra:?}");
    }
    Ok(c)
}

/// The service's socket.
pub fn socket() -> anyhow::Result<std::path::PathBuf> {
    paths::socket(&paths::env).context("XDG_RUNTIME_DIR is unset (or set SPECTRA_SOCKET)")
}

pub async fn run(cmd: Cmd) -> anyhow::Result<()> {
    match cmd {
        Cmd::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Cmd::Serve | Cmd::Portal => bail!("runs in main"),
        Cmd::App(args) => {
            // The window must not meet a service of another build (108).
            if matches!(
                args.verb,
                spectra_qsapp::Verb::Open | spectra_qsapp::Verb::Toggle
            ) {
                let out = current::ensure(&socket()?, &current::ours()).await?;
                if let Some(s) = out.say() {
                    eprintln!("{s}");
                    let log = paths::state_dir(&paths::env)
                        .context("HOME is unset")?
                        .join("service.log");
                    current::start_ours(&log)?;
                }
            }
            app::run(args)
        }
        Cmd::Open { path } => {
            let path = std::path::absolute(&path)?;
            let sock = socket()?;
            let log = paths::state_dir(&paths::env)
                .context("HOME is unset")?
                .join("service.log");
            let out = current::ensure(&sock, &current::ours()).await?;
            if let Some(s) = out.say() {
                eprintln!("{s}");
                current::start_ours(&log)?;
            } else if spectra_servicekit::link::Link::connect(&sock)
                .await
                .is_err()
            {
                current::start_ours(&log)?;
            }
            control::show(&path).await?;
            app::run(spectra_qsapp::Args::parse(vec!["open".to_string()])?)
        }
        Cmd::Status => control::status().await,
        Cmd::Tasks => control::tasks().await,
        Cmd::Run {
            session,
            cmds,
            rows,
        } => control::run(session, cmds, rows).await,
        Cmd::Quit => control::quit().await,
        Cmd::Preview { file, dir } => preview(&file, dir.as_deref()).await,
        Cmd::Keymap => {
            let cfg =
                spectra_files_core::config::load(&spectra_files_core::config::source(&paths::env))?;
            println!("{}", crate::keymap::json(&cfg.keymap));
            Ok(())
        }
    }
}

/// One preview, as the window would get it (checks, the gallery).
async fn preview(file: &str, dir: Option<&str>) -> anyhow::Result<()> {
    let path = std::path::absolute(file)?;
    let entry = crate::fs::stat(&path).with_context(|| format!("{file}: not found"))?;
    if entry.dir {
        bail!("{file}: a folder (its preview is its rows)");
    }
    let key = crate::preview::Key::of(&path).context("not found")?;
    let dir = std::path::absolute(dir.unwrap_or("."))?;
    let p = crate::preview::make(crate::preview::Job {
        picture: key.picture(&dir),
        path,
        entry,
    })
    .await;
    println!("{}", serde_json::to_string(&p)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> anyhow::Result<Cmd> {
        parse(a.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn commands_parse() {
        assert_eq!(p(&["serve"]).unwrap(), Cmd::Serve);
        assert_eq!(p(&["portal"]).unwrap(), Cmd::Portal);
        assert!(matches!(p(&[]).unwrap(), Cmd::App(_)));
        assert_eq!(
            p(&["run", "--session", "pick-1", "arrow next", "open"]).unwrap(),
            Cmd::Run {
                session: Some("pick-1".into()),
                cmds: vec!["arrow next".into(), "open".into()],
                rows: false,
            }
        );
        assert!(matches!(
            p(&["run", "--rows", "noop"]).unwrap(),
            Cmd::Run { rows: true, .. }
        ));
        assert!(p(&["run"]).is_err());
        assert_eq!(p(&["open", "/x"]).unwrap(), Cmd::Open { path: "/x".into() });
        assert!(p(&["open"]).is_err());
        assert!(p(&["nope"]).is_err());
        assert!(p(&["status", "x"]).is_err());
    }
}
