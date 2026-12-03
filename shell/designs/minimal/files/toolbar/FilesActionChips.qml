import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/toolbar.js" as T
import "../.."
import "../../blocks"
import "../../motion"
import ".."

// What a selection grows in the status line (156, MS1): Cut, Copy, Move
// to…, Trash and ⋯ (the selection's right-click menu), each the command
// its key runs (the tooltip says the key). `compact`: icons only.
//   compact
Row {
    id: root

    property bool compact: false

    spacing: Look.space.sm

    component ActionChip: Rectangle {
        id: chip
        property string icon: ""
        property string text: ""
        property string key: ""
        signal clicked
        height: Look.control[FilesLook.tool]
        width: text === "" || root.compact ? height : label.implicitWidth + Look.icon.sm + Look.space.xs + 2 * Look.space.md
        radius: Look.radiusFull
        color: Theme.surfaceContainerHigh
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: Theme.onSurface
            opacity: area.pressed ? Look.stateLayer.press : area.containsMouse ? Look.stateLayer.hover : 0
            Behavior on opacity {
                SmallAnim {}
            }
        }
        Row {
            anchors.centerIn: parent
            spacing: Look.space.xs
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: chip.icon
                size: Look.icon.sm
                color: Theme.onSurfaceVariant
            }
            Label {
                id: label
                anchors.verticalCenter: parent.verticalCenter
                visible: chip.text !== "" && !root.compact
                role: "label"
                text: chip.text
            }
        }
        MouseArea {
            id: area
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: chip.clicked()
            onContainsMouseChanged: {
                if (containsMouse)
                    tipTimer.restart();
                else {
                    tipTimer.stop();
                    FilesBar.hideTip(chip);
                }
            }
        }
        Timer {
            id: tipTimer
            interval: FilesLook.tipDelay
            onTriggered: FilesBar.showTip(chip, chip.text || "More", chip.key)
        }
    }

    Repeater {
        model: T.chips(Files.view?.trash ?? false)
        ActionChip {
            required property var modelData
            anchors.verticalCenter: parent.verticalCenter
            icon: modelData.icon
            text: modelData.text
            key: FilesBar.hint(modelData.run)
            onClicked: FilesBar.run(modelData.run)
        }
    }
    ActionChip {
        id: more
        anchors.verticalCenter: parent.verticalCenter
        icon: "more_horiz"
        onClicked: {
            const p = more.mapToItem(null, 0, 0);
            FilesMouse.openMenu("files", p.x, p.y);
        }
    }
}
