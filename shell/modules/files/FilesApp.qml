pragma Singleton
pragma ComponentBehavior: Bound

import Quickshell.Io
import QtQuick
import "../windows"

// The files window: its own Quickshell process like the music and calendar
// apps (`qs -p shell/files-app.qml`, AppLink); AppWindowState does
// open/close/toggle. In the shell: the global spectra:files and
// `qs ipc call files toggle|open|close`. In the app: IPC target `filesapp`
// (also `quit`). Closing hides it with `[files.window] close = "hide"`
// (default) or ends the app ("quit").
AppWindowState {
    id: root

    name: "files"
    shortcut: "files"
    description: "Toggle the files window"
    conf: FilesLink.view?.conf ?? ({})

    IpcHandler {
        target: root.ipcTarget

        function toggle(): void {
            root.toggle();
        }
        function open(): void {
            root.open();
        }
        function close(): void {
            root.close();
        }
        function quit(): void {
            root.quit();
        }
    }
}
