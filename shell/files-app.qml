//@ pragma UseQApplication
// The files app: `qs -p shell/files-app.qml`. Its own Quickshell process:
// a shell restart or crash never closes it, and it needs no Spectra: it
// talks to the files service and starts it when none answers. The shared
// kit comes from the QML kit (spectra-org/kit/qml) through the links in
// this directory. The app id is the Hyprland class (matches
// spectra-files.desktop); SPECTRA_FILES_APP tells the module it is the app.
//@ pragma Env QT_QPA_PLATFORMTHEME=gtk3
//@ pragma Env SPECTRA_FILES_APP=1
//@ pragma AppId spectra-files
//@ pragma ShellId spectra-files
import Quickshell
import QtQuick

ShellRoot {
    LazyLoader {
        active: true
        source: "designs/" + (Quickshell.env("SPECTRA_DESIGN") || "minimal") + "/FilesAppMain.qml"
    }
}
