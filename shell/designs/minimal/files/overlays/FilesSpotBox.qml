import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// yazi's spot (Tab): the hovered file's facts as a table, its sections'
// titles in the accent, a label and value per row, the cursor on one
// (`c c` copies its value); h l swipe to the previous or next file, Tab or
// Esc close. A click picks a row.
//   spot (the service's), rows (FilesKeys.spotRows), cursor
FilesOverlay {
    id: root

    property var spot: null
    property var rows: []
    property int cursor: 0

    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)

    icon: FilesLook.icon(spot?.kind ?? "file")
    iconColor: FilesLook.tint(spot?.kind ?? "file")
    title: spot?.name ?? ""
    keys: [["k j", "move"], ["h l", "swipe", "l"], ["c c", "copy"], ["Tab", "close", "<Tab>"]]
    implicitHeight: FilesLook.bar + Math.max(1, rows.length) * Look.control.sm + Look.space.sm + Look.control.md

    StyledListView {
        id: list
        anchors.fill: parent
        anchors.leftMargin: Look.space.sm
        anchors.rightMargin: Look.space.sm
        anchors.bottomMargin: Look.space.sm
        clip: true
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.rows
        delegate: Rectangle {
            id: line
            required property var modelData
            required property int index
            readonly property bool on: index === root.cursor && !modelData.head
            width: list.width
            height: Look.control.sm
            radius: Look.radiusFull
            color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)
            Label {
                visible: line.modelData.head
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                role: "label"
                color: Theme.primary
                text: line.modelData.k
            }
            Row {
                visible: !line.modelData.head
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                spacing: Look.space.sm
                Label {
                    width: Look.space.xxl * 3
                    role: "bodySmall"
                    color: line.on ? Theme.onPrimaryContainer : Theme.onSurfaceVariant
                    text: line.modelData.k
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width - Look.space.xxl * 3 - parent.spacing
                    text: line.modelData.v
                    font.family: FilesLook.mono
                    font.pixelSize: Look.type.label.size
                    color: line.on ? Theme.onPrimaryContainer : Theme.onSurface
                    elide: Text.ElideMiddle
                }
            }
            MouseArea {
                anchors.fill: parent
                enabled: !line.modelData.head
                onClicked: FilesKeys.spotCursor = line.index
            }
        }
    }
}
