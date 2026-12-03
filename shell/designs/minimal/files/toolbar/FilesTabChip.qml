import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import "../../motion"
import ".."

// A tab in the header (FM1; with two or more, as yazi): its number and
// name; a click switches, a middle click or its × closes (the × on the
// current tab and the hovered one, so a tap has it too), files dropped go
// to its folder.
//   tab {name, cwd}, at (its index), on
Rectangle {
    id: root

    property var tab: ({})
    property int at: 0
    property bool on: false

    readonly property bool closer: on || area.containsMouse || x1.containsMouse

    height: Look.control.sm
    width: inner.implicitWidth + 2 * Look.space.md - (closer ? Look.space.xs : 0)
    radius: Look.radiusFull
    color: on ? Theme.primaryContainer : Theme.surface
    border.width: drop.containsDrag ? Look.stroke.ring : 0
    border.color: Theme.primary

    Rectangle {
        anchors.fill: parent
        radius: parent.radius
        color: root.on ? Theme.onPrimaryContainer : Theme.onSurface
        opacity: area.pressed ? Look.stateLayer.press : area.containsMouse || drop.containsDrag ? Look.stateLayer.hover : 0
        Behavior on opacity {
            SmallAnim {}
        }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton
        cursorShape: Qt.PointingHandCursor
        onClicked: m => {
            if (m.button === Qt.MiddleButton)
                FilesMouse.tabClose(root.at);
            else if (!root.on)
                FilesMouse.tab(root.at);
        }
    }
    Row {
        id: inner
        anchors.verticalCenter: parent.verticalCenter
        x: Look.space.md
        spacing: Look.space.xs + Look.stroke.ring
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            font.weight: Look.type.label.weight
            color: root.on ? Theme.primary : Theme.outline
            text: root.at + 1
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            color: root.on ? Theme.onPrimaryContainer : Theme.onSurfaceVariant
            text: root.tab.name ?? ""
        }
        Item {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.closer
            width: Look.icon.md
            height: Look.icon.md
            Rectangle {
                anchors.fill: parent
                radius: Look.radiusFull
                color: root.on ? Theme.onPrimaryContainer : Theme.onSurface
                opacity: x1.containsMouse ? Look.stateLayer.hover : 0
            }
            Icon {
                anchors.centerIn: parent
                name: "close"
                size: Look.icon.sm
                color: root.on ? Theme.onPrimaryContainer : Theme.onSurfaceVariant
            }
            MouseArea {
                id: x1
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: FilesMouse.tabClose(root.at)
            }
        }
    }
    DropArea {
        id: drop
        anchors.fill: parent
        enabled: (root.tab.cwd ?? "") !== "" && !root.tab.cwd.startsWith("places:")
        onDropped: e => {
            const ext = e.source === null;
            if (FilesMouse.dropOn(root.tab.cwd, e.urls, e.action, ext))
                e.accept(ext ? Qt.CopyAction : e.action);
        }
    }
}
