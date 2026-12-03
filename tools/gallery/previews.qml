import Quickshell
import Quickshell.Io
import QtQuick
import "shell/core"
import "shell/designs/minimal/files/list"

// The preview column for each preview type (previews.sh): the service's
// real previews of sample files, one PNG each.
ShellRoot {
    id: root

    readonly property string out: Quickshell.env("GALLERY_OUT") || "."
    readonly property string style: Quickshell.env("GALLERY_STYLE") || "filled"
    property var items: []
    property int index: -1

    FileView {
        path: Quickshell.env("GALLERY_DATA") || ""
        blockLoading: true
        onLoaded: root.items = JSON.parse(text())
    }

    function next(): void {
        index++;
        if (items.length === 0)
            console.log("GALLERY FAIL no previews in GALLERY_DATA");
        if (index >= items.length) {
            console.log("GALLERY DONE");
            Qt.quit();
            return;
        }
        const it = items[index];
        pane.hovered = it.row;
        pane.path = it.preview.path;
        pane.preview = it.preview;
        grab.restart();
    }

    Component.onCompleted: {
        ThemeFile.fake = {
            style: root.style,
            font: "rubik"
        };
        Qt.callLater(next);
    }

    FloatingWindow {
        implicitWidth: 520
        implicitHeight: 620
        color: Theme.surfaceContainer

        FilesPreview {
            id: pane
            x: 16
            y: 16
            width: 440
            height: 560
        }
        Timer {
            id: grab
            interval: 1200
            onTriggered: {
                const path = root.out + "/FilesPreview-" + root.items[root.index].type + "-" + root.style + ".png";
                pane.grabToImage(r => {
                    r.saveToFile(path);
                    console.log("GALLERY WROTE " + path);
                    root.next();
                });
            }
        }
    }
}
