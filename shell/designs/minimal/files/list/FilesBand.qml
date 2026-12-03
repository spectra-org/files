import QtQuick
import "../../../../modules/files"
import ".."

// The current column's empty space (FilesColumn): a click drops the
// selection, a right click opens the folder's menu, a drag draws a rubber
// band that selects the rows it covers (Ctrl keeps the selection). Rows
// themselves drag (FilesSlot), as in Nautilus.
//   column: the FilesColumn; rect: the band in the column (null: none)
MouseArea {
    id: root

    required property Item column
    property var rect: null
    property real fromX: 0
    property real fromC: 0
    property bool add: false
    property bool moved: false

    acceptedButtons: Qt.LeftButton | Qt.RightButton
    preventStealing: true

    // Rows content y `c0`..`c1` (column y + scroll) touch, or null; date
    // group labels are no rows (FilesColumn.rowsIn).
    function rows(c0: real, c1: real): var {
        return column.rowsIn(c0, c1);
    }

    function begin(x: real, y: real, m: int): void {
        fromX = x;
        fromC = y + column.scrollY;
        add = (m & Qt.ControlModifier) !== 0;
        moved = false;
    }
    function move(x: real, y: real): void {
        const c = y + column.scrollY;
        if (!moved && Math.abs(x - fromX) + Math.abs(c - fromC) < Qt.styleHints.startDragDistance)
            return;
        moved = true;
        const top = Math.min(fromC, c) - column.scrollY;
        rect = {
            x: Math.min(fromX, x),
            y: top,
            width: Math.abs(x - fromX),
            height: Math.abs(c - fromC)
        };
        const r = rows(fromC, c);
        FilesMouse.band = r === null ? null : {
            a: r[0],
            b: r[1]
        };
    }
    // True: it was a band (not a click).
    function end(x: real, y: real): bool {
        const was = moved;
        const r = moved ? rows(fromC, y + column.scrollY) : null;
        rect = null;
        moved = false;
        FilesMouse.band = null;
        if (r !== null) {
            const down = y + column.scrollY >= fromC;
            FilesMouse.bandDone(down ? r[0] : r[1], down ? r[1] : r[0], add);
        } else if (was && !add)
            FilesMouse.clickEmpty();
        return was;
    }

    onPressed: m => {
        if (m.button === Qt.RightButton) {
            const p = mapToItem(null, m.x, m.y);
            FilesMouse.contextEmpty(p.x, p.y);
        } else
            begin(m.x, m.y, m.modifiers);
    }
    onPositionChanged: m => {
        if (pressedButtons & Qt.LeftButton)
            move(m.x, m.y);
    }
    onReleased: m => {
        if (m.button === Qt.LeftButton && !end(m.x, m.y))
            FilesMouse.clickEmpty();
    }
}
