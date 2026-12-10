//! The shared Nextcloud account's app password for GVfs (NP1): when GVfs
//! asks for Places' account row, it is read where the account keeps it
//! (`<state>/spectra/accounts.json` says: the keyring at `spectra/<name>`,
//! or a config's `password_file` / `password_command`), handed to GVfs
//! once with "never save", and dropped. Files never keeps it (not in its
//! memory, not in its own keyring entry) and never prompts for an unlock.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_accounts::shared::{self, Shared};
use spectra_secret::SecretStore;

/// The shared accounts file (`$XDG_STATE_HOME/spectra/accounts.json`).
pub fn shared_file(env: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let state = env("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local/state"))
        })?;
    Some(shared::path(&state))
}

/// The account named `name` (else the first Nextcloud one).
pub fn account(file: &Path, name: &str) -> Option<Shared> {
    let f = shared::read(file).ok()?;
    f.find(name)
        .filter(|a| a.kind == "nextcloud")
        .or_else(|| f.first("nextcloud"))
        .cloned()
}

/// The account's user and app password; `None` when it has none here (a
/// locked keyring counts as none: nothing prompts).
pub async fn password(a: &Shared, store: &Arc<dyn SecretStore>) -> Option<String> {
    a.secret_ref()
        .resolve(store)
        .await
        .ok()
        .filter(|p| !p.is_empty())
}
