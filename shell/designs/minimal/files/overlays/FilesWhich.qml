import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// yazi's "which": after the first key of a sequence (g, c, m, ",", t), the
// bindings it starts, the typed part dimmed; the next key (or a click)
// picks, Esc ends.
//   pending (keys so far), items (bindings), cursor (j k moved to; -1 none)
Surface {
    id: root

    property var pending: []
    property var items: []
    property int cursor: -1

    level: "high"
    floating: true
    radius: Look.radiusNormal
    height: grid.implicitHeight + 2 * Look.space.md

    MouseArea {
        anchors.fill: parent
    }

    Grid {
        id: grid
        x: Look.space.lg
        y: Look.space.md
        width: parent.width - 2 * Look.space.lg
        columns: FilesLook.whichColumns
        rowSpacing: Look.space.xs
        columnSpacing: Look.space.lg

        Repeater {
            model: root.items
            Item {
                id: item
                required property var modelData
                required property int index
                width: (grid.width - (grid.columns - 1) * grid.columnSpacing) / grid.columns
                height: Look.space.xl
                Rectangle {
                    // The row j k moved to; Enter runs it.
                    x: -Look.space.xs
                    width: parent.width + Look.space.xs
                    height: parent.height
                    radius: Look.radiusFull
                    visible: item.index === root.cursor
                    color: Theme.primaryContainer
                }
                Rectangle {
                    // Under the pointer; a click runs it.
                    x: -Look.space.xs
                    width: parent.width + Look.space.xs
                    height: parent.height
                    radius: Look.radiusFull
                    color: item.index === root.cursor ? Theme.onPrimaryContainer : Theme.onSurface
                    opacity: whichArea.pressed ? Look.stateLayer.press : whichArea.containsMouse ? Look.stateLayer.hover : 0
                }
                MouseArea {
                    id: whichArea
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: FilesKeys.runWhich(item.modelData)
                }
                Row {
                    anchors.fill: parent
                    spacing: Look.space.sm
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Look.space.xxl * 2
                        textFormat: Text.StyledText
                        font.family: FilesLook.mono
                        font.pixelSize: Look.type.label.size
                        font.weight: Font.DemiBold
                        color: Theme.primary
                        // The typed keys dimmed, the rest bright.
                        text: "<font color='" + Theme.outline + "'>" + root.pending.join(" ") + "</font> " + item.modelData.on.slice(root.pending.length).join(" ").replace(/&/g, "&amp;").replace(/</g, "&lt;")
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - Look.space.xxl * 2 - parent.spacing
                        role: "bodySmall"
                        color: item.modelData.unsupported ? Theme.outline : Theme.onSurfaceVariant
                        elide: Text.ElideRight
                        text: item.modelData.desc
                    }
                }
            }
        }
    }
}
