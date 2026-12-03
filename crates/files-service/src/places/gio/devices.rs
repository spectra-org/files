//! The device list from GIO's volume monitor: every volume (mounted or
//! not), every mount without a volume (servers, bind mounts GIO shows),
//! with capacity and file system read off the loop.

use std::path::PathBuf;

use gio::glib;
use gio::prelude::*;

use super::{emit, with};
use crate::places::{Device, MountEvent};

#[derive(Clone)]
pub enum Obj {
    Volume(gio::Volume),
    Mount(gio::Mount),
}

impl Obj {
    /// Its mount, volume and drive, as far as they exist.
    pub fn parts(&self) -> (Option<gio::Mount>, Option<gio::Volume>, Option<gio::Drive>) {
        match self {
            Obj::Volume(v) => (v.get_mount(), Some(v.clone()), v.drive()),
            Obj::Mount(m) => (Some(m.clone()), m.volume(), m.drive()),
        }
    }
}

#[derive(Clone, Default)]
pub struct Usage {
    pub size: u64,
    pub free: u64,
    pub fs: String,
}

fn icon_names(i: &gio::Icon) -> Vec<String> {
    i.downcast_ref::<gio::ThemedIcon>()
        .map(|t| t.names().iter().map(|n| n.to_string()).collect())
        .unwrap_or_default()
}

fn kind_of(names: &[String], drive: Option<&gio::Drive>, network: bool) -> &'static str {
    let has = |w: &str| names.iter().any(|n| n.contains(w));
    if has("phone") || has("multimedia-player") {
        "phone"
    } else if has("camera") {
        "camera"
    } else if has("optical") {
        "optical"
    } else if network || has("network") || has("remote") {
        "server"
    } else if drive.is_some_and(|d| d.is_removable() || d.is_media_removable())
        || has("usb")
        || has("removable")
    {
        "usb"
    } else {
        "drive"
    }
}

/// The FUSE path of a GVfs location, from the mount it is in.
pub fn fuse_path_of(uri: &str) -> Option<PathBuf> {
    with(|s| {
        s.monitor.mounts().into_iter().find_map(|m| {
            let root = m.root();
            let ru = root.uri().to_string();
            let rel = uri.strip_prefix(ru.trim_end_matches('/'))?;
            let base = root.path()?;
            Some(base.join(rel.trim_start_matches('/')))
        })
    })
    .flatten()
}

fn device(id: String, obj: &Obj, usage: Option<&Usage>) -> Device {
    let (mount, volume, drive) = obj.parts();
    let root = mount.as_ref().map(|m| m.root());
    let uri = root
        .as_ref()
        .map(|r| r.uri().to_string())
        .or_else(|| {
            volume
                .as_ref()
                .and_then(|v| v.activation_root())
                .map(|r| r.uri().to_string())
        })
        .unwrap_or_default();
    let network = volume
        .as_ref()
        .and_then(|v| v.identifier("class"))
        .is_some_and(|c| c == "network")
        || (!uri.is_empty()
            && !uri.starts_with("file://")
            && !uri.starts_with("mtp://")
            && !uri.starts_with("gphoto2://"));
    let mut names = Vec::new();
    if let Some(v) = &volume {
        names.extend(icon_names(&v.icon()));
    }
    if let Some(m) = &mount {
        names.extend(icon_names(&m.icon()));
    }
    let name = match (&volume, &mount) {
        (Some(v), _) => v.name().to_string(),
        (None, Some(m)) => m.name().to_string(),
        _ => String::new(),
    };
    let u = usage.cloned().unwrap_or_default();
    Device {
        id,
        encrypted: mount.is_none()
            && (names.iter().any(|n| n.contains("encrypted")) || name.contains("Encrypted")),
        kind: kind_of(&names, drive.as_ref(), network).into(),
        detail: drive
            .as_ref()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|| uri.split("://").next().unwrap_or("").to_string()),
        device: volume
            .as_ref()
            .and_then(|v| v.identifier("unix-device"))
            .map(|s| s.to_string())
            .unwrap_or_default(),
        fs: u.fs,
        path: root.as_ref().and_then(|r| r.path()),
        uri,
        network,
        size: u.size,
        free: u.free,
        can_mount: mount.is_none() && volume.as_ref().is_some_and(|v| v.can_mount()),
        can_unmount: mount.as_ref().is_some_and(|m| m.can_unmount()),
        can_eject: mount.as_ref().is_some_and(|m| m.can_eject())
            || volume.as_ref().is_some_and(|v| v.can_eject())
            || drive.as_ref().is_some_and(|d| d.can_eject()),
        removable: drive
            .as_ref()
            .is_some_and(|d| d.is_removable() || d.is_media_removable()),
        root: false,
        name,
    }
}

/// Builds the list, sends it, and reads the capacities not known yet.
pub fn publish() {
    let Some((list, missing)) = with(|s| {
        let mut objs = std::collections::HashMap::new();
        for v in s.monitor.volumes() {
            let id = format!(
                "vol:{}",
                v.uuid()
                    .or_else(|| v.identifier("unix-device"))
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| v.name().to_string())
            );
            objs.insert(id, Obj::Volume(v));
        }
        for m in s.monitor.mounts() {
            if m.volume().is_some() || m.is_shadowed() {
                continue;
            }
            objs.insert(format!("mnt:{}", m.root().uri()), Obj::Mount(m));
        }
        // A live check sees the host's mounts: those outside its roots are
        // neither listed nor their capacity read.
        let roots = crate::roots::Roots::process();
        objs.retain(|id, o| roots.device_allowed(&device(id.clone(), o, None)));
        // Gone or unmounted: read again when it comes back (another stick
        // under the same label, a volume mounted again).
        s.usage
            .retain(|id, _| objs.get(id).is_some_and(|o| o.parts().0.is_some()));
        let mut list: Vec<Device> = objs
            .iter()
            .map(|(id, o)| device(id.clone(), o, s.usage.get(id)))
            .collect();
        list.sort_by(|a, b| (a.network, &a.name).cmp(&(b.network, &b.name)));
        let missing: Vec<(String, gio::File)> = objs
            .iter()
            .filter(|(id, _)| !s.usage.contains_key(*id))
            .filter_map(|(id, o)| Some((id.clone(), o.parts().0?.root())))
            .collect();
        s.objs = objs;
        (list, missing)
    }) else {
        return;
    };
    emit(MountEvent::Devices(list));
    for (id, root) in missing {
        with(|s| s.usage.insert(id.clone(), Usage::default()));
        root.query_filesystem_info_async(
            "filesystem::size,filesystem::free,filesystem::type",
            glib::Priority::LOW,
            None::<&gio::Cancellable>,
            move |r| {
                let Ok(info) = r else { return };
                let u = Usage {
                    size: info.attribute_uint64("filesystem::size"),
                    free: info.attribute_uint64("filesystem::free"),
                    fs: info
                        .attribute_string("filesystem::type")
                        .map(|s| s.to_string())
                        .unwrap_or_default(),
                };
                with(|s| s.usage.insert(id, u));
                let list = with(|s| {
                    s.objs
                        .iter()
                        .map(|(id, o)| device(id.clone(), o, s.usage.get(id)))
                        .collect::<Vec<_>>()
                });
                if let Some(mut list) = list {
                    list.sort_by(|a, b| (a.network, &a.name).cmp(&(b.network, &b.name)));
                    emit(MountEvent::Devices(list));
                }
            },
        );
    }
}
