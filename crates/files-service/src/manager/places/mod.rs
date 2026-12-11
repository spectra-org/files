//! The Places folder (155, PL3): a virtual folder (`g p`; `h` at `/`)
//! listing Places (home, the user dirs, the trash, bookmarks and pinned
//! folders), Devices (the file system, drives, volumes, phones) and Network
//! (`network`) as rows, so every yazi key moves in it as in any folder.
//! File operations are refused there (nothing to copy into); `d` hides a
//! row and `b` pins one instead (`marks`, Files' state).

mod marks;
mod network;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use spectra_files_core::model::{Place, Row};

use super::Manager;
use crate::fs::Entry;
use crate::places::{Device, dirs};

/// The Places folder's path in a tab (never a real folder: relative, so
/// nothing on disk can be it).
pub const PLACES: &str = "places:";

pub fn is_places(p: &Path) -> bool {
    p.as_os_str() == PLACES
}

/// Where Places reads its files from (the service fills it from XDG).
#[derive(Clone, Debug)]
pub struct PlacesEnv {
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub ssh_config: PathBuf,
    /// GVfs' FUSE root (`$XDG_RUNTIME_DIR/gvfs`).
    pub gvfs: Option<PathBuf>,
    /// Root connections' FUSE root (`places::remote::sudo_root`).
    pub sudo: Option<PathBuf>,
}

impl PlacesEnv {
    pub fn for_home(home: &Path) -> PlacesEnv {
        PlacesEnv {
            config_home: home.join(".config"),
            data_home: home.join(".local/share"),
            ssh_config: home.join(".ssh/config"),
            gvfs: None,
            sudo: None,
        }
    }
}

/// A row of Places on the wire: the place's kind as the icon, its caption
/// and capacity.
pub fn row(e: &Entry, p: &Place) -> Row {
    Row {
        name: e.name.clone(),
        dir: true,
        kind: p.kind.clone(),
        section: p.section.clone(),
        sub: sub(p),
        used: p.used(),
        pinned: p.pinned || p.locked,
        locked: p.locked,
        hidden: p.hidden,
        root: p.root,
        nc: p.nc.clone(),
        out: if p.can_eject {
            "eject"
        } else if p.can_unmount {
            "unmount"
        } else {
            ""
        }
        .into(),
        ..Default::default()
    }
}

fn sub(p: &Place) -> String {
    match (p.section.as_str(), p.kind.as_str()) {
        (_, "connect") => "g n".into(),
        (_, "trash") => {
            let n = p.items.unwrap_or(0);
            format!("{n} item{}", if n == 1 { "" } else { "s" })
        }
        ("places", _) => p.detail.clone(),
        ("devices", _) if p.encrypted => "locked".into(),
        ("devices", _) if !p.mounted && p.can_mount => "not mounted".into(),
        ("devices", _) if p.size > 0 => crate::preview::size(p.size),
        _ => p.detail.clone(),
    }
}

fn tilde(p: &Path, home: &Path) -> String {
    match p.strip_prefix(home) {
        Ok(r) if r.as_os_str().is_empty() => "~".into(),
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

fn device_place(d: &Device) -> Place {
    Place {
        id: d.id.clone(),
        section: if d.network { "network" } else { "devices" }.into(),
        kind: d.kind.clone(),
        name: d.name.clone(),
        detail: d.detail.clone(),
        path: d
            .path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        uri: d.uri.clone(),
        device: d.device.clone(),
        fs: d.fs.clone(),
        size: d.size,
        free: d.free,
        mounted: d.path.is_some(),
        can_mount: d.can_mount,
        can_unmount: d.can_unmount,
        can_eject: d.can_eject,
        removable: d.removable,
        encrypted: d.encrypted,
        root: d.root,
        ..Default::default()
    }
}

/// What hides or pins a place: a device by its id, a server by its
/// location, a folder by its path.
pub fn key(p: &Place) -> String {
    if p.section == "devices" && !p.id.is_empty() {
        p.id.clone()
    } else if !p.uri.is_empty() {
        p.uri.clone()
    } else {
        p.path.clone()
    }
}

/// Each row's name, " (2)" on for a second place of the same name; shown
/// rows are named first, so a hidden one never pushes a shown one to " (2)"
/// and showing hidden rows renames none of them.
fn unique_names(places: &[Place]) -> Vec<String> {
    let mut names: Vec<Option<String>> = vec![None; places.len()];
    let mut taken: Vec<String> = Vec::new();
    for hidden in [false, true] {
        for (i, p) in places
            .iter()
            .enumerate()
            .filter(|(_, p)| p.hidden == hidden)
        {
            let mut name = p.name.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{} ({n})", p.name);
                n += 1;
            }
            taken.push(name.clone());
            names[i] = Some(name);
        }
    }
    names.into_iter().flatten().collect()
}

impl Manager {
    /// Every row of Places, in order; names made unique. Hidden ones (`d`)
    /// are marked: the tab lists them only while it shows hidden files.
    pub fn places_entries(&self) -> Vec<Arc<Entry>> {
        let env = &self.env;
        let home = &self.home;
        let mut out: Vec<Place> = Vec::new();
        let place = |kind: &str, name: String, path: &Path, detail: String| Place {
            section: "places".into(),
            kind: kind.into(),
            name,
            detail,
            path: path.to_string_lossy().into_owned(),
            mounted: true,
            ..Default::default()
        };
        out.push(place("home", "Home".into(), home, "~".into()));
        for d in dirs::user_dirs(&env.config_home, home) {
            let kind = crate::fs::icons::user_dir_kind(&d.key);
            out.push(place(kind, name_of(&d.path), &d.path, tilde(&d.path, home)));
        }
        let trash = env.data_home.join("Trash/files");
        let mut t = place("trash", "Trash".into(), &trash, String::new());
        t.items = Some(dirs::trash_count(&env.data_home));
        out.push(t);
        let (gtk_local, gtk_remote) = dirs::gtk_bookmarks(&env.config_home);
        let mine = self.cfg.places.bookmarks.iter().map(|b| {
            (
                crate::fs::expand(&b.path, home, home),
                b.name.trim().to_string(),
                false,
            )
        });
        let pinned = self
            .marks
            .pins
            .iter()
            .filter(|k| k.starts_with('/'))
            .map(|k| (PathBuf::from(k), String::new(), true));
        let gtk = gtk_local.into_iter().map(|(p, n)| (p, n, false));
        for (path, name, pin) in gtk.chain(mine).chain(pinned) {
            if !self.roots.allows(&path) {
                continue;
            }
            let p = path.to_string_lossy().into_owned();
            if out.iter().any(|o| o.path == p) {
                continue;
            }
            let name = if name.is_empty() {
                name_of(&path)
            } else {
                name
            };
            let mut b = place("bookmark", name, &path, tilde(&path, home));
            b.pinned = pin;
            out.push(b);
        }

        // A live check limited to its own folders has no use for the host's /.
        if self.roots.limited().is_none() {
            out.push(Place {
                section: "devices".into(),
                kind: "root".into(),
                name: "File system".into(),
                detail: "/".into(),
                path: "/".into(),
                mounted: true,
                ..Default::default()
            });
        }
        for d in self.devices.iter().filter(|d| !d.network) {
            out.push(device_place(d));
        }
        self.nc_mark_places(&mut out);
        self.ncc_mark_places(&mut out);
        self.nc_places(&mut out);
        self.network_places(&mut out, gtk_remote);

        for p in &mut out {
            p.hidden = p.kind != "connect" && self.marks.is_hidden(&key(p));
        }
        let names = unique_names(&out);
        out.into_iter()
            .zip(names)
            .map(|(p, name)| {
                Arc::new(Entry {
                    name,
                    dir: true,
                    place: Some(Arc::new(p)),
                    ..Default::default()
                })
            })
            .collect()
    }

    /// A row of Places by its (unique) name, hidden ones too.
    pub fn place_named(&self, name: &str) -> Option<Arc<Place>> {
        self.places_entries()
            .into_iter()
            .find(|e| e.name == name)
            .and_then(|e| e.place.clone())
    }

    /// The Places popup's rows (156): every shown row of Places.
    pub fn places_rows(&self) -> Vec<Row> {
        self.places_entries()
            .iter()
            .filter_map(|e| e.place.as_ref().filter(|p| !p.hidden).map(|p| row(e, p)))
            .collect()
    }

    /// The hovered row of Places, if the tab is there.
    pub fn hovered_place(&self, sid: &str) -> Option<Arc<Place>> {
        let t = self.tab(sid)?;
        if !is_places(&t.cwd) {
            return None;
        }
        t.hovered().and_then(|e| e.place.clone())
    }

    /// The device a folder is on (the longest mount path above it).
    pub fn device_of(&self, p: &Path) -> Option<&Device> {
        self.devices
            .iter()
            .filter(|d| {
                d.path
                    .as_ref()
                    .is_some_and(|m| p.starts_with(m) && m != Path::new("/"))
            })
            .max_by_key(|d| d.path.as_ref().map_or(0, |m| m.as_os_str().len()))
    }
}
