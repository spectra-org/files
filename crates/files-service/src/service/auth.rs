//! Server passwords (155, as Nautilus): when GVfs asks, a password kept
//! "until you logout" (this service's memory) or "forever" (the keyring,
//! the kit's `spectra-secret`, `account = files:<scheme>://[user@]host`) is
//! tried once, else the window asks with Nautilus' three choices. Kept only
//! once the mount worked. GVfs is always told never to save one itself.
//! Reading the keyring never prompts (111): a locked one means asking.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use spectra_secret::SecretStore;

use crate::manager::mounts::{Keep, Remember};
use crate::places::{PasswordAsk, Reply, Secret};

/// What is kept: the keyring's secret is this as JSON. No Debug.
#[derive(Clone, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub domain: String,
    pub password: String,
}

impl Saved {
    /// The reply to `ask` with this.
    pub fn reply(&self, ask: &PasswordAsk) -> Reply {
        Reply::Password {
            user: (ask.need_user && !self.user.is_empty()).then(|| self.user.clone()),
            domain: (ask.need_domain && !self.domain.is_empty()).then(|| self.domain.clone()),
            password: Secret(self.password.clone()),
            anonymous: false,
        }
    }
}

#[derive(Default)]
pub struct Auth {
    pub store: Option<Arc<dyn SecretStore>>,
    session: HashMap<String, Saved>,
    pending: HashMap<u64, Remember>,
    tried: HashSet<u64>,
}

impl Auth {
    pub fn new(store: Option<Arc<dyn SecretStore>>) -> Auth {
        Auth {
            store,
            ..Default::default()
        }
    }

    /// Passwords kept until logout: the service keeps running for them.
    pub fn holds_session(&self) -> bool {
        !self.session.is_empty()
    }

    /// True the first time an operation asks (a kept password is tried
    /// once; a second ask means it was wrong).
    pub fn first_try(&mut self, op: u64) -> bool {
        self.tried.insert(op)
    }

    pub fn session(&self, key: &str) -> Option<Saved> {
        self.session.get(key).cloned()
    }

    /// A typed password, kept once its mount worked.
    pub fn remember(&mut self, r: Remember) {
        self.pending.insert(r.op, r);
    }

    /// An operation ended: a "until logout" password is kept now; a
    /// "forever" one is returned for the keyring. A failed one is dropped
    /// (and a wrong kept one forgotten).
    pub fn done(&mut self, op: u64, ok: bool, key: Option<&str>) -> Option<(String, Saved)> {
        let tried = self.tried.remove(&op);
        let r = self.pending.remove(&op);
        if !ok {
            if tried
                && r.is_none()
                && let Some(k) = key
            {
                self.session.remove(k);
            }
            return None;
        }
        let r = r?;
        let saved = Saved {
            user: r.user,
            domain: r.domain,
            password: r.password.0,
        };
        match r.keep {
            Keep::Never => None,
            Keep::Session => {
                self.session.insert(r.key, saved);
                None
            }
            Keep::Forever => Some((r.key, saved)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rem(op: u64, keep: Keep) -> Remember {
        Remember {
            op,
            key: "files:sftp://me@nas".into(),
            keep,
            user: "me".into(),
            domain: String::new(),
            password: Secret("pw".into()),
        }
    }

    #[test]
    fn kept_only_after_the_mount_worked() {
        let mut a = Auth::default();
        a.remember(rem(1, Keep::Session));
        assert!(a.done(1, false, None).is_none());
        assert!(!a.holds_session(), "a failed mount keeps nothing");
        a.remember(rem(2, Keep::Session));
        assert!(a.done(2, true, None).is_none());
        assert_eq!(a.session("files:sftp://me@nas").unwrap().password, "pw");
        a.remember(rem(3, Keep::Forever));
        let (k, s) = a.done(3, true, None).unwrap();
        assert_eq!((k.as_str(), s.user.as_str()), ("files:sftp://me@nas", "me"));
        a.remember(rem(4, Keep::Never));
        assert!(a.done(4, true, None).is_none());
    }

    #[test]
    fn a_kept_password_is_tried_once() {
        let mut a = Auth::default();
        assert!(a.first_try(9));
        assert!(!a.first_try(9), "the second ask goes to the window");
    }
}
