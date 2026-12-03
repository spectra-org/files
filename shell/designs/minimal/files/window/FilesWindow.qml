import Quickshell
import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import ".."

// The files window: AppWindow titled "Files" (class spectra-files, the
// app's own app id), the FM1 content inside. A picker window (the portal)
// is titled by its app's request and ends with the pick. Esc is a yazi key
// here, never "close the window".
//   screen: the screen it opens on (sizes it); picker: a pick's window
AppWindow {
    id: win

    property bool picker: false

    title: picker ? (FilesLink.view?.pick?.title || "Choose files") : "Files"
    mode: picker ? "float" : FilesApp.windowMode
    memory: picker ? "" : Paths.stateDir + "/files/window.json"
    escCloses: false
    preferred: Qt.size(Math.round(Math.min(FilesLook.floatSize.width, (screen?.width ?? FilesLook.floatSize.width) * FilesLook.floatShare)), Math.round(Math.min(FilesLook.floatSize.height, (screen?.height ?? FilesLook.floatSize.height) * FilesLook.floatShare)))
    minimum: FilesLook.windowMin
    // The service tells finished tasks as notifications only when the
    // window is hidden or not focused.
    readonly property bool looking: visible && (hypr?.focused ?? false)
    function tellFocus(): void {
        if (!picker)
            FilesLink.send({
                type: "focus",
                shown: visible,
                focused: looking
            });
    }
    onLookingChanged: tellFocus()
    onCloseRequested: {
        if (picker)
            FilesLink.send({
                type: "gone"
            });
        else
            FilesApp.close();
    }

    Connections {
        target: FilesLink
        function onConnectedChanged() {
            win.tellFocus();
        }
    }

    Connections {
        target: FilesApp
        enabled: !win.picker
        function onWindowRaise() {
            win.hypr.raise();
        }
        function onWindowToggle() {
            if (win.hypr.focused)
                FilesApp.close();
            else
                win.hypr.raise();
        }
    }

    FilesView {
        anchors.fill: parent
        focus: true
    }
}
