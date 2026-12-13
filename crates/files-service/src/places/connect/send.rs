//! "Send to <phone>": files handed to kdeconnectd's share plugin through the
//! connect app, one `share` each, on a task's thread with its own connection.
//! KDE Connect says when kdeconnectd took a file, not when the phone has
//! it (and nothing in between): the task counts files taken, no bytes.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{kde, wire};
use crate::ops::Ctl;

/// How long one file may take to be taken (kdeconnectd answers at once).
const WAIT: Duration = Duration::from_secs(30);

/// A file's `file://` URL (what makes kdeconnectd send the file, not a link).
pub fn url(p: &Path) -> String {
    format!("file://{}", crate::trash::encode_path(p))
}

/// Sends `paths` to phone `device` through the connect app, else straight
/// to kdeconnectd on `bus` (179); counts each one kdeconnectd took.
pub fn run(
    socket: &Path,
    bus: &kde::Bus,
    device: &str,
    paths: &[PathBuf],
    ctl: &Ctl,
) -> Result<(), String> {
    match UnixStream::connect(socket) {
        Ok(s) => via_app(s, device, paths, ctl)?,
        Err(_) => spectra_rt::block_on(kde::share(bus, device, paths, ctl))?,
    }
    ctl.log.lock().unwrap().push(format!(
        "KDE Connect took {} file{}; it does not say when the phone has them",
        paths.len(),
        if paths.len() == 1 { "" } else { "s" }
    ));
    Ok(())
}

fn via_app(s: UnixStream, device: &str, paths: &[PathBuf], ctl: &Ctl) -> Result<(), String> {
    let gone = |e: std::io::Error| format!("spectra-connect: {e}");
    s.set_read_timeout(Some(WAIT)).map_err(gone)?;
    let mut w = s.try_clone().map_err(gone)?;
    let mut lines = BufReader::new(s).lines();
    let mut say = |m: &wire::ClientMsg| -> Result<(), String> {
        w.write_all(spectra_servicekit::wire::line(m).as_bytes())
            .map_err(gone)
    };
    say(&wire::ClientMsg::hello())?;
    for (i, p) in paths.iter().enumerate() {
        ctl.cancelled().map_err(|e| e.to_string())?;
        let seq = i as u64 + 1;
        say(&wire::ClientMsg::Share {
            seq,
            device: device.into(),
            url: url(p),
        })?;
        loop {
            let l = lines
                .next()
                .ok_or("spectra-connect went away")?
                .map_err(gone)?;
            match serde_json::from_str::<wire::ServerMsg>(&l) {
                Ok(wire::ServerMsg::Done { seq: s, error }) if s == seq => {
                    if !error.is_empty() {
                        return Err(format!("{}: {error}", name(p)));
                    }
                    break;
                }
                Ok(wire::ServerMsg::Bye) => return Err("spectra-connect stopped".into()),
                _ => {}
            }
        }
        ctl.files.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

pub fn name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
