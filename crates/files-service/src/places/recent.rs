//! Recent servers (Connect to server's suggestions): Files' own state
//! (`<state>/servers.json`), locations only, never a password. A place is
//! listed once however it was written (`uri::same`).

use std::path::Path;

use spectra_files_core::uri::same;

pub const KEEP: usize = 10;

/// The list, each place once (older files could repeat one).
pub fn load(state: &Path) -> Vec<String> {
    std::fs::read_to_string(state.join("servers.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .map(|l| unique(&l))
        .unwrap_or_default()
}

pub fn save(state: &Path, list: &[String]) -> std::io::Result<()> {
    std::fs::create_dir_all(state)?;
    let tmp = state.join("servers.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(list).unwrap_or_default())?;
    std::fs::rename(tmp, state.join("servers.json"))
}

/// `uri` first, each place once, at most `KEEP`.
pub fn push(list: &mut Vec<String>, uri: &str) {
    forget(list, uri);
    list.insert(0, uri.to_string());
    list.truncate(KEEP);
}

/// `uri` out of the list, however it was written there.
pub fn forget(list: &mut Vec<String>, uri: &str) {
    list.retain(|u| !same(u, uri));
}

/// Each place once, its first spelling kept.
pub fn unique(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for u in list {
        if !out.iter().any(|o| same(o, u)) {
            out.push(u.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_kept_on_disk() {
        let t = tempfile::tempdir().unwrap();
        let mut l = load(t.path());
        assert!(l.is_empty());
        push(&mut l, "sftp://a/");
        push(&mut l, "smb://b/x");
        push(&mut l, "sftp://a/");
        save(t.path(), &l).unwrap();
        assert_eq!(load(t.path()), ["sftp://a/", "smb://b/x"]);
    }

    #[test]
    fn one_place_once_however_written() {
        let mut l = vec!["sftp://me@nas/".to_string()];
        push(&mut l, "ssh://me@NAS");
        assert_eq!(l, ["ssh://me@NAS"]);
        forget(&mut l, "sftp://me@nas/");
        assert!(l.is_empty());
        let t = tempfile::tempdir().unwrap();
        std::fs::write(
            t.path().join("servers.json"),
            r#"["ssh://me@nas/", "sftp://me@nas", "sftp+sudo://me@nas/"]"#,
        )
        .unwrap();
        assert_eq!(load(t.path()), ["ssh://me@nas/", "sftp+sudo://me@nas/"]);
    }
}
