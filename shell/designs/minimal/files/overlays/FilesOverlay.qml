import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// An overlay card (FM1 states): surfaceContainerHigh, a title row with an
// icon, the content, and a footer of key hints.
//   icon, iconColor, title, count (right of the title; a list search
//   replaces it), keys [[key, what, press]] (press: the key a click on
//   the hint presses, yazi notation; none: not a button). Clicks inside
//   stay inside (outside, the view closes it).
Surface {
    id: root

    property string icon: ""
    property color iconColor: Theme.primary
    property string title: ""
    property string count: ""
    property string search: ""
    property var keys: []
    default property alias body: content.data

    level: "high"
    floating: true
    radius: Look.radiusNormal

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: w => w.accepted = true
    }

    Item {
        id: head
        width: parent.width
        height: root.title === "" ? 0 : FilesLook.bar
        visible: root.title !== ""
        Row {
            anchors.left: parent.left
            anchors.leftMargin: Look.space.lg
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.sm
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                visible: root.icon !== ""
                name: root.icon
                filled: true
                color: root.iconColor
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "title"
                text: root.title
            }
        }
        Label {
            anchors.right: parent.right
            anchors.rightMargin: Look.space.lg
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.outline
            text: root.search !== "" ? root.search : root.count
        }
    }
    Item {
        id: content
        anchors.top: head.bottom
        anchors.bottom: foot.top
        width: parent.width
        clip: true
    }
    Item {
        id: foot
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.keys.length > 0 ? Look.control.md : 0
        visible: root.keys.length > 0
        Rectangle {
            width: parent.width
            height: Look.stroke.hairline
            color: Theme.outlineVariant
        }
        Row {
            anchors.left: parent.left
            anchors.leftMargin: Look.space.lg
            anchors.verticalCenter: parent.verticalCenter
            spacing: Look.space.md
            Repeater {
                model: root.keys
                // A hint with its key (a third item) is a button: a click
                // presses that key.
                Item {
                    id: hintItem
                    required property var modelData
                    readonly property string press: modelData[2] ?? ""
                    width: hintRow.implicitWidth + (press !== "" ? Look.space.sm : 0)
                    height: Look.control.sm
                    Rectangle {
                        anchors.fill: parent
                        radius: Look.radiusFull
                        color: Theme.onSurface
                        opacity: hintArea.pressed ? Look.stateLayer.press : hintArea.containsMouse ? Look.stateLayer.hover : 0
                    }
                    Row {
                        id: hintRow
                        anchors.centerIn: parent
                        spacing: Look.space.xs
                        FilesKey {
                            anchors.verticalCenter: parent.verticalCenter
                            text: hintItem.modelData[0]
                        }
                        Label {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "caption"
                            color: Theme.outline
                            text: hintItem.modelData[1]
                        }
                    }
                    MouseArea {
                        id: hintArea
                        anchors.fill: parent
                        enabled: hintItem.press !== ""
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: FilesKeys.press(hintItem.press)
                    }
                }
            }
        }
    }
}
