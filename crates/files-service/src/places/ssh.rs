//! `~/.ssh/config`'s hosts for Connect to server (155): `Host` names
//! without wildcards, `Include` followed (relative to `~/.ssh`, globs with
//! `*`). Read when asked, never written; nothing else of the file is kept.
//! And how Files runs `ssh` itself (root connections, a server's names).

use std::path::{Path, PathBuf};

use spectra_files_core::uri::Uri;

/// `ssh … -- host`, the remote command still to add: never prompts (keys
/// and the agent; ssh's own config, aliases and ProxyJump as in a
/// terminal; an unknown host key fails), drops a dead link.
pub fn command(u: &Uri) -> Vec<String> {
    let mut a: Vec<String> = ["ssh", "-T", "-x", "-a"].map(String::from).to_vec();
    for o in [
        "BatchMode=yes",
        "ServerAliveInterval=15",
        "ServerAliveCountMax=3",
    ] {
        a.push("-o".into());
        a.push(o.into());
    }
    if let Some(p) = u.port {
        a.push("-p".into());
        a.push(p.to_string());
    }
    if !u.user.is_empty() {
        a.push("-l".into());
        a.push(u.user.clone());
    }
    a.push("--".into());
    a.push(u.host.clone());
    a
}

/// The hosts, in file order, each once.
pub fn hosts(config: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let dir = config.parent().unwrap_or(Path::new("/")).to_path_buf();
    read(config, &dir, &mut out, 0);
    out
}

fn read(file: &Path, dir: &Path, out: &mut Vec<String>, depth: u32) {
    if depth > 8 {
        return;
    }
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let (k, v) = line
            .split_once(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or((line, ""));
        let v = v.trim().trim_start_matches('=').trim();
        match k.to_ascii_lowercase().as_str() {
            "host" => {
                for h in v.split_whitespace() {
                    let h = h.trim_matches('"');
                    if !h.contains(['*', '?', '!']) && !out.iter().any(|o| o == h) {
                        out.push(h.to_string());
                    }
                }
            }
            "include" => {
                for pat in v.split_whitespace() {
                    for f in expand(pat, dir) {
                        read(&f, dir, out, depth + 1);
                    }
                }
            }
            _ => {}
        }
    }
}

/// An Include pattern: `~/`, relative to `~/.ssh`, `*` in the file name.
fn expand(pat: &str, dir: &Path) -> Vec<PathBuf> {
    let p = if let Some(rest) = pat.strip_prefix("~/") {
        dir.parent().unwrap_or(dir).join(rest)
    } else if pat.starts_with('/') {
        PathBuf::from(pat)
    } else {
        dir.join(pat)
    };
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !name.contains('*') {
        return vec![p];
    }
    let Some(parent) = p.parent() else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|f| {
            f.file_name()
                .is_some_and(|n| crate::open::glob_match(&name, &n.to_string_lossy()))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_without_wildcards_and_includes() {
        let t = tempfile::tempdir().unwrap();
        let ssh = t.path().join(".ssh");
        std::fs::create_dir_all(ssh.join("conf.d")).unwrap();
        std::fs::write(
            ssh.join("config"),
            "Host alpha beta\n  User me\nHost *.lan !x\nhost=gamma\nInclude conf.d/*.conf\nHost alpha\n",
        )
        .unwrap();
        std::fs::write(ssh.join("conf.d/a.conf"), "Host delta\n").unwrap();
        assert_eq!(
            hosts(&ssh.join("config")),
            ["alpha", "beta", "gamma", "delta"]
        );
        assert!(hosts(&t.path().join("none")).is_empty());
    }
}
