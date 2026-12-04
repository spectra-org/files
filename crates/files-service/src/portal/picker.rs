//! The port behind the portal: run a pick, return how it ended. The real
//! one asks the files service for a pick session and starts the picker
//! window for it; the window is a client of that session alone.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use spectra_files_core::model::{PickResult, PickSpec};
use spectra_files_core::protocol::{ClientMsg, ServerMsg};
use spectra_files_core::{launch, paths};
use spectra_rt::BoxFuture;
use spectra_rt::sync::mpsc::UnboundedReceiver;
use spectra_servicekit::link::{Link, connect_or_start};

use crate::open::{Spawn, Spawner};

pub trait Picker: Send + Sync {
    /// `close` fires when the app gave up (the portal's Request.Close).
    fn pick(
        &self,
        spec: PickSpec,
        close: UnboundedReceiver<()>,
    ) -> BoxFuture<'static, anyhow::Result<PickResult>>;
}

pub struct ServicePicker {
    pub socket: PathBuf,
    pub spawner: Arc<dyn Spawner>,
    /// The picker window's argv without the session (qs -p files-pick.qml).
    pub window: Vec<String>,
    pub home: PathBuf,
}

impl Picker for ServicePicker {
    fn pick(
        &self,
        spec: PickSpec,
        mut close: UnboundedReceiver<()>,
    ) -> BoxFuture<'static, anyhow::Result<PickResult>> {
        let sock = self.socket.clone();
        let spawner = self.spawner.clone();
        let window = self.window.clone();
        let home = self.home.clone();
        Box::pin(async move {
            // A picker window of this build needs a service of this build.
            if let Some(s) = crate::cli::current::ensure(&sock, &crate::cli::current::ours())
                .await?
                .say()
            {
                eprintln!("files portal: {s}");
                let log = paths::state_dir(&paths::env)
                    .context("HOME is unset")?
                    .join("service.log");
                crate::cli::current::start_ours(&log)?;
            }
            let mut link = connect_or_start(&sock, start_service).await?;
            link.send(&ClientMsg::Hello {
                client: "portal".into(),
                role: "cli".into(),
                session: None,
            })
            .await?;
            // The window keeps its size per kind (158) and needs it at start.
            let kind = match spec.kind {
                spectra_files_core::model::PickKind::Open => "open",
                _ => "save",
            };
            link.send(&ClientMsg::PickStart { spec }).await?;
            let sid = link
                .until(|m: ServerMsg| match m {
                    ServerMsg::Picking { session } => Some(session),
                    _ => None,
                })
                .await?;
            spawner
                .spawn(&Spawn {
                    argv: window,
                    cwd: home,
                    env: vec![
                        ("SPECTRA_FILES_SESSION".into(), sid.clone()),
                        ("SPECTRA_FILES_PICK_KIND".into(), kind.into()),
                    ],
                })
                .context("the picker window")?;
            wait(&mut link, &sid, &mut close).await
        })
    }
}

async fn wait(
    link: &mut Link,
    sid: &str,
    close: &mut UnboundedReceiver<()>,
) -> anyhow::Result<PickResult> {
    let mut closed = false;
    loop {
        let asked_to_close = {
            let picked = link.until(|m: ServerMsg| match m {
                ServerMsg::Picked { session, result } if session == sid => Some(result),
                _ => None,
            });
            spectra_rt::select! {
                r = picked => return r,
                c = close.recv(), if !closed => c.is_some(),
            }
        };
        closed = true;
        if asked_to_close {
            link.send(&ClientMsg::PickCancel {
                session: sid.to_string(),
            })
            .await?;
        }
    }
}

fn start_service() -> anyhow::Result<()> {
    let env = &paths::env;
    let bin = launch::service_binary(env, launch::own_dir().as_deref());
    let log = paths::state_dir(env)
        .context("HOME is unset")?
        .join("service.log");
    if let Some(d) = log.parent() {
        std::fs::create_dir_all(d)?;
    }
    launch::start_service(env, &bin, &["serve"], &log)?;
    Ok(())
}
