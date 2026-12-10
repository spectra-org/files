import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// The right-click menu and the toolbar's menus (FilesMouse.menu): one
// card of the kit's menu rows (FilesMenuList) with the key that does the
// same at the right. It fills the window: a click outside closes it.
// Keys: j k / arrows move, Enter runs, Esc closes; any other key closes
// it and works as usual. An item with a `sub` (Nextcloud ▸, 174) opens a
// second card beside its row (hovered, clicked, l or Enter; h or Esc
// closes it again).
// An item with a `tip` (Undo: the operation it undoes) shows it beside the
// card while hovered or the keys' cursor is on it.
//   items: FilesMouse.menuItems; at: {x, y, right} (the window's; right:
//   the card's right edge at x); cursor; subItems, subOpen, subCursor
Item {
    id: root

    property var items: []
    property var at: null
    property int cursor: -1
    property var subItems: []
    property int subOpen: -1
    property int subCursor: -1

    readonly property int pad: Look.space.sm
    // The row the pointer is on (-1 none); its tip, else the cursor's.
    readonly property int hover: list.hover
    readonly property int tipIndex: hover >= 0 ? hover : cursor
    readonly property string tipText: items[tipIndex]?.tip ?? ""
    readonly property bool tool: FilesBar.isTool(at?.kind ?? "")

    visible: at !== null && items.length > 0

    // The pointer on an item with a submenu opens it; on another closes it.
    onHoverChanged: {
        if (hover >= 0)
            FilesMouse.subHover(hover);
    }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: FilesMouse.closeMenu()
        onWheel: w => FilesMouse.closeMenu()
    }

    Surface {
        id: card
        readonly property real want: (root.at?.y ?? 0)
        readonly property real wantX: (root.at?.right ?? false) ? (root.at?.x ?? 0) - width : (root.at?.x ?? 0)
        x: Math.max(root.pad, Math.min(root.width - width - root.pad, wantX))
        y: want + height > root.height - root.pad ? Math.max(root.pad, Math.min(want - height, root.height - root.pad - height)) : want
        width: root.tool ? FilesLook.menuWidth : Look.barPopoutMinWidth + 2 * Look.space.xxl
        height: Math.min(list.implicitHeight + 2 * Look.space.xs, root.height - 2 * root.pad)
        radius: Look.radiusNormal
        floating: true
        level: "high"
        clip: true

        MouseArea {
            anchors.fill: parent
        }
        FilesMenuList {
            id: list
            x: Look.space.xs
            y: Look.space.xs
            width: parent.width - 2 * Look.space.xs
            items: root.items
            cursor: root.subOpen >= 0 ? root.subOpen : root.cursor
            onClicked: i => FilesMouse.menuRun(i)
            onOutClicked: i => FilesMouse.menuOut(i)
        }
    }

    // The submenu, beside its row (left of the card when the window ends).
    Surface {
        id: subCard
        readonly property Item parentRow: root.subOpen >= 0 ? list.rowAt(root.subOpen) : null
        readonly property real toRight: card.x + card.width - Look.space.xs
        visible: root.visible && parentRow !== null && root.subItems.length > 0
        x: toRight + width <= root.width - root.pad ? toRight : Math.max(root.pad, card.x - width + Look.space.xs)
        y: parentRow ? Math.max(root.pad, Math.min(root.height - root.pad - height, card.y + list.y + parentRow.y + parentRow.height - Look.control.sm - Look.space.xs)) : 0
        width: Look.barPopoutMinWidth + 2 * Look.space.xxl
        height: subList.implicitHeight + 2 * Look.space.xs
        radius: Look.radiusNormal
        floating: true
        level: "high"
        z: 1

        MouseArea {
            anchors.fill: parent
        }
        FilesMenuList {
            id: subList
            x: Look.space.xs
            y: Look.space.xs
            width: parent.width - 2 * Look.space.xs
            items: root.subItems
            cursor: root.subCursor
            onClicked: i => FilesMouse.subRun(i)
        }
    }

    // The hovered item's tip, beside the card (left of it when the window
    // ends), level with its row.
    Surface {
        id: tip
        readonly property Item tipRow: root.tipText !== "" ? list.rowAt(root.tipIndex) : null
        readonly property real toRight: card.x + card.width + Look.space.xs
        visible: root.visible && tipRow !== null
        level: "highest"
        floating: true
        radius: Look.radiusSmall
        width: Math.min(tipLabel.implicitWidth + 2 * Look.space.sm, root.width - 2 * root.pad)
        height: Look.control.sm - Look.space.xs
        x: toRight + width <= root.width - root.pad ? toRight : Math.max(root.pad, card.x - width - Look.space.xs)
        y: tipRow ? card.y + list.y + tipRow.y + tipRow.height - Look.control.sm + (Look.control.sm - height) / 2 : 0

        Label {
            id: tipLabel
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.width - 2 * Look.space.sm)
            role: "bodySmall"
            elide: Text.ElideMiddle
            text: root.tipText
        }
    }
}
