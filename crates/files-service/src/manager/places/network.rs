//! Places' Network section: connected servers, then pinned ones (your
//! `[places] servers` first, locked; then what you pinned with `b`, and
//! GTK's remote bookmarks), then the last `recent_max` recent ones, then
//! `~/.ssh/config`'s hosts only with `ssh_hosts = "places"` (they are
//! `g n` suggestions by default), then Connect to server…

use spectra_files_core::config::SshHosts;
use spectra_files_core::model::Place;
use spectra_files_core::uri::{Uri, same};

use super::{Manager, device_place};
use crate::places::ssh;

/// The server part of a location, for "is it connected" (however written).
fn server_of(u: &str) -> Option<String> {
    Uri::parse(u).map(|u| u.normal().server())
}

#[derive(Clone, Copy, PartialEq)]
enum From {
    Config,
    Pin,
    Gtk,
    Recent,
    Ssh,
}

impl Manager {
    /// Is the server of `uri` pinned: (pinned, in the config).
    fn pin_of(&self, uri: &str) -> (bool, bool) {
        let s = server_of(uri);
        let of = |u: &str| same(u, uri) || (s.is_some() && server_of(u) == s);
        let locked = self.cfg.places.servers.iter().any(|x| of(&x.uri));
        let pinned = self.marks.pins.iter().any(|p| !p.starts_with('/') && of(p));
        (pinned, locked)
    }

    pub(super) fn network_places(&self, out: &mut Vec<Place>, gtk: Vec<(String, String)>) {
        let mut connected: Vec<String> = Vec::new();
        // The Nextcloud account's mount is its NEXTCLOUD row's (174).
        let nc = self.cfg.places.nextcloud && self.nc.signed_in();
        for d in self
            .devices
            .iter()
            .filter(|d| d.network && !(nc && self.nc_is_account(&d.uri)))
        {
            let mut p = device_place(d);
            let u = Uri::parse(&d.uri);
            let scheme = u
                .as_ref()
                .map(|u| u.without_sudo().scheme)
                .unwrap_or_default();
            let state = if d.root { "root" } else { "connected" };
            p.detail = if scheme.is_empty() {
                state.into()
            } else {
                format!("{scheme} · {state}")
            };
            (p.pinned, p.locked) = self.pin_of(&d.uri);
            connected.extend(server_of(&d.uri));
            out.push(p);
        }
        let mut servers: Vec<(String, String, From)> = Vec::new();
        for s in &self.cfg.places.servers {
            servers.push((s.uri.clone(), s.name.clone(), From::Config));
        }
        for p in self.marks.pins.iter().filter(|p| !p.starts_with('/')) {
            servers.push((p.clone(), String::new(), From::Pin));
        }
        for (u, n) in gtk {
            servers.push((u, n, From::Gtk));
        }
        let mut recent = 0;
        for u in &self.recent {
            if recent >= self.cfg.places.recent_max as usize {
                break;
            }
            let shown = connected.contains(&server_of(u).unwrap_or_default())
                || servers.iter().any(|(s, ..)| same(s, u));
            if !shown && !self.marks.is_hidden(u) {
                recent += 1;
            }
            servers.push((u.clone(), String::new(), From::Recent));
        }
        if self.cfg.places.ssh_hosts == SshHosts::Places {
            for h in ssh::hosts(&self.env.ssh_config) {
                servers.push((format!("sftp://{h}/"), h, From::Ssh));
            }
        }
        for (u, name, from) in servers {
            let Some(parsed) = Uri::parse(&u) else {
                continue;
            };
            if connected.contains(&parsed.server()) || out.iter().any(|o| same(&o.uri, &u)) {
                continue;
            }
            let plain = parsed.without_sudo().scheme;
            let detail = match from {
                From::Ssh => "~/.ssh/config".to_string(),
                From::Recent => format!("{plain} · recent"),
                _ if parsed.is_sudo() => format!("{plain} · as root"),
                _ => plain,
            };
            // As root it is named as the sudo adapter names it connected, so
            // it never takes the plain server's name.
            let name = if name.is_empty() {
                let at = format!("{}{}", parsed.host, parsed.path.trim_end_matches('/'));
                if parsed.is_sudo() && !parsed.is_local_sudo() {
                    format!("{at} as root")
                } else {
                    at
                }
            } else {
                name
            };
            let (pinned, locked) = self.pin_of(&u);
            out.push(Place {
                section: "network".into(),
                kind: match from {
                    From::Recent => "recent",
                    From::Ssh => "ssh",
                    _ => "server",
                }
                .into(),
                name,
                detail,
                uri: u,
                can_mount: true,
                pinned,
                locked,
                root: parsed.is_sudo(),
                ..Default::default()
            });
        }
        out.push(Place {
            section: "network".into(),
            kind: "connect".into(),
            name: "Connect to server…".into(),
            ..Default::default()
        });
    }
}
