//! A server location as GVfs takes it (`sftp://user@host:2222/srv`), split
//! into its parts; what the keyring key and the recent list are made of.
//! No percent-decoding beyond what a name needs; GVfs gets the text as typed.

/// The schemes Files connects to (GVfs backends; MTP phones come as devices).
pub const SCHEMES: [&str; 7] = ["sftp", "ssh", "smb", "dav", "davs", "ftp", "ftps"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uri {
    pub scheme: String,
    pub user: String,
    /// A password was written in the URI (refused in config).
    pub password: bool,
    pub host: String,
    pub port: Option<u16>,
    /// From the first `/` after the host ("" or "/srv/media").
    pub path: String,
}

impl Uri {
    pub fn parse(s: &str) -> Option<Uri> {
        let (scheme, rest) = s.trim().split_once("://")?;
        if scheme.is_empty()
            || !scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+')
        {
            return None;
        }
        let (auth, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        let (cred, hostport) = match auth.rfind('@') {
            Some(i) => (Some(&auth[..i]), &auth[i + 1..]),
            None => (None, auth),
        };
        let (user, password) = match cred {
            Some(c) => match c.split_once(':') {
                Some((u, _)) => (u.to_string(), true),
                None => (c.to_string(), false),
            },
            None => (String::new(), false),
        };
        let (host, port) = match hostport.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') || hostport.starts_with('[') => {
                match p.parse::<u16>() {
                    Ok(p) => (h.to_string(), Some(p)),
                    Err(_) if p.is_empty() => (h.to_string(), None),
                    Err(_) => return None,
                }
            }
            _ => (hostport.to_string(), None),
        };
        if host.is_empty() && scheme != "mtp" && scheme != "sudo" {
            return None;
        }
        Some(Uri {
            scheme: scheme.to_ascii_lowercase(),
            user,
            password,
            host,
            port,
            path: path.to_string(),
        })
    }

    /// `scheme://[user@]host[:port]`: the server, without the path (the
    /// keyring key and the recent list's identity).
    pub fn server(&self) -> String {
        let user = if self.user.is_empty() {
            String::new()
        } else {
            format!("{}@", self.user)
        };
        let port = self.port.map(|p| format!(":{p}")).unwrap_or_default();
        format!("{}://{user}{}{port}", self.scheme, self.host)
    }

    /// The place however it was written: `ssh` is GVfs' alias of `sftp`,
    /// a host's case and a trailing `/` don't matter. Rows, the recent
    /// list, pins and hidden marks compare by it.
    pub fn key(&self) -> String {
        let u = self.normal();
        format!("{}{}", u.server(), u.path)
    }

    /// Spelled as `key` compares it.
    pub fn normal(&self) -> Uri {
        let mut u = self.clone();
        u.scheme = match u.scheme.as_str() {
            "ssh" => "sftp".into(),
            "ssh+sudo" => "sftp+sudo".into(),
            s => s.to_string(),
        };
        u.host = u.host.to_ascii_lowercase();
        u.path = u.path.trim_end_matches('/').to_string();
        u
    }

    /// As root (sudo over ssh, `sftp+sudo://`), or this computer as root
    /// (`sudo:///etc`); not GVfs' but Files' own connection.
    pub fn is_sudo(&self) -> bool {
        self.scheme == "sudo" || self.scheme.ends_with("+sudo")
    }

    /// This computer as root (`sudo:///…`).
    pub fn is_local_sudo(&self) -> bool {
        self.scheme == "sudo"
    }

    /// The location without root: `sftp+sudo://a@h/x` → `sftp://a@h/x`.
    pub fn without_sudo(&self) -> Uri {
        let mut u = self.clone();
        if let Some(s) = u.scheme.strip_suffix("+sudo") {
            u.scheme = s.to_string();
        }
        u
    }

    /// The same location as root: `sftp://a@h/x` → `sftp+sudo://a@h/x`
    /// (sftp only; a local path's is `sudo:///path`).
    pub fn as_sudo(&self) -> Option<Uri> {
        if self.is_sudo() {
            return Some(self.clone());
        }
        matches!(self.scheme.as_str(), "sftp" | "ssh").then(|| Uri {
            scheme: "sftp+sudo".into(),
            ..self.clone()
        })
    }

    /// The whole location again (without a password).
    pub fn text(&self) -> String {
        let path = if self.path.is_empty() {
            "/"
        } else {
            &self.path
        };
        format!("{}{path}", self.server())
    }
}

/// `a` and `b` name the same place (`Uri::key`); paths only when equal.
pub fn same(a: &str, b: &str) -> bool {
    a == b
        || match (Uri::parse(a), Uri::parse(b)) {
            (Some(a), Some(b)) => a.key() == b.key(),
            _ => false,
        }
}

/// What `g n` takes: a URI, or a bare host (`nas`, `me@nas:2222/srv`)
/// meaning sftp, as `ssh` and Nautilus' address bar read it.
pub fn from_input(s: &str) -> Option<Uri> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s.contains("://") {
        return Uri::parse(s);
    }
    Uri::parse(&format!("sftp://{s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts() {
        let u = Uri::parse("sftp://me@nas.lan:2222/srv/media").unwrap();
        assert_eq!(
            (u.scheme.as_str(), u.user.as_str(), u.host.as_str(), u.port),
            ("sftp", "me", "nas.lan", Some(2222))
        );
        assert_eq!(u.path, "/srv/media");
        assert_eq!(u.server(), "sftp://me@nas.lan:2222");
        assert!(!u.password);
        assert!(Uri::parse("smb://me:pw@nas/share").unwrap().password);
        assert_eq!(
            Uri::parse("davs://cloud.example.org").unwrap().text(),
            "davs://cloud.example.org/"
        );
        assert_eq!(Uri::parse("sftp://[::1]:22/x").unwrap().host, "[::1]");
        assert!(Uri::parse("nas.lan").is_none());
        assert!(Uri::parse("sftp:///x").is_none());
    }

    #[test]
    fn one_place_however_written() {
        assert!(same("ssh://me@NAS/srv/", "sftp://me@nas/srv"));
        assert!(same("sftp://me@nas", "sftp://me@nas/"));
        assert!(!same("sftp://me@nas/", "sftp+sudo://me@nas/"));
        assert!(!same("sftp://nas/", "sftp://me@nas/"));
        assert!(!same("sftp://nas/", "sftp://nas:2222/"));
        assert!(!same("sftp://nas/a", "sftp://nas/b"));
        assert!(same("/home/me", "/home/me") && !same("/a", "/b"));
    }

    #[test]
    fn a_bare_host_is_sftp() {
        assert_eq!(from_input("pi").unwrap().text(), "sftp://pi/");
        assert_eq!(
            from_input(" me@pi:2200/home ").unwrap().text(),
            "sftp://me@pi:2200/home"
        );
        assert_eq!(from_input("smb://nas/photos").unwrap().scheme, "smb");
        assert!(from_input("  ").is_none());
    }

    #[test]
    fn sudo_locations() {
        let u = Uri::parse("sftp+sudo://admin@nas:2222/volume1").unwrap();
        assert!(u.is_sudo() && !u.is_local_sudo());
        assert_eq!(u.without_sudo().text(), "sftp://admin@nas:2222/volume1");
        assert_eq!(u.server(), "sftp+sudo://admin@nas:2222");
        let l = Uri::parse("sudo:///etc").unwrap();
        assert!(l.is_local_sudo() && l.host.is_empty());
        assert_eq!(l.text(), "sudo:///etc");
        assert_eq!(
            from_input("me@pi/srv").unwrap().as_sudo().unwrap().text(),
            "sftp+sudo://me@pi/srv"
        );
        assert!(Uri::parse("smb://nas/x").unwrap().as_sudo().is_none());
    }
}
