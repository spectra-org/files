//! The `Mounts` adapters as one: root connections (`sftp+sudo://`,
//! `sudo:///`, ids `sudo:…`) to `sudo`, phones (ids `phone:…`) to `phone`,
//! everything else to GIO. Their device lists are joined into one.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use spectra_files_core::uri::Uri;

use super::{Device, MountCmd, MountEvent, Mounts};

pub struct Router {
    pub gio: Box<dyn Mounts>,
    pub sudo: Box<dyn Mounts>,
    /// The connect app's adapter (none without its socket).
    pub phone: Option<Box<dyn Mounts>>,
    /// Operations the sudo side runs (their replies go there).
    sudo_ops: HashSet<u64>,
}

/// Which adapter a device list comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Gio = 0,
    Sudo = 1,
    Phone = 2,
}

/// The lists and the one callback.
#[derive(Clone)]
pub struct Join {
    lists: Arc<Mutex<[Vec<Device>; 3]>>,
    emit: Arc<Mutex<super::Emit>>,
}

impl Join {
    pub fn new(emit: Box<dyn Fn(MountEvent) + Send>) -> Join {
        Join {
            lists: Arc::default(),
            emit: Arc::new(Mutex::new(emit)),
        }
    }

    /// The callback for one side.
    pub fn side(&self, side: Side) -> Box<dyn Fn(MountEvent) + Send> {
        let j = self.clone();
        Box::new(move |ev| match ev {
            MountEvent::Devices(list) => {
                let all = {
                    let mut l = j.lists.lock().unwrap();
                    l[side as usize] = list;
                    l.iter().flatten().cloned().collect()
                };
                (j.emit.lock().unwrap())(MountEvent::Devices(all));
            }
            ev => (j.emit.lock().unwrap())(ev),
        })
    }
}

impl Router {
    pub fn new(gio: Box<dyn Mounts>, sudo: Box<dyn Mounts>) -> Router {
        Router {
            gio,
            sudo,
            phone: None,
            sudo_ops: HashSet::new(),
        }
    }

    pub fn with_connect(mut self, phone: Box<dyn Mounts>) -> Router {
        self.phone = Some(phone);
        self
    }
}

fn is_sudo_uri(uri: &str) -> bool {
    Uri::parse(uri).is_some_and(|u| u.is_sudo())
}

impl Mounts for Router {
    fn send(&mut self, cmd: MountCmd) {
        if let MountCmd::Unmount { id, .. }
        | MountCmd::Eject { id, .. }
        | MountCmd::Mount { id, .. } = &cmd
            && id.starts_with(super::connect::PREFIX)
        {
            match &mut self.phone {
                Some(p) => p.send(cmd),
                None => self.gio.send(cmd),
            }
            return;
        }
        let to_sudo = match &cmd {
            MountCmd::Connect { op, uri, .. } => {
                let s = is_sudo_uri(uri);
                if s {
                    self.sudo_ops.insert(*op);
                }
                s
            }
            MountCmd::Unmount { id, .. }
            | MountCmd::Eject { id, .. }
            | MountCmd::Mount { id, .. } => id.starts_with("sudo:"),
            MountCmd::Reply { op, .. } => self.sudo_ops.contains(op),
            MountCmd::Refresh => {
                self.sudo.send(MountCmd::Refresh);
                false
            }
            // GVfs' folders only (sshfs has the server's ids itself).
            MountCmd::Owners { .. } => false,
        };
        if to_sudo {
            self.sudo.send(cmd);
        } else {
            self.gio.send(cmd);
        }
    }

    /// Servers need GIO; root connections don't (the manager asks per URI).
    fn available(&self) -> bool {
        self.gio.available()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::FakeMounts;

    #[test]
    fn routes_and_joins() {
        let (g, s) = (FakeMounts::default(), FakeMounts::default());
        let mut r = Router::new(Box::new(g.clone()), Box::new(s.clone()));
        r.send(MountCmd::Connect {
            op: 1,
            uri: "sftp+sudo://admin@nas/".into(),
            sftp_server: String::new(),
        });
        r.send(MountCmd::Connect {
            op: 2,
            uri: "sftp://me@nas/".into(),
            sftp_server: String::new(),
        });
        r.send(MountCmd::Reply {
            op: 1,
            reply: crate::places::Reply::Abort,
        });
        r.send(MountCmd::Unmount {
            op: 3,
            id: "sudo:sftp+sudo://admin@nas".into(),
        });
        assert_eq!(s.take().len(), 3);
        assert_eq!(g.take().len(), 1);
        let p = FakeMounts::default();
        let mut r = r.with_connect(Box::new(p.clone()));
        r.send(MountCmd::Mount {
            op: 4,
            id: "phone:a1:0".into(),
        });
        r.send(MountCmd::Unmount {
            op: 5,
            id: "phone:a1:1".into(),
        });
        assert_eq!(p.take().len(), 2);
        assert!(g.take().is_empty() && s.take().is_empty());

        let got: Arc<Mutex<Vec<MountEvent>>> = Arc::default();
        let g2 = got.clone();
        let j = Join::new(Box::new(move |e| g2.lock().unwrap().push(e)));
        let dev = |id: &str| Device {
            id: id.into(),
            ..Default::default()
        };
        j.side(Side::Gio)(MountEvent::Devices(vec![dev("vol:1")]));
        j.side(Side::Sudo)(MountEvent::Devices(vec![dev("sudo:x")]));
        j.side(Side::Phone)(MountEvent::Devices(vec![dev("phone:a1:0")]));
        j.side(Side::Gio)(MountEvent::Devices(vec![]));
        let last = got.lock().unwrap().pop().unwrap();
        assert_eq!(
            last,
            MountEvent::Devices(vec![dev("sudo:x"), dev("phone:a1:0")])
        );
    }
}
