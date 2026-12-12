import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// yazi's confirm (trash, delete, overwrite) and pick ("Open with:"): the
// question, then the files that go or the options (the cursor on one);
// `y` / Enter yes, `n` / Esc no. The mouse: a click on an option picks
// it, the key hints are buttons, the wheel scrolls a long list.
//   ask: the service's ask; cursor
FilesOverlay {
    id: root

    property var ask: null
    property int cursor: 0

    readonly property bool pick: ask?.kind === "pick"
    readonly property var lines: pick ? (ask?.options ?? []) : (ask?.lines ?? [])
    readonly property int maxLines: 8
    onCursorChanged: list.positionViewAtIndex(cursor, pick ? ListView.Contain : ListView.Beginning)

    icon: ask?.icon ? ask.icon : pick ? "open_in_new" : ask?.danger ? "delete_forever" : "delete"
    iconColor: ask?.danger ? Theme.error : Theme.primary
    title: ask?.title ?? ""
    keys: pick ? [["j k", "move"], ["Enter", ask?.icon === "smartphone" ? "send" : "open", "<Enter>"], ["Esc", "cancel", "<Esc>"]] : [["n", "cancel", "n"], ["y", ask?.icon === "save_as" ? "save over" : ask?.danger ? "delete" : "yes", "y"]]
    height: FilesLook.bar + bodyLabel.height + Math.min(lines.length, maxLines) * Look.control.sm + Look.space.sm + Look.control.md

    // A long body wraps; one line keeps the row height.
    Item {
        id: bodyLabel
        visible: (root.ask?.body ?? "") !== ""
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: visible ? Math.max(Look.control.sm, bodyText.implicitHeight + Look.space.sm) : 0
        Label {
            id: bodyText
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            wrapMode: Text.WordWrap
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: root.ask?.body ?? ""
        }
    }
    StyledListView {
        id: list
        anchors.top: bodyLabel.bottom
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        height: Math.min(root.lines.length, root.maxLines) * Look.control.sm
        clip: true
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.lines
        delegate: Rectangle {
            id: line
            required property string modelData
            required property int index
            readonly property bool on: root.pick && index === root.cursor
            width: list.width
            height: Look.control.sm
            radius: Look.radiusFull
            color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: line.on ? Theme.onPrimaryContainer : Theme.onSurface
                opacity: area.pressed ? Look.stateLayer.press : area.containsMouse ? Look.stateLayer.hover : 0
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                role: "body"
                color: root.pick ? Theme.onSurface : Theme.onSurfaceVariant
                elide: Text.ElideMiddle
                text: line.modelData
            }
            MouseArea {
                id: area
                anchors.fill: parent
                enabled: root.pick
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    FilesKeys.askCursor = line.index;
                    FilesKeys.local("pick", "close --submit");
                }
            }
        }
    }
}
