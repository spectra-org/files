//! The connect app's state as Files shows it: a device of Places per storage
//! folder of each paired phone in reach that can be browsed (ids
//! `phone:<id>:<n>`), and the phones files can be sent to.

use std::path::PathBuf;

use spectra_files_core::model::Phone;

use super::wire;
use crate::places::Device;

/// The prefix of a phone's ids in Places (the router sends them here).
pub const PREFIX: &str = "phone:";

/// A row's id: the phone's id and which of its folders.
pub fn id(phone: &str, n: usize) -> String {
    format!("{PREFIX}{phone}:{n}")
}

/// The phone's id and the folder's index of a row's id.
pub fn parse(id: &str) -> Option<(&str, usize)> {
    let rest = id.strip_prefix(PREFIX)?;
    let (phone, n) = rest.rsplit_once(':')?;
    Some((phone, n.parse().ok()?))
}

/// Where row `n` of a phone opens once mounted: its storage folder, else
/// the mount point (no folders known).
pub fn path_of(d: &wire::Device, n: usize) -> Option<PathBuf> {
    let s = d.storage.as_ref().filter(|s| s.mounted)?;
    match s.dirs.get(n) {
        Some(dir) => Some(dir.path.clone().into()),
        None if s.mount_point.is_empty() => None,
        None => Some(s.mount_point.clone().into()),
    }
}

/// Places' rows: gone while the phone is out of reach, unpaired or without
/// KDE Connect's SFTP plugin. One row before the first mount (the folders
/// are not known yet), then one per folder ("Pixel 8 · SD card" when there
/// are several).
pub fn devices(list: &[wire::Device]) -> Vec<Device> {
    let mut out = Vec::new();
    for d in list.iter().filter(|d| d.usable() && d.can.browse) {
        let Some(s) = &d.storage else { continue };
        let name = if d.name.is_empty() { &d.id } else { &d.name };
        let dirs: Vec<(String, String)> = if s.dirs.is_empty() {
            vec![(String::new(), s.mount_point.clone())]
        } else {
            s.dirs
                .iter()
                .map(|x| (x.name.clone(), x.path.clone()))
                .collect()
        };
        let several = dirs.len() > 1;
        for (n, (dir, path)) in dirs.into_iter().enumerate() {
            out.push(Device {
                id: id(&d.id, n),
                name: if several && !dir.is_empty() {
                    format!("{name} · {dir}")
                } else {
                    name.clone()
                },
                kind: "phone".into(),
                // Several: the folder is in the name already.
                detail: if dir.is_empty() || several {
                    "KDE Connect".into()
                } else {
                    format!("{dir} · KDE Connect")
                },
                fs: "sftp".into(),
                path: (s.mounted && !path.is_empty()).then(|| path.into()),
                can_mount: !s.mounted,
                can_unmount: s.mounted,
                ..Default::default()
            });
        }
    }
    out
}

/// The phones files can be sent to now.
pub fn phones(list: &[wire::Device]) -> Vec<Phone> {
    list.iter()
        .filter(|d| d.usable() && d.can.share)
        .map(|d| Phone {
            id: d.id.clone(),
            name: if d.name.is_empty() {
                d.id.clone()
            } else {
                d.name.clone()
            },
            kind: d.kind.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phone(mounted: bool, dirs: &[(&str, &str)]) -> wire::Device {
        wire::Device {
            id: "a1b2_c3".into(),
            name: "Pixel 8".into(),
            kind: "phone".into(),
            reachable: true,
            paired: true,
            can: wire::Can {
                share: true,
                browse: true,
            },
            storage: Some(wire::Storage {
                mounted,
                mount_point: "/run/user/1/a1b2_c3".into(),
                dirs: dirs
                    .iter()
                    .map(|(p, n)| wire::Dir {
                        path: p.to_string(),
                        name: n.to_string(),
                    })
                    .collect(),
                error: String::new(),
            }),
        }
    }

    #[test]
    fn one_row_until_mounted_then_one_per_folder() {
        let d = devices(&[phone(false, &[])]);
        assert_eq!(d.len(), 1);
        assert_eq!(
            (d[0].id.as_str(), d[0].name.as_str()),
            ("phone:a1b2_c3:0", "Pixel 8")
        );
        assert!(d[0].can_mount && !d[0].can_unmount && d[0].path.is_none());
        assert_eq!(d[0].kind, "phone");

        let two = [
            ("/m/storage/emulated/0", "Internal storage"),
            ("/m/storage/1234-5678", "SD card"),
        ];
        let d = devices(&[phone(true, &two)]);
        let names: Vec<&str> = d.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["Pixel 8 · Internal storage", "Pixel 8 · SD card"]);
        assert_eq!(d[1].path, Some("/m/storage/1234-5678".into()));
        assert!(d[1].can_unmount && !d[1].can_mount);
        assert_eq!(parse(&d[1].id), Some(("a1b2_c3", 1)));
        assert_eq!(
            path_of(&phone(true, &two), 1),
            Some("/m/storage/1234-5678".into())
        );
        assert_eq!(
            path_of(&phone(true, &[]), 3),
            Some("/run/user/1/a1b2_c3".into())
        );
        assert_eq!(path_of(&phone(false, &two), 0), None);

        let one = devices(&[phone(true, &two[..1])]);
        assert_eq!(one[0].name, "Pixel 8", "one folder: the phone's name");
        assert_eq!(one[0].detail, "Internal storage · KDE Connect");
        assert_eq!(d[1].detail, "KDE Connect");
    }

    #[test]
    fn out_of_reach_unpaired_or_without_sftp_is_gone() {
        let mut away = phone(true, &[]);
        away.reachable = false;
        let mut unpaired = phone(false, &[]);
        unpaired.paired = false;
        let mut no_sftp = phone(false, &[]);
        no_sftp.can.browse = false;
        no_sftp.storage = None;
        let list = [away, unpaired, no_sftp.clone()];
        assert!(devices(&list).is_empty());
        assert!(phones(&list[..2]).is_empty());
        assert_eq!(
            phones(&[no_sftp])[0].name,
            "Pixel 8",
            "sending needs no SFTP"
        );
    }
}
