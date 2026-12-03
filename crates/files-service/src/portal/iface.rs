//! The D-Bus side: `org.freedesktop.impl.portal.FileChooser` and the
//! per-request `org.freedesktop.impl.portal.Request` (its `Close`).

use std::sync::Arc;

use spectra_files_core::model::PickKind;
use spectra_rt::sync::mpsc;
use zbus::object_server::ObjectServer;
use zbus::{OwnedObjectPath, interface};

use super::options::{Options, Results, results, spec};
use super::picker::Picker;

pub const NAME: &str = "org.freedesktop.impl.portal.desktop.spectra.files";
pub const PATH: &str = "/org/freedesktop/portal/desktop";

pub struct FileChooser {
    pub picker: Arc<dyn Picker>,
}

struct Request {
    close: mpsc::UnboundedSender<()>,
}

#[interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        let _ = self.close.send(());
    }
}

impl FileChooser {
    #[allow(clippy::too_many_arguments)]
    async fn pick(
        &self,
        server: &ObjectServer,
        kind: PickKind,
        handle: OwnedObjectPath,
        app_id: String,
        parent: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        let s = spec(kind, &app_id, &parent, &title, &options);
        let (tx, rx) = mpsc::unbounded_channel();
        // `None`: added (`Some` hands it back when the path was taken).
        let exported = matches!(
            server.at(handle.as_ref(), Request { close: tx }).await,
            Ok(None)
        );
        let r = self.picker.pick(s.clone(), rx).await;
        if exported {
            let _ = server.remove::<Request, _>(handle.as_ref()).await;
        }
        match r {
            Ok(r) => results(&r, &s),
            Err(e) => {
                eprintln!("files: portal: {e:#}");
                (2, Results::default())
            }
        }
    }
}

#[interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    async fn open_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.pick(
            server,
            PickKind::Open,
            handle,
            app_id,
            parent_window,
            title,
            options,
        )
        .await
    }

    async fn save_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.pick(
            server,
            PickKind::Save,
            handle,
            app_id,
            parent_window,
            title,
            options,
        )
        .await
    }

    async fn save_files(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.pick(
            server,
            PickKind::SaveFiles,
            handle,
            app_id,
            parent_window,
            title,
            options,
        )
        .await
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }
}
