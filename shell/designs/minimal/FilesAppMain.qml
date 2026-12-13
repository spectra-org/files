import Quickshell
import QtQuick
import "../../modules/files"
import "files/window"

// The files app process's design root: the window of the main session.
// First makes sure it is the only app (FilesApp.link.claim(): an older one
// is raised and this one quits). `close = "hide"` keeps the window and its
// state so reopening is instant; "quit" ends the process.
Scope {
    id: root

    property bool mine: false
    property bool wasOpen: false
    readonly property bool open: FilesApp.openOn !== ""
    property bool made: false
    property string lastOn: ""

    Connections {
        target: FilesApp.link
        function onClaimed() {
            root.mine = true;
        }
    }
    // The service closed the session (q): the window goes like Esc would.
    Connections {
        target: FilesLink
        function onClosed() {
            FilesApp.close();
        }
    }

    LazyLoader {
        active: root.mine && root.made
        FilesWindow {
            open: root.open
            // Without Hyprland the desktop picks the output (a set screen only
            // misleads its first size and scale).
            screen: Quickshell.env("HYPRLAND_INSTANCE_SIGNATURE") ? (Quickshell.screens.find(s => s.name === root.lastOn) ?? Quickshell.screens[0]) : null
        }
    }

    onOpenChanged: {
        if (open) {
            wasOpen = true;
            lastOn = FilesApp.openOn;
            made = true;
        } else if (wasOpen && FilesApp.closeMode === "quit")
            Qt.callLater(Qt.quit);
    }
    Component.onCompleted: {
        wasOpen = open;
        made = open;
        lastOn = FilesApp.openOn;
        FilesApp.link.claim();
    }
}
