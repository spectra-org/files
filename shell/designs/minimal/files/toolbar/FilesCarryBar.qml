import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// "Move to…" / "Copy to…" (156): while files are carried a bar at the foot
// says what and where; go to the folder (any way: crumbs, Places, keys),
// then Move here (`move_to <folder>`, a drop) or Cancel.
//   carry {copy, count, name}, folder (where it would go)
Item {
    id: root

    property var carry: null
    property string folder: ""

    readonly property string what: !carry ? "" : carry.count === 1 && carry.name !== "" ? "“" + carry.name + "”" : carry.count + " items"

    implicitHeight: Look.control.lg + Look.space.sm

    Rectangle {
        width: parent.width
        height: Look.stroke.hairline
        color: Theme.outlineVariant
    }
    Row {
        anchors.left: parent.left
        anchors.leftMargin: FilesLook.pad
        anchors.right: buttons.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm
        clip: true
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            name: root.carry?.copy ? "file_copy" : "drive_file_move"
            color: Theme.primary
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            text: (root.carry?.copy ? "Copy " : "Move ") + root.what + " to:"
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: root.folder + " · open the folder, then " + (root.carry?.copy ? "Copy here" : "Move here")
        }
    }
    Row {
        id: buttons
        anchors.right: parent.right
        anchors.rightMargin: FilesLook.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm
        Button {
            text: "Cancel"
            kind: "tonal"
            size: "sm"
            onClicked: FilesBar.carryCancel()
        }
        Button {
            text: root.carry?.copy ? "Copy here" : "Move here"
            size: "sm"
            icon: root.carry?.copy ? "file_copy" : "drive_file_move"
            onClicked: FilesBar.carryHere()
        }
    }
}
