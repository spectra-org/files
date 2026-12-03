//! Adapter: Hyprland's event socket (`.socket2.sock`), the same source the
//! shell's `crates/hyprland` uses for shares. Only `screencast` lines are
//! looked at; every other line (window titles among them) is dropped
//! unread. A `screencastv2>>STATE,KIND,TARGET` target can be a window's
//! title: it is only hashed, to pair a stop with its start, never kept.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// One share starting or stopping; `key` pairs a stop with its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub on: bool,
    pub key: u64,
}

/// Parses `screencast>>STATE,OWNER` (Hyprland before 0.50 and still sent)
/// and `screencastv2>>STATE,KIND,TARGET`; `None` for any other line.
pub fn parse(line: &[u8]) -> Option<Cast> {
    let (v, rest) = if let Some(r) = line.strip_prefix(b"screencastv2>>") {
        (2u8, r)
    } else {
        (1u8, line.strip_prefix(b"screencast>>")?)
    };
    let rest = rest.strip_suffix(b"\n").unwrap_or(rest);
    let (state, target) = match rest.iter().position(|b| *b == b',') {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, &[][..]),
    };
    let on = match state {
        b"1" => true,
        b"0" => false,
        _ => return None,
    };
    let mut h = DefaultHasher::new();
    (v, target).hash(&mut h);
    Some(Cast {
        on,
        key: h.finish(),
    })
}

/// The event socket of `signature`, else of the only (or newest) instance
/// under `$XDG_RUNTIME_DIR/hypr` (a service started by D-Bus may lack
/// `HYPRLAND_INSTANCE_SIGNATURE`).
pub fn socket(runtime: &Path, signature: Option<&str>) -> Option<PathBuf> {
    let hypr = runtime.join("hypr");
    if let Some(sig) = signature.filter(|s| !s.is_empty()) {
        return Some(hypr.join(sig).join(".socket2.sock"));
    }
    std::fs::read_dir(&hypr)
        .ok()?
        .flatten()
        .map(|d| d.path().join(".socket2.sock"))
        .filter(|p| p.exists())
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screencast_lines_only() {
        let a = parse(b"screencastv2>>1,window,secret notes\n").unwrap();
        let b = parse(b"screencastv2>>0,window,secret notes").unwrap();
        assert!(a.on && !b.on);
        assert_eq!(a.key, b.key, "a stop pairs with its start");
        let m = parse(b"screencastv2>>1,monitor,DP-1").unwrap();
        assert_ne!(m.key, a.key);
        let v1 = parse(b"screencast>>1,0").unwrap();
        assert!(v1.on);
        assert_ne!(v1.key, m.key, "v1 and v2 lines of one share are two keys");
        assert_eq!(parse(b"activewindow>>kitty,screencast>>1,0"), None);
        assert_eq!(parse(b"screencast>>x,0"), None);
        assert_eq!(parse(b"openwindow>>1,2,3"), None);
    }

    #[test]
    fn socket_by_signature_or_the_newest() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(
            socket(t.path(), Some("abc")),
            Some(t.path().join("hypr/abc/.socket2.sock"))
        );
        assert_eq!(socket(t.path(), None), None);
        std::fs::create_dir_all(t.path().join("hypr/one")).unwrap();
        std::fs::write(t.path().join("hypr/one/.socket2.sock"), "").unwrap();
        assert_eq!(
            socket(t.path(), Some("")),
            Some(t.path().join("hypr/one/.socket2.sock"))
        );
    }
}
