//! The service must be the build of the window and the portal that use it
//! (108): `nix run` or a switch starts a new window while a service of the
//! old store path still answers, and the window then lacks what the new
//! service sends (previews, colours, the group). Before `app` and each
//! pick, a client compares the service's `hello` (`exe`, `build`) with the
//! binary it would start; another build (or protocol) is told to `retire`:
//! it gives up its socket at once, finishes its running tasks (said, never
//! dropped), then stops, and a service of this build starts.

use std::path::Path;
use std::time::Duration;

use spectra_files_core::launch::{self, Build};
use spectra_files_core::model::FilesInfo;
use spectra_files_core::protocol::{ClientMsg, ServerMsg, VERSION};
use spectra_servicekit::link::Link;

const WAIT: Duration = Duration::from_secs(3);

/// Why the service that said `hello` must go, if it must: another protocol,
/// another install, or a rebuild of the same path.
pub fn replace_why(version: u32, theirs: &Build, ours: &Build) -> Option<&'static str> {
    launch::why(version == VERSION, launch::compare(ours, theirs), true)
}

/// What happened, for the user.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// None answers, or it is this build.
    Current,
    /// It was told to go (`why`); `tasks` still run in it until done.
    Retired {
        pid: u32,
        why: &'static str,
        tasks: usize,
    },
}

impl Outcome {
    pub fn say(&self) -> Option<String> {
        match self {
            Outcome::Current => None,
            Outcome::Retired { pid, why, tasks: 0 } => Some(format!(
                "The files service (pid {pid}) was {why}; it stopped and this build starts."
            )),
            Outcome::Retired { pid, why, tasks } => Some(format!(
                "The files service (pid {pid}) was {why}; it finishes its {tasks} running task(s), then stops. This build starts beside it."
            )),
        }
    }
}

/// Replaces a service of another build on `sock` (`ours`: the binary this
/// client starts). Waits until the socket is free again.
pub async fn ensure(sock: &Path, ours: &Build) -> anyhow::Result<Outcome> {
    let Ok(mut l) = Link::connect(sock).await else {
        return Ok(Outcome::Current);
    };
    let hello = l
        .within(WAIT, |m: ServerMsg| match m {
            ServerMsg::Hello {
                version,
                pid,
                build,
                exe,
                ..
            } => Some((version, pid, Build { exe, id: build })),
            _ => None,
        })
        .await;
    let Some((version, pid, theirs)) = hello else {
        return Ok(Outcome::Current);
    };
    let Some(why) = replace_why(version, &theirs, ours) else {
        return Ok(Outcome::Current);
    };
    // Its running tasks, as a host sees them (counts only).
    l.send(&ClientMsg::Hello {
        client: "cli".into(),
        role: "host".into(),
        session: None,
    })
    .await?;
    let tasks = l
        .within(WAIT, |m: ServerMsg| match m {
            ServerMsg::Info(FilesInfo { tasks, .. }) => Some(tasks),
            _ => None,
        })
        .await
        .unwrap_or(0);
    l.send(&ClientMsg::Retire).await?;
    for _ in 0..50 {
        spectra_rt::time::sleep(Duration::from_millis(100)).await;
        if Link::connect(sock).await.is_err() {
            break;
        }
    }
    Ok(Outcome::Retired {
        pid,
        why: match why {
            "another version" => "another protocol version",
            "another install" => "another install (store path)",
            _ => "another build",
        },
        tasks,
    })
}

/// This binary (the window's `app` and the portal are `spectra-files`
/// too): never an inherited `SPECTRA_FILES` of an older install.
pub fn ours() -> Build {
    Build::running()
}

/// After a retire: a service of this build, started now (the window would
/// start the one its `SPECTRA_FILES` names, maybe the old one).
pub fn start_ours(log: &Path) -> anyhow::Result<()> {
    let me = std::env::current_exe()?;
    launch::spawn_detached(&me, &["serve"], log)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(exe: &str, id: &str) -> Build {
        Build {
            exe: exe.into(),
            id: id.into(),
        }
    }

    #[test]
    fn another_store_path_or_rebuild_or_protocol_goes() {
        let ours = b("/nix/store/new-files/bin/.spectra-files-wrapped", "1-2.3");
        assert_eq!(replace_why(VERSION, &ours, &ours), None);
        let old = b("/nix/store/old-files/bin/.spectra-files-wrapped", "4-5.6");
        assert_eq!(replace_why(VERSION, &old, &ours), Some("another install"));
        let rebuilt = b(&ours.exe, "7-8.9");
        assert_eq!(replace_why(VERSION, &rebuilt, &ours), Some("another build"));
        assert_eq!(
            replace_why(VERSION + 1, &ours, &ours),
            Some("another version")
        );
        assert_eq!(
            replace_why(VERSION, &b("", ""), &ours),
            None,
            "unknown: left"
        );
    }

    #[test]
    fn running_tasks_are_said() {
        let o = Outcome::Retired {
            pid: 7,
            why: "another build",
            tasks: 2,
        };
        assert!(o.say().unwrap().contains("finishes its 2 running task(s)"));
        assert_eq!(Outcome::Current.say(), None);
    }
}
