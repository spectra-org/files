import Quickshell
import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import ".."

// The files window: AppWindow titled "Spectra Files" (class spectra-files, the
// app's own app id), the FM1 content inside. A picker window (the portal)
// is titled by its app's request and ends with the pick. Esc is a yazi key
// here, never "close the window".
//   screen: the screen it opens on (sizes it); picker: a pick's window
AppWindow {
    id: win

    property bool picker: false

    title: picker ? (FilesLink.view?.pick?.title || "Choose files") : "Spectra Files"
    mode: picker ? "float" : FilesApp.windowMode
    // A picker keeps its own size per kind (open, save; 158).
    memory: Paths.stateDir + (picker ? "/files/pick-" + FilesPicker.kind + ".json" : "/files/window.json")
    readonly property size wanted: picker ? FilesLook.pickSize : FilesLook.floatSize
    escCloses: false
    decorations: FilesApp.decorations
    preferred: Qt.size(Math.round(Math.min(wanted.width, (screen?.width ?? wanted.width) * FilesLook.floatShare)), Math.round(Math.min(wanted.height, (screen?.height ?? wanted.height) * FilesLook.floatShare)))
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
    onLookingChanged: {
        tellFocus();
        // The path bar closes when the window loses focus.
        if (!looking && FilesKeys.bar)
            FilesKeys.answer(false, "");
    }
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
