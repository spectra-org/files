//! The Wayland adapter (wl-clipboard-rs: wlr and ext data-control, no
//! `wl-copy` or `wl-paste` to install). A copy is served by a thread of
//! this process until another client takes the clipboard.

use std::io::Read;
use std::time::Duration;

use wl_clipboard_rs::copy::{self, MimeSource, Options, Source};
use wl_clipboard_rs::paste::{self, ClipboardType, MimeType, Seat};

use super::{Clipboard, Items};

/// How long a copy waits for an error before it counts as served.
const SETTLE: Duration = Duration::from_millis(250);

pub struct WlClipboard;

fn empty(e: &paste::Error) -> bool {
    matches!(
        e,
        paste::Error::ClipboardEmpty | paste::Error::NoMimeType | paste::Error::NoSeats
    )
}

impl Clipboard for WlClipboard {
    fn types(&self) -> Result<Vec<String>, String> {
        match paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified) {
            Ok(t) => Ok(t),
            Err(e) if empty(&e) => Ok(Vec::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn read(&self, mime: &str) -> Result<Vec<u8>, String> {
        let (mut pipe, _) = paste::get_contents(
            ClipboardType::Regular,
            Seat::Unspecified,
            MimeType::Specific(mime),
        )
        .map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        pipe.read_to_end(&mut data).map_err(|e| e.to_string())?;
        Ok(data)
    }

    fn write(&self, items: Items) -> Result<(), String> {
        let sources = items
            .into_iter()
            .map(|(m, d)| MimeSource {
                source: Source::Bytes(d.into()),
                mime_type: copy::MimeType::Specific(m),
            })
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut o = Options::new();
            o.foreground(true).omit_additional_text_mime_types(true);
            // Returns once another client took the clipboard (or at once on
            // an error: no compositor, no data-control).
            let _ = tx.send(o.copy_multi(sources).map_err(|e| e.to_string()));
        });
        match rx.recv_timeout(SETTLE) {
            Ok(r) => r,
            Err(_) => Ok(()),
        }
    }

    fn clear(&self) -> Result<(), String> {
        copy::clear(copy::ClipboardType::Regular, copy::Seat::All).map_err(|e| e.to_string())
    }
}
