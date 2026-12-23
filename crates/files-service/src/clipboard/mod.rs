//! The system clipboard (Wayland), as Nautilus uses it: files travel as
//! `x-special/gnome-copied-files` and `text/uri-list`, a picture as
//! `image/*`, text as plain text. `Clipboard` is the port (`wl.rs` the
//! adapter, `fake.rs` the tests'); `offer` and `read` are the formats.
//! The clipboard is read only when the user pastes and written only by
//! Ctrl+C and Ctrl+X: never watched, never logged.

mod fake;
mod format;
mod wl;

pub use fake::FakeClipboard;
pub use format::{Content, offer, pasted_name, read};
pub use wl::WlClipboard;

/// Mime types and their bytes: what a copy offers.
pub type Items = Vec<(String, Vec<u8>)>;

pub trait Clipboard: Send + Sync {
    /// The mime types on offer; none when the clipboard is empty.
    fn types(&self) -> Result<Vec<String>, String>;

    /// One type's bytes.
    fn read(&self, mime: &str) -> Result<Vec<u8>, String>;

    /// Takes the clipboard with these types (until someone else does).
    fn write(&self, items: Items) -> Result<(), String>;

    /// Empties it (after a cut was pasted).
    fn clear(&self) -> Result<(), String>;
}

#[cfg(test)]
mod tests;
