//! Spectra Files as xdg-desktop-portal's FileChooser backend, the way
//! Nautilus (xdg-desktop-portal-gnome) and GTK (xdg-desktop-portal-gtk) are
//! one: `spectra-files portal` owns `org.freedesktop.impl.portal.desktop.
//! spectra.files` and answers OpenFile, SaveFile and SaveFiles. Each
//! request becomes a pick session in the files service (started when none
//! runs) and a picker window (`shell/files-pick.qml`, its own Quickshell
//! process) for it; the chosen paths come back to this process only and
//! go to the asking app as `file://` URIs. The portal's `Request.Close`
//! (the app gave up) ends the pick. Apps see it only when portals.conf names
//! `spectra-files` for `org.freedesktop.impl.portal.FileChooser`
//! (`programs.spectra.files.portal`, the NixOS module).

mod iface;
pub mod options;
mod picker;

pub use iface::{FileChooser, NAME, PATH};
pub use picker::{Picker, ServicePicker};

/// Runs the portal until the bus goes or the name is taken.
pub fn run(picker: std::sync::Arc<dyn Picker>) -> anyhow::Result<()> {
    spectra_rt::block_on(async move {
        let conn = zbus::connection::Builder::session()
            .serve_at(PATH, FileChooser { picker })
            .name(NAME)
            .build()
            .await?;
        eprintln!("files: FileChooser portal on the session bus");
        let mut bus = zbus::MessageStream::from(&conn);
        use spectra_rt::stream::StreamExt;
        while let Some(m) = bus.next().await {
            if m.is_err() {
                break;
            }
        }
        Ok(())
    })
}
