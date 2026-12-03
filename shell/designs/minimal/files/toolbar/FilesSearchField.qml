import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import "../../motion"
import ".."
import "../overlays"

// The header's search field (156, MS1): a click starts its mode (filter
// `f` by default; search names `s` or contents `S`: yazi's input opens,
// typing happens there as with the keys); the mode chip at its end opens
// the menu (filter, find, search, the jumps z Z), which sets the mode.
// While a filter, a find or a search is on it shows it (a search: its
// pattern, `…` while it runs).
//   folder (the placeholder's), filter, find, search (the view's), mode
//   (FilesBar.search), on (its menu open); clicked(), menuClicked()
Rectangle {
    id: root

    property string folder: ""
    property string filter: ""
    property string find: ""
    property var search: null
    property var mode: ({
            mode: "filter",
            text: "Filter this folder",
            icon: "filter_alt"
        })
    property bool on: false

    readonly property string value: search ? search.subject + (search.running ? " …" : "") : filter !== "" ? filter : find
    readonly property string key: FilesBar.hint(mode.run ?? [])
    signal clicked
    signal menuClicked

    width: FilesLook.searchWidth
    height: Look.control[FilesLook.tool]
    radius: Look.radiusFull
    color: Theme.surface
    border.width: on ? Look.stroke.ring : 0
    border.color: Theme.primary

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: Theme.onSurface
        opacity: area.pressed ? Look.stateLayer.press : area.containsMouse ? Look.stateLayer.hover : 0
        Behavior on opacity {
            SmallAnim {}
        }
    }
    Icon {
        id: glyph
        x: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        name: root.search ? (root.search.via === "rg" ? "manage_search" : "travel_explore") : root.filter !== "" ? "filter_alt" : root.mode.icon
        size: Look.icon.sm
        color: root.value !== "" ? Theme.secondary : Theme.onSurfaceVariant
    }
    Label {
        anchors.left: glyph.right
        anchors.leftMargin: Look.space.sm
        anchors.right: chip.left
        anchors.rightMargin: Look.space.xs
        anchors.verticalCenter: parent.verticalCenter
        role: "bodySmall"
        elide: Text.ElideRight
        color: root.value !== "" ? Theme.onSurface : Theme.outline
        text: root.value !== "" ? root.value : (root.mode.mode === "filter" ? "Filter " : "Search ") + root.folder
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
        onContainsMouseChanged: {
            if (containsMouse && !chipArea.containsMouse)
                tipTimer.restart();
            else {
                tipTimer.stop();
                FilesBar.hideTip(root);
            }
        }
    }
    Timer {
        id: tipTimer
        interval: FilesLook.tipDelay
        onTriggered: FilesBar.showTip(root, root.mode.text, root.key)
    }
    // The mode: its key, and the menu that changes it.
    Rectangle {
        id: chip
        anchors.right: parent.right
        anchors.rightMargin: Look.space.xs
        anchors.verticalCenter: parent.verticalCenter
        height: parent.height - 2 * Look.space.xs
        width: chipRow.implicitWidth + 2 * Look.space.sm
        radius: Look.radiusFull
        color: chipArea.containsMouse || root.on ? Theme.secondaryContainer : Theme.surfaceContainerHigh
        Row {
            id: chipRow
            anchors.centerIn: parent
            spacing: Look.space.xs
            FilesKey {
                anchors.verticalCenter: parent.verticalCenter
                text: root.search ? (root.search.via === "rg" ? "S" : "s") : root.filter !== "" ? "f" : root.key
                tint: Theme.onSurfaceVariant
            }
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "arrow_drop_down"
                size: Look.icon.sm
                color: Theme.onSurfaceVariant
            }
        }
        MouseArea {
            id: chipArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.menuClicked()
            onContainsMouseChanged: {
                if (containsMouse) {
                    tipTimer.stop();
                    FilesBar.hideTip(root);
                }
            }
        }
    }
}
