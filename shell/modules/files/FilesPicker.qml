pragma Singleton

import Quickshell
import Quickshell.Hyprland
import QtQuick

// A picker process (the FileChooser portal): where its window opens, the
// focused monitor (the app that asked had the focus). Data only; not
// FilesApp, which would claim the app and its global in every picker.
Singleton {
    readonly property string screen: Hyprland.focusedMonitor?.name ?? Quickshell.screens[0]?.name ?? ""
}
