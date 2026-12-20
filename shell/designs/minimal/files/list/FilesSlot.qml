import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/mouse.js" as M
import "../../../../modules/files/groups.js" as G
import "../.."
import ".."

// One row of a FilesColumn with its mouse (the column's `role`): hover and
// press, clicks, the menu, a drag out of the current column, and a drop on
// a folder row (Ctrl copies, Ctrl+Shift links, else it moves; from another
// app always a copy). The drag carries `text/uri-list`, so other apps take
// it too.
//   column: the FilesColumn; index (the list's item: a row, or a date
//   group's label between rows, 157); ri: the row
Item {
    id: slot

    required property Item column
    required property int index
    readonly property var at: G.at(column.gs, index)
    readonly property int ri: at.row
    readonly property bool isLabel: at.label !== ""
    readonly property var row: isLabel ? null : column.rowAt(ri)
    readonly property string key: column.role + ":" + ri
    readonly property string path: row ? M.join(column.dir, row.n) : ""
    readonly property bool banded: column.band !== null && !isLabel && ri >= column.band.a && ri <= column.band.b

    // ListView puts a vertical list's delegates at x 0, so the slot is
    // the list's width and its parts are inset (yazi's mark sits in the
    // inset, inside the list's clip while a group label is pinned).
    width: ListView.view ? ListView.view.width : 0
    height: FilesLook.row

    FilesGroupLabel {
        anchors.fill: parent
        anchors.leftMargin: FilesLook.cardPad
        anchors.rightMargin: FilesLook.cardPad
        visible: slot.isLabel
        label: slot.at.label
        n: G.size(slot.column.gs, G.groupOf(slot.column.gs, slot.ri), slot.column.count)
    }

    FilesRow {
        id: look
        anchors.fill: parent
        anchors.leftMargin: FilesLook.cardPad
        anchors.rightMargin: FilesLook.cardPad
        visible: !slot.isLabel
        row: slot.row
        cursor: !slot.column.current && slot.ri === slot.column.cursor
        current: slot.column.current && slot.ri === slot.column.cursor
        selected: slot.column.selectedAt(slot.ri) || slot.banded
        yanked: slot.column.yankedAt(slot.ri)
        cut: slot.column.cut
        linemode: slot.column.linemode
        emblems: Files.view?.conf?.nc_emblems ?? Files.view?.nextcloud?.emblems ?? ""
        hot: FilesMouse.hot === slot.key
        pressed: area.pressed
        dropping: drop.containsDrag || (FilesMouse.drag?.over ?? "") === slot.path && slot.path !== ""
    }

    // The whole row drags, as Nautilus' rows: a band only from the empty
    // space (FilesBand), else a row grabbed beside its short name could
    // never be dragged out of the window.
    MouseArea {
        id: area
        anchors.fill: parent
        anchors.leftMargin: FilesLook.cardPad
        anchors.rightMargin: FilesLook.cardPad
        enabled: slot.column.role !== "" && slot.row !== null
        hoverEnabled: true
        preventStealing: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        cursorShape: Qt.PointingHandCursor
        drag.target: slot.column.lead ? dragged : null
        drag.threshold: Qt.styleHints.startDragDistance
        onContainsMouseChanged: {
            if (containsMouse)
                FilesMouse.hot = slot.key;
            else if (FilesMouse.hot === slot.key)
                FilesMouse.hot = "";
        }
        onPressed: m => {
            if (m.button === Qt.RightButton && slot.column.lead) {
                const s = mapToItem(null, m.x, m.y);
                FilesMouse.context(slot.ri, s.x, s.y);
            }
        }
        onClicked: m => {
            if (m.button === Qt.LeftButton)
                slot.clicked(m.modifiers);
            else if (m.button === Qt.MiddleButton && slot.column.lead)
                FilesMouse.middle(slot.ri);
        }
        onDoubleClicked: m => {
            if (m.button !== Qt.LeftButton)
                return;
            if (slot.column.lead)
                FilesMouse.doubleClick(slot.ri);
            else if (slot.column.role === "preview")
                FilesMouse.previewClick(slot.row, true);
        }
        drag.onActiveChanged: {
            if (drag.active)
                slot.column.startDrag(slot.ri, dragged);
        }
    }
    // What the mouse drags (it stays put; the platform draws the drag).
    Item {
        id: dragged
        width: 1
        height: 1
    }

    function clicked(mods: int): void {
        const role = column.role;
        if (role === "current")
            FilesMouse.click(ri, column.mods(mods));
        else if (role === "parent")
            FilesMouse.parentClick(row);
        else if (role === "preview")
            FilesMouse.previewClick(row, false);
    }

    DropArea {
        id: drop
        anchors.fill: parent
        anchors.leftMargin: FilesLook.cardPad
        anchors.rightMargin: FilesLook.cardPad
        enabled: slot.column.role !== "" && (slot.row?.d ?? false) && slot.column.dir !== ""
        onDropped: e => {
            const ext = e.source === null;
            if (FilesMouse.dropOn(slot.path, e.urls, e.action, ext))
                e.accept(ext ? Qt.CopyAction : e.action);
        }
    }
}
