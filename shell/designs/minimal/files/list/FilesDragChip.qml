import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."

// What a drag of files looks like (FM1): a floating pill with the first
// file's icon and name and how many go along, as Nautilus' drag badge.
//   drag: FilesMouse.drag ({paths, name, kind})
Surface {
    id: root

    property var drag: null
    readonly property int more: Math.max(0, (drag?.paths?.length ?? 1) - 1)

    level: "highest"
    floating: true
    radius: Look.radiusFull
    width: Math.min(Look.fieldWidth, inner.implicitWidth + 2 * Look.space.md)
    height: Look.control.sm

    Row {
        id: inner
        x: Look.space.md
        width: root.width - 2 * Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: FilesLook.icon(root.drag?.kind ?? "file")
            color: FilesLook.tint(root.drag?.kind ?? "file")
            filled: true
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Look.fieldWidth - Look.icon.md - (badge.visible ? badge.width : 0) - 2 * Look.space.md - 2 * parent.spacing)
            role: "label"
            elide: Text.ElideMiddle
            text: root.drag?.name ?? ""
        }
        Rectangle {
            id: badge
            anchors.verticalCenter: parent.verticalCenter
            visible: root.more > 0
            height: Look.icon.sm
            width: Math.max(height, count.implicitWidth + Look.space.sm)
            radius: height / 2
            color: Theme.primary
            Label {
                id: count
                anchors.centerIn: parent
                role: "caption"
                font.weight: Look.type.label.weight
                color: Theme.onPrimary
                text: "+" + root.more
            }
        }
    }
}
