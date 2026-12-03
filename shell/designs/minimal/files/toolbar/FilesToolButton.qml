import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// A button of the header's toolbar (156, MS1): the kit's plain icon
// button (onSurfaceVariant), filled while its menu is open, a badge, and
// after a moment's hover a tooltip with what it does and its key.
//   icon, tip, key, on, badge (0: none), primary (the Places button)
IconButton {
    id: root

    property string tip: ""
    property string key: ""
    property bool on: false
    property int badge: 0
    property bool primary: false

    size: FilesLook.tool
    kind: "plain"
    accessibleName: tip
    fill: on ? Theme.primaryContainer : "transparent"
    contentColor: on ? Theme.onPrimaryContainer : primary ? Theme.primary : Theme.onSurfaceVariant

    onHoveredChanged: {
        if (hovered && enabled)
            tipTimer.restart();
        else {
            tipTimer.stop();
            FilesBar.hideTip(root);
        }
    }
    Timer {
        id: tipTimer
        interval: FilesLook.tipDelay
        onTriggered: FilesBar.showTip(root, root.tip, root.key)
    }

    Rectangle {
        visible: root.badge > 0
        anchors.right: parent.right
        anchors.top: parent.top
        height: Look.icon.sm
        width: Math.max(height, count.implicitWidth + Look.space.sm)
        radius: Look.radiusFull
        color: Theme.primary
        Label {
            id: count
            anchors.centerIn: parent
            role: "caption"
            font.weight: Look.type.label.weight
            color: Theme.onPrimary
            text: root.badge
        }
    }
}
