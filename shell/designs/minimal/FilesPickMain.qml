import Quickshell
import QtQuick
import "../../modules/files"
import "files/window"

// A picker process's design root (the FileChooser portal): one window for
// one pick (SPECTRA_FILES_SESSION), floated over the focused window (the
// app that asked); it ends with the pick.
Scope {
    FilesWindow {
        picker: true
        open: true
        screen: Quickshell.screens.find(s => s.name === FilesPicker.screen) ?? Quickshell.screens[0]
    }
    Connections {
        target: FilesLink
        function onClosed() {
            Qt.quit();
        }
    }
}
