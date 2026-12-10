//! The connect app's socket protocol (v1, its `docs/protocol.md`), the part
//! Files uses: Files is a `host` (devices, storage, `received`; never a
//! message). Its own small copy, read tolerantly: apps share no crates
//! but the kit (117), only the protocol.

use serde::{Deserialize, Serialize};

/// The protocol version Files speaks.
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct State {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub devices: Vec<Device>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Device {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub reachable: bool,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub can: Can,
    #[serde(default)]
    pub storage: Option<Storage>,
}

/// What works now (kdeconnectd loads plugins only while paired and in reach).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Can {
    #[serde(default)]
    pub share: bool,
    #[serde(default)]
    pub browse: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Storage {
    #[serde(default)]
    pub mounted: bool,
    #[serde(default)]
    pub mount_point: String,
    /// The phone's storage folders (empty until the first mount).
    #[serde(default)]
    pub dirs: Vec<Dir>,
    #[serde(default)]
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Dir {
    pub path: String,
    #[serde(default)]
    pub name: String,
}

impl Device {
    /// Paired and in reach: anything works only then.
    pub fn usable(&self) -> bool {
        self.paired && self.reachable
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Hello {
        version: u32,
    },
    State {
        state: State,
    },
    Done {
        seq: u64,
        #[serde(default)]
        error: String,
    },
    Bye,
    /// Anything else (`received`, `show`, newer messages).
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        client: String,
        role: String,
    },
    Mount {
        seq: u64,
        device: String,
    },
    Unmount {
        seq: u64,
        device: String,
    },
    Share {
        seq: u64,
        device: String,
        url: String,
    },
}

impl ClientMsg {
    pub fn hello() -> ClientMsg {
        ClientMsg::Hello {
            client: "files".into(),
            role: "host".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_protocols_example_and_skips_the_rest() {
        let state = r#"{"type":"state","state":{"available":true,"devices":[{"id":"a1b2","name":"Pixel","kind":"phone","reachable":true,"paired":true,"pairing":"none","can":{"ping":true,"ring":true,"share":true,"sms":true,"commands":true,"browse":true},"storage":{"mounted":true,"mount_point":"/run/user/1000/a1b2","dirs":[{"path":"/run/user/1000/a1b2/storage/emulated/0","name":"Internal storage"}]},"unread":2}]}}"#;
        let ServerMsg::State { state } = serde_json::from_str(state).unwrap() else {
            panic!("a state");
        };
        let d = &state.devices[0];
        assert!(d.usable() && d.can.share && d.can.browse);
        assert_eq!(d.storage.as_ref().unwrap().dirs[0].name, "Internal storage");
        let r: ServerMsg = serde_json::from_str(
            r#"{"type":"received","device":"a1b2","url":"file:///x","path":"/x"}"#,
        )
        .unwrap();
        assert_eq!(r, ServerMsg::Other);
        assert_eq!(
            serde_json::to_string(&ClientMsg::hello()).unwrap(),
            r#"{"type":"hello","client":"files","role":"host"}"#
        );
    }
}
