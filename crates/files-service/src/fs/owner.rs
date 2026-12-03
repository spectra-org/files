//! User and group names for the `owner` linemode and the status line, from
//! /etc/passwd and /etc/group (each read once, then cached), for files on
//! this computer (a server's: `places::owners`). An id with no
//! name there (NSS-only users, another system's disk) shows as its number.

use std::collections::HashMap;
use std::sync::OnceLock;

fn users() -> &'static HashMap<u32, String> {
    static T: OnceLock<HashMap<u32, String>> = OnceLock::new();
    T.get_or_init(|| parse_ids(&std::fs::read_to_string("/etc/passwd").unwrap_or_default()))
}

fn groups() -> &'static HashMap<u32, String> {
    static T: OnceLock<HashMap<u32, String>> = OnceLock::new();
    T.get_or_init(|| parse_ids(&std::fs::read_to_string("/etc/group").unwrap_or_default()))
}

/// `name:x:id:…` lines (passwd and group share the first three fields);
/// the first name of an id wins, as getpwuid's.
pub fn parse_ids(text: &str) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    for l in text.lines() {
        let mut f = l.split(':');
        let (Some(name), Some(Ok(id))) = (f.next(), f.nth(1).map(str::parse::<u32>)) else {
            continue;
        };
        out.entry(id).or_insert_with(|| name.to_string());
    }
    out
}

pub fn owner_name(uid: u32) -> String {
    users()
        .get(&uid)
        .cloned()
        .unwrap_or_else(|| uid.to_string())
}

pub fn group_name(gid: u32) -> String {
    groups()
        .get(&gid)
        .cloned()
        .unwrap_or_else(|| gid.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn passwd_and_group_lines() {
        let t = super::parse_ids("root:x:0:0::/root:/bin/sh\nme:x:1000:100::/home/me:/bin/fish\n");
        assert_eq!(t[&1000], "me");
        assert_eq!(t[&0], "root");
        assert_eq!(
            super::parse_ids("a:x:5:\nb:x:5:\n")[&5],
            "a",
            "the first wins"
        );
        let g = super::parse_ids("wheel:x:1:me\nusers:x:100:\n");
        assert_eq!(g[&100], "users");
    }

    #[test]
    fn a_files_owner_and_group_by_name() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("a");
        std::fs::write(&f, "x").unwrap();
        let r = crate::fs::stat(&f).unwrap().row();
        let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&f).unwrap());
        assert_eq!(r.owner, super::owner_name(me));
        assert!(!r.group.is_empty());
    }
}
