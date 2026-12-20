import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// A confirm's button (F1, CF1): a pill with its label and the key that
// answers it; a click presses that key, so the mouse and the keys run the
// same answer. The default one wears the focus ring without taking the
// keyboard (the window's keys stay yazi's).
//   text, key (yazi notation, also the key cap), kind: "tonal" |
//   "filled" | "danger"; isDefault
ButtonBase {
    id: root

    property string text: ""
    property string key: ""
    property string kind: "tonal"
    property bool isDefault: false

    fill: kind === "danger" ? Theme.error : kind === "filled" ? Theme.primary : Theme.secondaryContainer
    contentColor: kind === "danger" ? Theme.onError : kind === "filled" ? Theme.onPrimary : Theme.onSecondaryContainer
    implicitWidth: row.implicitWidth + 2 * Look.space.lg
    implicitHeight: Look.control.md
    activeFocusOnTab: false
    Accessible.name: text
    onClicked: FilesKeys.press(key)

    Rectangle {
        anchors.fill: parent
        anchors.margins: -Look.stroke.ringGap
        radius: Look.radiusFull
        visible: root.isDefault
        color: "transparent"
        border.width: Look.stroke.ring
        border.color: root.kind === "danger" ? Theme.error : Theme.primary
    }
    Row {
        id: row
        anchors.centerIn: parent
        spacing: Look.space.sm
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodyStrong"
            text: root.text
            color: root.contentColor
        }
        FilesKey {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.key !== ""
            text: root.key
            tint: root.contentColor
            color: Qt.alpha(root.contentColor, Look.stateLayer.press)
        }
    }
}
