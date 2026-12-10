//! A fake spectra-connect for tests: its socket protocol (v1) with a state
//! the test sets, `mount` and `unmount` that change it (two storage
//! folders under the mount point), `share` recorded (refused for a URL
//! with "refuse" in it), and a phone named "Broken" whose mount fails.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

#[derive(Default)]
struct Shared {
    state: Mutex<Value>,
    clients: Mutex<Vec<UnixStream>>,
    got: Mutex<Vec<Value>>,
}

pub struct FakeConnect {
    pub socket: PathBuf,
    shared: Arc<Shared>,
}

/// A phone's device as the connect app sends it.
pub fn device(id: &str, name: &str, mount_point: &Path) -> Value {
    json!({
        "id": id, "name": name, "kind": "phone", "reachable": true, "paired": true,
        "pairing": "none",
        "can": {"ping": true, "ring": true, "share": true, "sms": true, "commands": true, "browse": true},
        "storage": {"mounted": false, "mount_point": mount_point, "dirs": []},
    })
}

pub fn state(devices: Vec<Value>) -> Value {
    json!({"available": true, "devices": devices})
}

fn send(s: &mut UnixStream, v: &Value) {
    let _ = s.write_all(format!("{v}\n").as_bytes());
}

impl FakeConnect {
    pub fn start(socket: PathBuf, state: Value) -> FakeConnect {
        let ln = UnixListener::bind(&socket).unwrap();
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            ..Default::default()
        });
        let sh = shared.clone();
        std::thread::spawn(move || {
            for s in ln.incoming().flatten() {
                let sh = sh.clone();
                std::thread::spawn(move || serve(s, &sh));
            }
        });
        FakeConnect { socket, shared }
    }

    /// A new state, to every client.
    pub fn set(&self, state: Value) {
        *self.shared.state.lock().unwrap() = state;
        broadcast(&self.shared);
    }

    /// Every command but `hello`, in order.
    pub fn got(&self) -> Vec<Value> {
        self.shared.got.lock().unwrap().clone()
    }
}

fn broadcast(sh: &Shared) {
    let msg = json!({"type": "state", "state": *sh.state.lock().unwrap()});
    for c in sh.clients.lock().unwrap().iter_mut() {
        send(c, &msg);
    }
}

fn serve(s: UnixStream, sh: &Shared) {
    let mut w = s.try_clone().unwrap();
    send(
        &mut w,
        &json!({"type": "hello", "version": 1, "pid": 1, "build": "fake"}),
    );
    send(
        &mut w,
        &json!({"type": "state", "state": *sh.state.lock().unwrap()}),
    );
    sh.clients.lock().unwrap().push(w.try_clone().unwrap());
    for l in BufReader::new(s).lines() {
        let Ok(l) = l else { break };
        let Ok(m) = serde_json::from_str::<Value>(&l) else {
            continue;
        };
        let kind = m["type"].as_str().unwrap_or("").to_string();
        if kind == "hello" {
            continue;
        }
        sh.got.lock().unwrap().push(m.clone());
        let seq = m["seq"].clone();
        let device = m["device"].as_str().unwrap_or("").to_string();
        let error = match kind.as_str() {
            "mount" | "unmount" => storage(sh, &device, kind == "mount"),
            "share" if m["url"].as_str().unwrap_or("").contains("refuse") => {
                "kdeconnectd refused it".into()
            }
            _ => String::new(),
        };
        let mut done = json!({"type": "done", "seq": seq});
        if !error.is_empty() {
            done["error"] = json!(error);
        }
        send(&mut w, &done);
    }
}

/// Mounts or unmounts a phone's storage in the state ("" or why not).
fn storage(sh: &Shared, device: &str, mount: bool) -> String {
    {
        let mut st = sh.state.lock().unwrap();
        let Some(d) = st["devices"]
            .as_array_mut()
            .and_then(|l| l.iter_mut().find(|d| d["id"] == device))
        else {
            return "no such device".into();
        };
        if mount && d["name"] == "Broken" {
            d["storage"]["error"] = json!("sshfs: connection refused");
            return "sshfs: connection refused".into();
        }
        let mp = d["storage"]["mount_point"]
            .as_str()
            .unwrap_or("")
            .to_string();
        d["storage"]["mounted"] = json!(mount);
        if mount {
            d["storage"]["dirs"] = json!([
                {"path": format!("{mp}/storage/emulated/0"), "name": "Internal storage"},
                {"path": format!("{mp}/storage/1234-5678"), "name": "SD card"},
            ]);
        }
    }
    broadcast(sh);
    String::new()
}
