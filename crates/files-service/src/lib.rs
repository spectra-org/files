//! The files service: the file manager's state (`manager`), the file system
//! (`fs`, `ops`, `trash`, `watch`), the task queue, archives, previews, openers, the
//! keymap and the socket service, plus the FileChooser portal and the CLI.

pub mod archive;
pub mod cli;
pub mod clipboard;
pub mod fs;
pub mod keymap;
pub mod manager;
pub mod nextcloud;
pub mod notify;
pub mod open;
pub mod ops;
pub mod places;
pub mod portal;
pub mod preview;
pub mod roots;
pub mod search;
pub mod service;
pub mod settings;
pub mod share;
pub mod tasks;
pub mod trash;
pub mod undo;
pub mod watch;
