import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import "../../motion"
import ".."

// One folder of the header's path (FM1: the parents dimmed, the folder
// itself in the title's weight): a click goes there (on the folder itself:
// the path bar), files dropped on it go there (FilesSlot's rules).
//   text, path ("": not a folder), last
Item {
    id: root

    property string text: ""
    property string path: ""
    property bool last: false

    implicitWidth: label.implicitWidth + Look.space.xs
    implicitHeight: Look.control.sm

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        color: drop.containsDrag ? Theme.primary : Theme.onSurface
        opacity: area.pressed ? Look.stateLayer.press : area.containsMouse || drop.containsDrag ? Look.stateLayer.hover : 0
        Behavior on opacity {
            SmallAnim {}
        }
    }
    Label {
        id: label
        anchors.centerIn: parent
        role: "title"
        font.weight: root.last ? Look.type.title.weight : Look.type.body.weight
        font.variableAxes: ({
                "wght": root.last ? Look.type.title.weight : Look.type.body.weight
            })
        color: root.last ? Theme.onSurface : Theme.onSurfaceVariant
        text: root.text
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: root.last ? Qt.IBeamCursor : Qt.PointingHandCursor
        onClicked: root.last || root.path === "" ? FilesMouse.pathBar() : FilesMouse.crumb(root.path)
    }
    DropArea {
        id: drop
        anchors.fill: parent
        enabled: root.path !== ""
        onDropped: e => {
            const ext = e.source === null;
            if (FilesMouse.dropOn(root.path, e.urls, e.action, ext))
                e.accept(ext ? Qt.CopyAction : e.action);
        }
    }
}
