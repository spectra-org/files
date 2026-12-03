import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."

// A date group's label (157, DG2): its name, how many files, a hairline to
// the end. No row: a left click on it does nothing (the cursor, a
// selection and drags only ever take rows); a right click is the folder's.
//   label, n
Item {
    id: root

    property string label: ""
    property int n: 0

    implicitHeight: FilesLook.row
    height: FilesLook.row

    Row {
        id: text
        anchors.left: parent.left
        anchors.leftMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            text: root.label
            color: Theme.onSurfaceVariant
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.n > 0
            role: "caption"
            text: String(root.n)
            color: Theme.outline
        }
    }
    Rectangle {
        anchors.left: text.right
        anchors.leftMargin: Look.space.md
        anchors.right: parent.right
        anchors.rightMargin: Look.space.sm
        anchors.verticalCenter: parent.verticalCenter
        height: Look.stroke.hairline
        color: Theme.outlineVariant
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
    }
}
