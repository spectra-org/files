//! The files service: `spectra-files serve`, one per socket. It owns the
//! manager (every session's tabs), the task queue and the folder watch; the
//! window, the portal and the CLI are its clients (`clients`). Config:
//! files.toml or Spectra's `[files]`, watched. Stops on `quit`,
//! SIGTERM/SIGINT, or when no client was connected for `IDLE` and no task
//! runs.

pub mod auth;
mod clients;
pub mod core;
pub mod previews;

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use spectra_files_core::config::{self, Config, Source};
use spectra_files_core::protocol::{ServerMsg, VERSION, line};
use spectra_rt::sync::mpsc;
use spectra_rt::time::Instant;

use crate::manager::Manager;
use crate::open::Spawner;
use crate::tasks::Tasks;
use crate::trash::Trash;
use crate::watch::{NoWatch, NotifyWatch, Watch};
use core::{Core, In};

const IDLE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(100);

pub struct Opts {
    pub socket: PathBuf,
    pub source: Box<dyn Fn() -> Source + Send>,
    pub home: PathBuf,
    pub spawner: Arc<dyn Spawner>,
    pub trash: Option<Trash>,
    /// Where it may look and write (`Roots::process()`; tests: all).
    pub roots: crate::roots::Roots,
    /// Watch folders with inotify (tests: off).
    pub watch: bool,
    /// Watch for screen shares (`share`; tests: off).
    pub share: Option<crate::share::Env>,
    /// Devices and servers: the GIO adapter, `NoMounts`, or tests' fake.
    pub mounts: Option<crate::places::MountsFactory>,
    /// The connect app's socket ("Send to <phone>" tasks; None: no phones).
    pub phone: Option<PathBuf>,
    /// Where kdeconnectd is looked for while the connect app does not answer
    /// (179; tests: `Off` or a private bus, never the session bus).
    pub kdeconnect: crate::places::connect::kde::Bus,
    /// The keyring for "remember forever" (tests: a `FakeStore` or none).
    pub secrets: Option<Arc<dyn spectra_secret::SecretStore>>,
    /// Files' state dir (recent servers); where Places reads XDG files.
    pub state: Option<PathBuf>,
    pub places_env: Option<crate::manager::places::PlacesEnv>,
    /// Desktop notifications (`[notify]`; tests: a fake or none).
    pub notifier: Option<Arc<dyn crate::notify::Notifier>>,
    /// The system clipboard (Ctrl+C, Ctrl+X write it, Ctrl+V reads it; tests: a fake or none).
    pub clipboard: Option<Arc<dyn crate::clipboard::Clipboard>>,
    /// A server's user and group names (None: over ssh).
    pub lookup: Option<Arc<dyn crate::places::owners::Lookup>>,
    /// The Nextcloud sync service's socket and the shared accounts file
    /// (174; tests: a fake service or none).
    pub nextcloud: Option<PathBuf>,
    pub accounts: Option<PathBuf>,
    /// The runtime dir the official Nextcloud client's socket is in
    /// (179; tests: a temp dir with a fake client, or none).
    pub nc_runtime: Option<PathBuf>,
    pub shutdown: Pin<Box<dyn Future<Output = ()>>>,
}

fn load(src: &Source) -> Option<Config> {
    match config::load(src) {
        Ok(c) => Some(c),
        Err(e) => {
            eprintln!("files: config: {e:#}");
            None
        }
    }
}

/// Beside the socket, one per service (`spectra-files.sock.previews`).
fn previews_dir(socket: &std::path::Path) -> PathBuf {
    let mut d = socket.as_os_str().to_owned();
    d.push(".previews");
    d.into()
}

pub async fn serve(mut o: Opts) -> anyhow::Result<()> {
    let Some(bound) = spectra_servicekit::socket::claim(&o.socket, Duration::from_secs(3)).await?
    else {
        eprintln!("files: one is already running ({})", o.socket.display());
        return Ok(());
    };
    eprintln!(
        "files: service {} on {}",
        std::process::id(),
        o.socket.display()
    );
    let src = (o.source)();
    let cfg = load(&src).unwrap_or_default();
    crate::fs::icons::set_overrides(&cfg.icons, &o.home);
    let (tx, mut rx) = mpsc::unbounded_channel::<In>();
    let done = tx.clone();
    let clipboard = o.clipboard.take();
    let tasks = Tasks::new(
        cfg.tasks.file_workers as usize,
        o.trash.clone(),
        Arc::new(move |id, r| {
            let _ = done.send(In::TaskDone { id, r });
        }),
    )
    .with_spawner(o.spawner.clone());
    let tasks = match &clipboard {
        Some(c) => tasks.with_clipboard(c.clone()),
        None => tasks,
    };
    let watch: Box<dyn Watch> = if o.watch {
        let w = tx.clone();
        Box::new(NotifyWatch::new(move |d| {
            let _ = w.send(In::Changed(d));
        }))
    } else {
        Box::new(NoWatch)
    };
    let core = Core::new(
        Manager::new(cfg, o.home.clone()),
        tasks.with_roots(o.roots.clone()),
        o.spawner.clone(),
        watch,
        previews::Previews::new(previews_dir(&o.socket), tx.clone()),
    );
    let mut core = core;
    core.m.source = src.clone();
    core.m.roots = o.roots.clone();
    core.m.trash = o.trash.take();
    core.m.connect_socket = o.phone.take();
    core.m.kde_bus = o.kdeconnect.clone();
    // Bulk edits' lists beside the socket (the runtime dir: this user only).
    core.m.tmp = {
        let mut d = o.socket.as_os_str().to_owned();
        d.push(".edits");
        d.into()
    };
    if let Some(env) = o.places_env.take() {
        core.m.env = env;
        core.m.refresh_places();
    }
    let mounts = match o.mounts.take() {
        Some(make) => {
            let m = tx.clone();
            make(Box::new(move |ev| {
                let _ = m.send(In::Mount(ev));
            }))
        }
        None => Box::new(crate::places::FakeMounts::default()) as Box<dyn crate::places::Mounts>,
    };
    let mut core = core.with_places(mounts, o.secrets.take(), tx.clone(), o.state.take());
    if let Some(l) = o.lookup.take() {
        core = core.with_lookup(l);
    }
    core.notifier = o.notifier.take();
    core.clipboard = clipboard;
    let mut core = core.with_nextcloud(o.nextcloud.take(), o.accounts.take(), o.nc_runtime.take());
    let me = spectra_files_core::launch::Build::running();
    let hello = line(&ServerMsg::Hello {
        version: VERSION,
        pid: std::process::id(),
        build: me.id,
        exe: me.exe,
        roots: o.roots.limited().map(|r| r.len() as u32),
    });
    let mut bound = Some(bound);
    let mut server = Some(spectra_rt::spawn(clients::serve(
        bound.as_ref().unwrap().listener.clone(),
        tx.clone(),
        hello,
    )));
    let shares = o.share.take().map(|env| {
        let s = tx.clone();
        spectra_rt::spawn(crate::share::watch(env, move |seen| {
            let _ = s.send(In::Share(seen));
        }))
    });
    let mut cfg_watch = spectra_servicekit::watch::Watch::new(src, None);
    let mut alone_since: Option<Instant> = None;
    let mut ticks = 0u32;
    loop {
        spectra_rt::select! {
            m = rx.recv() => match m {
                Some(i) => core.handle(i),
                None => break,
            },
            () = spectra_rt::time::sleep(TICK) => {
                core.handle(In::Tick);
                // Retired: the socket goes a tick after the clients' `bye`,
                // so a service of the new build can claim it.
                if core.retire && bound.is_some() {
                    if let Some(s) = server.take() {
                        s.abort();
                    }
                    bound = None;
                    eprintln!("files: socket released to another build");
                }
                ticks += 1;
                if ticks.is_multiple_of(5)
                    && let Some(new) = cfg_watch.tick((o.source)())
                    && let Some(c) = load(&new)
                {
                    core.m.source = new.clone();
                    eprintln!("files: config reloaded");
                    core.handle(In::Config(Box::new(c)));
                }
                let alone = core.clients() == 0
                    && core.tasks.running() == 0
                    && !core.holds_passwords();
                match (alone, alone_since) {
                    (false, _) => alone_since = None,
                    (true, None) => alone_since = Some(Instant::now()),
                    (true, Some(t)) if t.elapsed() >= IDLE => {
                        eprintln!("files: no client; stopping");
                        break;
                    }
                    _ => {}
                }
            },
            () = &mut o.shutdown => {
                eprintln!("files: stopping");
                break;
            },
        }
        if core.quit {
            eprintln!("files: quit");
            break;
        }
        if core.retire && bound.is_none() && core.tasks.running() == 0 {
            eprintln!("files: retired; stopping");
            break;
        }
    }
    if let Some(s) = server {
        s.abort();
    }
    if let Some(s) = shares {
        s.abort();
    }
    drop(bound);
    Ok(())
}

#[cfg(test)]
mod tests;
