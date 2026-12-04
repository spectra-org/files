pragma Singleton

import Quickshell
import Quickshell.Hyprland
import QtQuick

// A picker process (the FileChooser portal): where its window opens, the
// focused monitor (the app that asked had the focus); which kind it is
// (the window keeps its size per kind, 158); and the asking app's window
// class, read once at start (the app still has the focus) and told to
// the service so an app without a portal id is remembered by it. Only the
// class, never a title. Not FilesApp, which would claim the app and its
// global in every picker.
Singleton {
    readonly property string screen: Hyprland.focusedMonitor?.name ?? Quickshell.screens[0]?.name ?? ""
    readonly property string kind: Quickshell.env("SPECTRA_FILES_PICK_KIND") === "save" ? "save" : "open"
    property string appClass: ""
    property bool told: false

    function tell(): void {
        if (told || appClass === "" || !FilesLink.connected || !FilesLink.view?.pick)
            return;
        told = true;
        Files.run(["pick_app " + JSON.stringify(appClass)]);
    }

    Component.onCompleted: {
        const t = Hyprland.activeToplevel;
        const c = t?.wayland?.appId || t?.lastIpcObject?.class || "";
        appClass = c === "spectra-files-pick" ? "" : c;
    }

    Connections {
        target: FilesLink
        function onConnectedChanged() {
            tell();
        }
        function onViewChanged() {
            tell();
        }
    }
}
