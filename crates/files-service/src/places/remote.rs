//! A folder on a server: under GVfs' FUSE root (`$XDG_RUNTIME_DIR/gvfs`),
//! whose first part names the mount (`sftp:host=nas,user=me`). Such a
//! folder has no change events (polled), mime types by name only, light
//! previews and no trash.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use spectra_files_core::model::RemoteInfo;

/// `$XDG_RUNTIME_DIR/gvfs`, read once.
pub fn root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(|d| PathBuf::from(d).join("gvfs"))
    })
    .as_deref()
}

/// Files' own root connections (sshfs over `sudo sftp-server`, `sudo`):
/// `$XDG_RUNTIME_DIR/spectra-files/root`, a folder per connection named
/// as GVfs names its mounts (`sftp+sudo:host=nas,user=admin`).
pub fn sudo_root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        std::env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(|d| PathBuf::from(d).join("spectra-files/root"))
    })
    .as_deref()
}

/// Whether `p` is on a server (under a FUSE root: GVfs' or root's).
pub fn is_remote(p: &Path) -> bool {
    [root(), sudo_root()]
        .into_iter()
        .flatten()
        .any(|r| mount_of(r, p).is_some())
}

/// The mount's top folder of `p` (`<root>/sftp:host=nas`).
pub fn mount_of(root: &Path, p: &Path) -> Option<PathBuf> {
    let rel = p.strip_prefix(root).ok()?;
    let first = rel.components().next()?;
    Some(root.join(first))
}

/// The server of `p`, from the mount folder's name.
pub fn info(root: &Path, p: &Path) -> Option<RemoteInfo> {
    let top = mount_of(root, p)?;
    let name = top.file_name()?.to_string_lossy().into_owned();
    let (scheme, rest) = name.split_once(':').unwrap_or((&name, ""));
    let mut host = String::new();
    let mut ssl = false;
    let mut user = String::new();
    for kv in rest.split(',') {
        match kv.split_once('=') {
            Some(("host" | "server", v)) => host = unescape(v),
            Some(("ssl", "true")) => ssl = true,
            Some(("user", v)) => user = unescape(v),
            Some(("share", v)) if !host.is_empty() => host = format!("{host}/{}", unescape(v)),
            _ => {}
        }
    }
    let root = scheme == "sudo" || scheme.ends_with("+sudo");
    let scheme = scheme.trim_end_matches("+sudo");
    let scheme = match scheme {
        "dav" if ssl => "davs",
        "ftp" if ssl => "ftps",
        "smb-share" => "smb",
        s => s,
    };
    Some(RemoteInfo {
        scheme: scheme.into(),
        host,
        offline: false,
        tries: 0,
        preview_max: 0,
        root,
        user,
    })
}

/// GVfs escapes `%xx` in mount names.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_server() {
        let r = Path::new("/run/user/1/gvfs");
        let p = r.join("sftp:host=nas.lan,port=2222,user=me/srv/media");
        let i = info(r, &p).unwrap();
        assert_eq!((i.scheme.as_str(), i.host.as_str()), ("sftp", "nas.lan"));
        assert_eq!(
            mount_of(r, &p).unwrap(),
            r.join("sftp:host=nas.lan,port=2222,user=me")
        );
        let d = info(r, &r.join("dav:host=cloud.example.org,ssl=true,user=jo")).unwrap();
        assert_eq!(d.scheme, "davs");
        let s = info(r, &r.join("smb-share:server=nas,share=photos")).unwrap();
        assert_eq!((s.scheme.as_str(), s.host.as_str()), ("smb", "nas/photos"));
        assert_eq!(
            info(r, &r.join("mtp:host=Google_Pixel_9%2Fx"))
                .unwrap()
                .host,
            "Google_Pixel_9/x"
        );
        assert!(info(r, Path::new("/home/me")).is_none());
        assert!(info(r, r).is_none());
        let s = Path::new("/run/user/1/spectra-files/root");
        let i = info(s, &s.join("sftp+sudo:host=nas,user=admin/etc")).unwrap();
        assert!(i.root);
        assert_eq!(
            (i.scheme.as_str(), i.host.as_str(), i.user.as_str()),
            ("sftp", "nas", "admin")
        );
        assert!(info(s, &s.join("sudo:host=localhost/etc")).unwrap().root);
    }
}
