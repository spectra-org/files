//! `spectra-files app`: the window is its own Quickshell process,
//! `qs -p <app dir>/files-app.qml` (shell in the repo,
//! share/spectra-files/shell in the package), asked over IPC target
//! `filesapp` or started detached (the kit's spectra-qsapp, as music and
//! calendar). The picker windows of the portal use `files-pick.qml` beside
//! it, one process per pick.

use std::path::PathBuf;

use anyhow::Context;
use spectra_files_core::paths;

pub const SPEC: spectra_qsapp::Spec = spectra_qsapp::Spec {
    name: "files app",
    entry: "files-app.qml",
    target: "filesapp",
    shell_id: "spectra-files",
    shell_dir_env: "SPECTRA_FILES_SHELL_DIR",
    beside: &["../share/spectra-files/shell", "../../shell"],
    fallback: "shell",
    service_env: "SPECTRA_FILES",
};

/// Runs `app …`; the app's output goes to `files/app.log` in the state dir.
pub fn run(args: spectra_qsapp::Args) -> anyhow::Result<()> {
    let log = paths::state_dir(&paths::env)
        .context("HOME is unset; set XDG_STATE_HOME")?
        .join("app.log");
    spectra_qsapp::command(&SPEC, args, &log)
}

/// The picker window's argv: `qs -p <dir>/files-pick.qml`.
pub fn picker_argv() -> Vec<String> {
    let entry: PathBuf = SPEC.default_dir().join("files-pick.qml");
    let qs = spectra_qsapp::qs::qs_for(None, &entry);
    vec![
        qs.to_string_lossy().into_owned(),
        "-p".into(),
        entry.to_string_lossy().into_owned(),
    ]
}
