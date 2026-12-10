//! Where the files app keeps things (see `spectra_servicekit::paths`).

use std::path::PathBuf;

use spectra_servicekit::App;
pub use spectra_servicekit::env::{Env, env};
pub use spectra_servicekit::paths::{config_dir, spectra_config};

pub const APP: App = App {
    name: "files",
    bin: "spectra-files",
    bin_env: "SPECTRA_FILES",
    config_env: "SPECTRA_FILES_CONFIG",
    unit: "spectra-files.service",
};

/// The service's socket; `None` without `XDG_RUNTIME_DIR` (and no `SPECTRA_SOCKET`).
pub fn socket(env: Env) -> Option<PathBuf> {
    APP.socket(env)
}

/// The connect app's names (shell decision 170): Files is a `host` client of
/// its socket (Places, "Send to <phone>"), never of kdeconnectd.
pub const CONNECT: App = App {
    name: "connect",
    bin: "spectra-connect",
    bin_env: "SPECTRA_CONNECT",
    config_env: "SPECTRA_CONNECT_CONFIG",
    unit: "spectra-connect.service",
};

/// The connect app's socket (`<SPECTRA_SOCKET>-connect`, else
/// `$XDG_RUNTIME_DIR/spectra-connect.sock`).
pub fn connect_socket(env: Env) -> Option<PathBuf> {
    CONNECT.socket(env)
}

/// `$XDG_STATE_HOME/spectra/files` (or `~/.local/state/…`).
pub fn state_dir(env: Env) -> Option<PathBuf> {
    APP.state_dir(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn names() {
        let e = |k: &str| -> Option<OsString> {
            match k {
                "SPECTRA_SOCKET" => Some("/tmp/x/s".into()),
                "HOME" => Some("/h".into()),
                _ => None,
            }
        };
        assert_eq!(socket(&e), Some("/tmp/x/s-files".into()));
        assert_eq!(connect_socket(&e), Some("/tmp/x/s-connect".into()));
        assert_eq!(state_dir(&e), Some("/h/.local/state/spectra/files".into()));
    }
}
