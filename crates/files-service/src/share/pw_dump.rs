//! Adapter: counts xdg-desktop-portal-hyprland's screencast streams in
//! `pw-dump` (read-only: one dump, then it exits). The same rules as the
//! shell's `crates/sharing` (its portal watch): a stream counts when it is a
//! `Video/Source` node and its name, its app or its client say xdph, so a
//! webcam never counts. Only these props are read; no titles are in them.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Object {
    #[serde(default)]
    id: u64,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    info: Option<Info>,
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    props: HashMap<String, Value>,
}

const XDPH: &str = "xdg-desktop-portal-hyprland";
const STREAM: &str = "xdph-streaming";

fn text<'a>(props: &'a HashMap<String, Value>, key: &str) -> &'a str {
    props.get(key).and_then(Value::as_str).unwrap_or("")
}

fn is_xdph(props: &HashMap<String, Value>) -> bool {
    [
        "application.name",
        "application.process.binary",
        "node.name",
    ]
    .iter()
    .any(|k| text(props, k).contains(XDPH))
}

/// xdph's running screencast streams in a `pw-dump` reply; `None` when it
/// isn't one.
pub fn count(dump: &str) -> Option<u32> {
    let objects: Vec<Object> = serde_json::from_str(dump).ok()?;
    let clients: Vec<u64> = objects
        .iter()
        .filter(|o| o.kind == "PipeWire:Interface:Client")
        .filter(|o| o.info.as_ref().is_some_and(|i| is_xdph(&i.props)))
        .map(|o| o.id)
        .collect();
    let n = objects
        .iter()
        .filter(|o| o.kind == "PipeWire:Interface:Node")
        .filter_map(|o| o.info.as_ref())
        .filter(|i| text(&i.props, "media.class") == "Video/Source")
        .filter(|i| {
            let p = &i.props;
            text(p, "node.name").starts_with(STREAM)
                || text(p, "media.name").starts_with(STREAM)
                || is_xdph(p)
                || p.get("client.id")
                    .and_then(Value::as_u64)
                    .is_some_and(|c| clients.contains(&c))
        })
        .count();
    u32::try_from(n).ok()
}

/// One `pw-dump` run (2 s at most); `None` when it can't run or answers
/// nothing usable. Its output goes to an unlinked file read once it exits
/// (pw-dump writes in tiny pieces; a pipe would wake us for each).
pub async fn probe(program: &OsStr, scratch: &Path) -> Option<u32> {
    let mut file = scratch_file(scratch).ok()?;
    let mut cmd = spectra_rt::process::Command::new(program);
    cmd.stdin(std::process::Stdio::null())
        .stdout(file.try_clone().ok()?)
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let run = cmd.status();
    let status = spectra_rt::time::timeout(Duration::from_secs(2), run)
        .await
        .ok()?
        .ok()?;
    if !status.success() {
        return None;
    }
    let mut dump = String::new();
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_to_string(&mut dump).ok()?;
    count(&dump)
}

/// A new file in `dir`, already unlinked.
fn scratch_file(dir: &Path) -> std::io::Result<File> {
    static N: AtomicU32 = AtomicU32::new(0);
    let path = dir.join(format!(
        ".spectra-files-pw-dump-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shaped like `pw-dump` while sharing (the shell's fixture): a webcam,
    // xdph's client and its streams in the shapes PipeWire may give them.
    const DUMP: &str = include_str!("pw-dump-sharing.json");

    #[test]
    fn counts_xdph_streams_not_webcams() {
        assert_eq!(count(DUMP), Some(3));
        let idle = r#"[{"id":73,"type":"PipeWire:Interface:Node","info":{"props":{"media.class":"Video/Source","node.name":"v4l2_input.usb","client.id":35}}}]"#;
        assert_eq!(count(idle), Some(0));
        assert_eq!(count("pw-dump: can't connect"), None);
    }

    #[spectra_rt::test]
    async fn probe_runs_a_program() {
        let t = tempfile::tempdir().unwrap();
        let fixture = t.path().join("dump.json");
        std::fs::write(&fixture, DUMP).unwrap();
        let fake = t.path().join("pw-dump");
        std::fs::write(
            &fake,
            format!("#!/bin/sh\nexec cat '{}'\n", fixture.display()),
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        assert_eq!(probe(fake.as_os_str(), t.path()).await, Some(3));
        assert_eq!(
            probe(t.path().join("none").as_os_str(), t.path()).await,
            None
        );
    }
}
