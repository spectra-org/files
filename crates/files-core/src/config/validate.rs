//! Checks of the files config: ranges and shapes serde cannot say.

use anyhow::bail;

use super::Config;

impl Config {
    pub fn validate(&self) -> anyhow::Result<()> {
        let r = &self.mgr.ratio;
        if r.len() != 3 || r.iter().any(|&w| w > 100) || r[1] == 0 {
            bail!("files: mgr.ratio must be three widths up to 100, the middle one above 0");
        }
        if self.mgr.scrolloff > 50 {
            bail!("files: mgr.scrolloff must be 0-50");
        }
        if !(1..=16).contains(&self.tasks.file_workers) {
            bail!("files: tasks.file_workers must be 1-16");
        }
        if self.terminal.is_empty() || self.terminal[0].trim().is_empty() {
            bail!("files: terminal must name a program");
        }
        for (name, list) in &self.opener {
            if list.iter().any(|o| o.run.trim().is_empty()) {
                bail!("files: opener.{name}: run must not be empty");
            }
        }
        for (layer, keys) in self.keymap.layers() {
            for e in keys.all() {
                if e.on.is_empty() || e.run.is_empty() {
                    bail!("files: keymap.{layer}: every entry needs `on` and `run`");
                }
            }
        }
        let c = &self.nextcloud.client;
        if c.is_empty() || c.contains('/') || c == "." || c == ".." {
            bail!(
                "files: nextcloud.client must be a folder name (the client's, e.g. \"Nextcloud\")"
            );
        }
        if !(1..=600).contains(&self.remote.poll_secs) {
            bail!("files: remote.poll_secs must be 1-600");
        }
        if self.remote.reconnect_tries > 50 {
            bail!("files: remote.reconnect_tries must be 0-50");
        }
        for s in &self.places.servers {
            if !s.uri.contains("://") {
                bail!(
                    "files: places.servers: {:?} is not a URI (sftp://host/…)",
                    s.uri
                );
            }
            if crate::uri::Uri::parse(&s.uri).is_some_and(|u| u.password) {
                bail!(
                    "files: places.servers: no password in a URI (they are asked and kept in the keyring)"
                );
            }
            let p = &s.sftp_server;
            if p.contains(['\'', '"', '\\', '\n', '`', '$'])
                || (!p.is_empty() && !p.starts_with('/'))
            {
                bail!("files: places.servers: sftp_server must be an absolute path without quotes");
            }
        }
        if self.places.recent_max > 50 {
            bail!("files: places.recent_max must be 0-50");
        }
        if self.notify.task_secs > 3600 {
            bail!("files: notify.task_secs must be 0-3600");
        }
        for b in &self.places.bookmarks {
            if b.path.trim().is_empty() {
                bail!("files: places.bookmarks: path must not be empty");
            }
        }
        Ok(())
    }
}
