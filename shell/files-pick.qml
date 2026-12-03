//@ pragma UseQApplication
// A picker window of the FileChooser portal: `qs -p shell/files-pick.qml`
// with SPECTRA_FILES_SESSION (the portal starts one per Open or Save
// dialog). Its own app id, so Hyprland rules can tell it from the app.
//@ pragma Env QT_QPA_PLATFORMTHEME=gtk3
//@ pragma AppId spectra-files-pick
//@ pragma ShellId spectra-files-pick
import Quickshell
import QtQuick

ShellRoot {
    LazyLoader {
        active: true
        source: "designs/" + (Quickshell.env("SPECTRA_DESIGN") || "minimal") + "/FilesPickMain.qml"
    }
}
