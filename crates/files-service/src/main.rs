//! `spectra-files`: see `cli::USAGE`.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use spectra_files::cli::{self, Cmd};
use spectra_files::open::SystemSpawner;
use spectra_files::portal::{self, ServicePicker};
use spectra_files::service;
use spectra_files::trash::Trash;
use spectra_files_core::{config, paths};

fn home() -> anyhow::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("HOME is unset")
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = cli::parse(args).and_then(|cmd| match cmd {
        Cmd::Portal => portal::run(Arc::new(ServicePicker {
            socket: cli::socket()?,
            spawner: Arc::new(SystemSpawner),
            window: cli::app::picker_argv(),
            home: home()?,
        })),
        cmd => spectra_rt::block_on(async move {
            match cmd {
                Cmd::Serve => serve().await,
                other => cli::run(other).await,
            }
        }),
    });
    match r {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("spectra-files: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

async fn serve() -> anyhow::Result<()> {
    use spectra_files::places::connect::kde::Bus;
    let phone = paths::connect_socket(&paths::env);
    service::serve(service::Opts {
        socket: cli::socket()?,
        source: Box::new(|| config::source(&paths::env)),
        home: home()?,
        spawner: Arc::new(SystemSpawner),
        trash: Trash::from_env(&paths::env),
        roots: spectra_files::roots::Roots::process().clone(),
        watch: true,
        share: spectra_files::share::Env::from_process(),
        shutdown: spectra_servicekit::signal::shutdown()?,
        mounts: Some(spectra_files::places::system(phone.clone(), Bus::Session)),
        phone,
        kdeconnect: Bus::Session,
        secrets: Some(Arc::new(spectra_secret::Keyring::session("Spectra files"))),
        state: paths::state_dir(&paths::env),
        places_env: Some(places_env()?),
        notifier: Some(Arc::new(spectra_files::notify::DbusNotifier::default())),
        lookup: None,
        nextcloud: service::core::nextcloud_socket(),
        accounts: service::core::accounts_file(),
        nc_runtime: std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
        clipboard: Some(Arc::new(spectra_files::clipboard::WlClipboard)),
    })
    .await
}

/// Where Places reads from: XDG config and data, `~/.ssh/config`, GVfs'
/// FUSE root.
fn places_env() -> anyhow::Result<spectra_files::manager::places::PlacesEnv> {
    let home = home()?;
    let var = |k: &str, d: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(d))
    };
    Ok(spectra_files::manager::places::PlacesEnv {
        config_home: var("XDG_CONFIG_HOME", ".config"),
        data_home: var("XDG_DATA_HOME", ".local/share"),
        ssh_config: home.join(".ssh/config"),
        gvfs: spectra_files::places::remote::root().map(PathBuf::from),
        sudo: spectra_files::places::remote::sudo_root().map(PathBuf::from),
    })
}
