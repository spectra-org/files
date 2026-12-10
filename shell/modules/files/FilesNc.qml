pragma Singleton

import Quickshell
import QtQuick
import "keys.js" as K
import "nextcloud.js" as N

// The Nextcloud overlays (174) in the window: the panel the service sent
// (share options, versions, activity, a conflict), its list's cursor and a
// conflict's selected card; keys and buttons run Files commands (nextcloud.js).
// Open in browser opens only the address the service answered to the
// user's own press (AppScope.openUrl where the kit has it). Data only.
//   panel, cursor, side, rows; key(k), press(button), close()
Singleton {
    id: root

    property var panel: null
    property int cursor: 0
    property string side: "mine"
    readonly property var rows: N.rows(panel)
    readonly property var buttons: N.buttons(panel, rows[cursor] ?? null)

    function close(): void {
        if (panel !== null)
            Files.run(["nc_close"]);
        panel = null;
        if (FilesKeys.overlay === "nextcloud")
            FilesKeys.overlay = "";
    }

    function act(a: var): void {
        if (a.close) {
            close();
        } else if (a.copy !== undefined) {
            Quickshell.clipboardText = a.copy;
            FilesKeys.say("info", "Link copied");
        } else if (a.side !== undefined) {
            side = a.side;
        } else if (a.step !== undefined) {
            cursor = K.arrow(cursor, rows.length, a.step, 10);
        } else if (a.run) {
            Files.run(a.run);
        }
    }

    // A key while a panel shows; true: taken (every key is: it is modal).
    function key(k: string): bool {
        const f = K.find(FilesLink.keymap.list ?? [], [k]);
        const run = f.exact?.run?.[0] ?? "";
        const step = K.nameOf(run) === "arrow" ? (K.argsOf(run).args[0] ?? "") : "";
        const a = N.key(panel, k, cursor, side, step);
        if (a !== null)
            act(a);
        return true;
    }

    function press(b: var): void {
        act(b.copy !== undefined ? {
            copy: b.copy
        } : {
            run: b.run
        });
    }

    function openUrl(url: string): void {
        // AppScope (the kit, decision 169) runs it in its own scope; older
        // kits open it as Qt does.
        if (typeof AppScope !== "undefined")
            AppScope.openUrl(url);
        else
            Qt.openUrlExternally(url);
    }

    Connections {
        target: FilesLink
        function onNcPanel(p) {
            if (p.kind === "none") {
                root.panel = null;
                if (FilesKeys.overlay === "nextcloud")
                    FilesKeys.overlay = "";
                return;
            }
            if (root.panel?.kind !== p.kind || root.panel?.name !== p.name) {
                root.cursor = 0;
                root.side = "mine";
            }
            root.panel = p;
            root.cursor = Math.min(root.cursor, Math.max(0, root.rows.length - 1));
            FilesKeys.overlay = "nextcloud";
        }
        function onUrl(url) {
            root.openUrl(url);
        }
    }
}
