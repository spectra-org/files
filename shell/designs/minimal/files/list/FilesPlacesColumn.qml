import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/mouse.js" as M
import "../.."
import "../../blocks"
import ".."

// The Places folder's column (155, PL3, in FM1's card): its rows with a
// caption above each section (Places, Nextcloud, Devices, Network). The cursor moves
// over rows only; the captions scroll with them. The wheel scrolls it (the
// cursor comes along, as in FilesColumn); a click opens a place, a right
// click its menu, a device's button ejects or unmounts it.
//   count, cursor, rowAt(i), selectedAt(i), scrolloff; shown (rows that fit)
Rectangle {
    id: root

    property int count: 0
    property int cursor: -1
    property var rowAt: i => null
    property var selectedAt: i => false
    property int scrolloff: 5
    readonly property int first: Math.max(0, Math.floor((list.contentY + list.topMargin) / FilesLook.row + 0.01))
    readonly property int shown: Math.max(1, Math.floor((height - 2 * FilesLook.cardPad) / FilesLook.row))
    readonly property var names: ({
            places: "Places",
            nextcloud: "Nextcloud",
            devices: "Devices",
            network: "Network"
        })

    // Captions and rows as one list: {sec} or {at}.
    readonly property var items: {
        const out = [];
        let last = "";
        for (let i = 0; i < count; i++) {
            const sec = rowAt(i)?.sec ?? "";
            if (sec !== last && sec !== "")
                out.push({
                    sec: sec
                });
            last = sec;
            out.push({
                at: i
            });
        }
        return out;
    }
    readonly property int visualCursor: items.findIndex(x => x.at === cursor)

    property bool placing: false
    // When the user last scrolled (the wheel, the touchpad): only that
    // brings the cursor along, never the list settling by itself.
    property real userAt: 0
    Connections {
        target: list.wheel
        function onScrolled() {
            root.userAt = Date.now();
        }
    }
    function follow(): void {
        if (visualCursor < 0)
            return;
        const top = (list.contentY + list.topMargin) / FilesLook.row;
        const so = Math.min(scrolloff, Math.floor((shown - 1) / 2));
        let to = top;
        if (visualCursor < top + so)
            to = visualCursor - so;
        else if (visualCursor > top + shown - 1 - so)
            to = visualCursor - shown + 1 + so;
        else
            return;
        const max = Math.max(0, items.length * FilesLook.row - list.height);
        placing = true;
        list.contentY = Math.max(0, Math.min(max, to * FilesLook.row)) - list.topMargin;
        placing = false;
    }
    onVisualCursorChanged: follow()
    onItemsChanged: follow()
    onShownChanged: follow()

    // Scrolled by the user: the cursor comes to the nearest row shown.
    Timer {
        id: catchUp
        interval: 60
        onTriggered: {
            const top = (list.contentY + list.topMargin) / FilesLook.row;
            const so = Math.min(root.scrolloff, Math.floor((root.shown - 1) / 2));
            const max = Math.max(0, (list.contentHeight - list.height + list.topMargin + list.bottomMargin) / FilesLook.row);
            const [lo, hi] = M.inView(top, root.shown, root.items.length, so, max);
            if (root.visualCursor >= lo && root.visualCursor <= hi)
                return;
            const want = Math.max(lo, Math.min(hi, root.visualCursor));
            let best = -1;
            for (let v = 0; v < root.items.length; v++)
                if (root.items[v].at !== undefined && (best < 0 || Math.abs(v - want) < Math.abs(best - want)))
                    best = v;
            if (best >= 0 && root.items[best].at !== root.cursor)
                FilesMouse.scrolled(root.items[best].at);
        }
    }

    radius: FilesLook.cardRadius
    color: Theme.surface
    clip: true

    StyledListView {
        id: list
        anchors.fill: parent
        anchors.topMargin: FilesLook.cardPad
        anchors.bottomMargin: FilesLook.cardPad
        anchors.leftMargin: FilesLook.cardPad
        anchors.rightMargin: FilesLook.cardPad
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.items
        onContentYChanged: {
            if (!root.placing && !catchUp.running && Date.now() - root.userAt < 1000)
                catchUp.start();
        }

        delegate: Item {
            id: slot
            required property var modelData
            required property int index
            readonly property bool isRow: modelData.at !== undefined
            readonly property string key: "places:" + (modelData.at ?? -1)
            // ListView puts a vertical list's delegates at x 0: the list is inset.
            width: list.width
            height: FilesLook.row

            Label {
                visible: !slot.isRow
                anchors.left: parent.left
                anchors.leftMargin: Look.space.sm
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Look.space.xs
                role: "caption"
                font.weight: Look.type.label.weight
                color: Theme.outline
                text: root.names[slot.modelData.sec] ?? ""
            }
            MouseArea {
                id: area
                anchors.fill: parent
                enabled: slot.isRow
                hoverEnabled: true
                preventStealing: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                cursorShape: Qt.PointingHandCursor
                onContainsMouseChanged: {
                    if (containsMouse)
                        FilesMouse.hot = slot.key;
                    else if (FilesMouse.hot === slot.key)
                        FilesMouse.hot = "";
                }
                onClicked: m => {
                    if (m.button === Qt.LeftButton)
                        FilesMouse.placeClick(slot.modelData.at);
                    else {
                        const p = mapToItem(null, m.x, m.y);
                        FilesMouse.context(slot.modelData.at, p.x, p.y);
                    }
                }
            }
            FilesRow {
                visible: slot.isRow
                anchors.fill: parent
                row: visible ? root.rowAt(slot.modelData.at) : null
                cursor: visible && slot.modelData.at === root.cursor
                selected: visible && root.selectedAt(slot.modelData.at)
                hot: FilesMouse.hot === slot.key
                pressed: area.pressed
                outButton: true
                onOutClicked: FilesMouse.placeOut(slot.modelData.at)
            }
        }
    }
}
