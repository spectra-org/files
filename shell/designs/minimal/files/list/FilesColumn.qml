import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/mouse.js" as M
import "../../../../modules/files/groups.js" as G
import "../.."
import "../../blocks"
import ".."

// A column card (FM1): a list that keeps the cursor `scrolloff` rows from
// its edges (yazi); the wheel and touchpad scroll it like every Spectra
// list, and a cursor that would leave the rows shown comes along (as
// yazi's wheel), so it never goes out of sight. The mouse by `role`:
// current (click, Ctrl/Shift+click, double-click, middle, right-click, a
// rubber band from the empty space, a row drags out), parent (click
// goes there), preview (click shows the row, twice goes in); folder rows
// and the column's own folder (`dir`) take drops.
//   count, cursor (-1: none), rowAt(i) -> row; selectedAt(i), yankedAt(i),
//   cut; current: the cursor is the parent's current folder (not the
//   cursor); linemode, scrolloff; role, dir; first, shown: the first row
//   shown and how many fit; seek: the first row (a preview's K / J);
//   groups: the current column's date groups (157, DG2: the first label
//   pinned above the list, the others label items; never rows)
Rectangle {
    id: root

    property int count: 0
    property int cursor: -1
    property var rowAt: i => null
    property var selectedAt: i => false
    property var yankedAt: i => false
    property bool cut: false
    property bool current: false
    property string linemode: "none"
    property int scrolloff: 5
    property string role: ""
    property string dir: ""
    property int seek: -1
    property var groups: []
    readonly property bool lead: role === "current"
    readonly property var gs: lead ? (groups ?? []) : []
    // List items: the rows and the label items between groups.
    readonly property int items: G.items(gs, count)
    // The pinned label's height (none without groups).
    readonly property int pin: gs.length > 0 ? FilesLook.row : 0
    readonly property int topItem: Math.max(0, Math.floor((list.contentY + list.topMargin) / FilesLook.row + 0.01))
    readonly property int first: Math.max(0, Math.min(count - 1, G.rowOf(gs, topItem, true)))
    readonly property int shown: Math.max(1, Math.floor((height - 2 * FilesLook.cardPad - pin) / FilesLook.row))
    // Content y of the column's y 0 (rows start at content y 0).
    readonly property real scrollY: list.contentY - FilesLook.cardPad - pin
    readonly property var band: lead ? FilesMouse.band : null

    // Programmatic moves (the cursor's) are not the user's scrolling.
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
    // The list's top at item `top`.
    function place(top: real): void {
        const max = Math.max(0, items * FilesLook.row - list.height);
        placing = true;
        list.contentY = Math.max(0, Math.min(max, top * FilesLook.row)) - list.topMargin;
        placing = false;
    }
    // Keeps the cursor `scrolloff` rows inside (keys, the service).
    function follow(): void {
        if (seek >= 0)
            return place(G.item(gs, seek));
        if (cursor < 0)
            return;
        const c = G.item(gs, cursor);
        const top = (list.contentY + list.topMargin) / FilesLook.row;
        const so = Math.min(scrolloff, Math.floor((shown - 1) / 2));
        if (c < top + so)
            place(c - so);
        else if (c > top + shown - 1 - so)
            place(c - shown + 1 + so);
    }
    onCursorChanged: follow()
    onCountChanged: follow()
    onGsChanged: follow()
    onShownChanged: follow()
    onSeekChanged: follow()

    // Scrolled by the user: the cursor comes into the rows shown.
    Timer {
        id: catchUp
        interval: 60
        onTriggered: {
            const top = (list.contentY + list.topMargin) / FilesLook.row;
            const so = Math.min(root.scrolloff, Math.floor((root.shown - 1) / 2));
            const max = Math.max(0, (list.contentHeight - list.height + list.topMargin + list.bottomMargin) / FilesLook.row);
            const [lo, hi] = M.inView(top, root.shown, root.items, so, max);
            const c = G.item(root.gs, root.cursor);
            const j = Math.max(lo, Math.min(hi, c));
            const to = G.rowOf(root.gs, j, c <= j);
            if (to !== root.cursor && root.count > 0)
                FilesMouse.scrolled(to);
        }
    }

    // Rows `a`..`b` (or null) of the list items content y `c0`..`c1` touch.
    function rowsIn(c0: real, c1: real): var {
        const a = Math.floor(Math.min(c0, c1) / FilesLook.row);
        const b = Math.floor(Math.max(c0, c1) / FilesLook.row);
        if (items === 0 || a > items - 1 || b < 0)
            return null;
        const ra = G.rowOf(gs, Math.max(0, a), true);
        const rb = G.rowOf(gs, Math.min(items - 1, b), false);
        return ra > rb ? null : [ra, rb];
    }
    // The column y of row `i`'s bottom.
    function bottomOf(i: int): real {
        return FilesLook.cardPad + pin + (G.item(gs, i) + 1) * FilesLook.row - list.contentY;
    }
    function mods(m: int): var {
        return {
            ctrl: (m & Qt.ControlModifier) !== 0,
            shift: (m & Qt.ShiftModifier) !== 0
        };
    }

    radius: FilesLook.cardRadius
    color: Theme.surface
    clip: true

    // The column's own folder: drops, the empty space's clicks and band.
    DropArea {
        anchors.fill: parent
        enabled: root.dir !== "" && root.role !== ""
        onDropped: drop => {
            const ext = drop.source === null;
            if (FilesMouse.dropOn(root.dir, drop.urls, drop.action, ext))
                drop.accept(ext ? Qt.CopyAction : drop.action);
        }
    }
    FilesBand {
        id: empty
        anchors.fill: parent
        column: root
        enabled: root.lead
    }

    StyledListView {
        id: list
        anchors.fill: parent
        anchors.topMargin: FilesLook.cardPad + root.pin
        anchors.bottomMargin: FilesLook.cardPad
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.items
        clip: root.pin > 0
        onContentYChanged: {
            if (!root.placing && root.lead && !catchUp.running && Date.now() - root.userAt < 1000)
                catchUp.start();
        }

        delegate: FilesSlot {
            column: root
        }
    }

    // The pinned label: the group at the list's top (DG2). Above the list,
    // never over a row (the list clips while it shows), and a click on it
    // does nothing.
    Item {
        width: root.width
        height: FilesLook.cardPad + root.pin
        visible: root.pin > 0
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }
    }
    FilesGroupLabel {
        x: FilesLook.cardPad
        y: FilesLook.cardPad
        width: root.width - 2 * FilesLook.cardPad
        visible: root.pin > 0
        label: G.pinned(root.gs, root.topItem)
        n: G.size(root.gs, G.groupOf(root.gs, G.rowOf(root.gs, root.topItem, false)), root.count)
    }

    Rectangle {
        visible: empty.rect !== null
        x: empty.rect?.x ?? 0
        y: empty.rect?.y ?? 0
        width: empty.rect?.width ?? 0
        height: empty.rect?.height ?? 0
        radius: Look.radiusSmall / 2
        color: Qt.alpha(Theme.tertiary, Look.stateLayer.press)
        border.width: Look.stroke.hairline
        border.color: Theme.tertiary
    }

    // A drag out of the current column through the platform (other apps
    // take it; Files' own drop areas too), its picture the chip
    // (FilesDragChip) grabbed first. `text/uri-list` for file managers,
    // browsers and terminals, the paths as `text/plain` for text fields
    // (as Nautilus). Copy, move and link are offered; the target picks
    // (Hyprland always picks move when it is offered).
    function startDrag(i: int, from: Item): void {
        const paths = FilesMouse.dragPaths(i);
        const r = rowAt(i);
        if (paths.length === 0 || !r)
            return;
        FilesMouse.drag = {
            paths: paths,
            name: r.n,
            kind: r.d ? "folder" : (r.k ?? "file"),
            shown: false
        };
        chip.grabToImage(g => {
            from.x = 0;
            from.y = 0;
            proxy.Drag.imageSource = g.url;
            proxy.Drag.hotSpot.x = Look.space.md;
            proxy.Drag.hotSpot.y = chip.height / 2;
            proxy.Drag.mimeData = {
                "text/uri-list": M.uriList(paths),
                "text/plain": M.textList(paths)
            };
            proxy.Drag.active = true;
        });
    }
    Item {
        id: proxy
        Drag.dragType: Drag.Automatic
        Drag.supportedActions: Qt.MoveAction | Qt.CopyAction | Qt.LinkAction
        Drag.proposedAction: Qt.MoveAction
        Drag.onDragFinished: {
            proxy.Drag.active = false;
            FilesMouse.drag = null;
        }
    }
    FilesDragChip {
        id: chip
        x: -width - Look.space.xxl
        drag: FilesMouse.drag
    }
}
