import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/keys.js" as K
import "../.."
import "../../blocks"
import ".."

// Help (`~`, F1): every binding of a layer from the live table (so your
// own keys show), its description and the command it runs; what does not
// work yet says why. Enter (or a click on a row) runs the one under the
// cursor; the wheel scrolls.
//   keysLayer, rows (bindings), cursor; shown (rows that fit)
FilesOverlay {
    id: root

    property string keysLayer: "mgr"
    property var rows: []
    property int cursor: 0

    readonly property int shown: Math.max(1, Math.floor((height - FilesLook.bar - Look.control.md - Look.space.sm) / Look.control.sm))
    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)

    readonly property var names: ({
            mgr: "manager",
            tasks: "tasks",
            spot: "spot",
            pick: "pick",
            input: "input",
            confirm: "confirm",
            cmp: "completion",
            help: "help"
        })

    icon: "keyboard"
    title: "Keys · " + (names[keysLayer] ?? keysLayer)
    count: rows.length + " bindings"
    keys: [["k j", "move"], ["/", "search", "/"], ["Enter", "run", "<Enter>"], ["Esc", "close", "<Esc>"]]

    StyledListView {
        id: list
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        height: parent.height
        clip: true
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.rows
        delegate: Rectangle {
            id: line
            required property var modelData
            required property int index
            readonly property bool on: index === root.cursor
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
            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                spacing: Look.space.sm
                Text {
                    width: Look.space.xxl * 3
                    text: K.show(line.modelData.on)
                    font.family: FilesLook.mono
                    font.pixelSize: Look.type.label.size
                    font.weight: Font.DemiBold
                    color: line.modelData.unsupported ? Theme.outline : Theme.primary
                    elide: Text.ElideRight
                }
                Label {
                    width: (parent.width - Look.space.xxl * 3) * 0.55
                    role: "bodySmall"
                    elide: Text.ElideRight
                    color: line.modelData.unsupported ? Theme.outline : line.on ? Theme.onSurface : Theme.onSurfaceVariant
                    text: line.modelData.desc + (line.modelData.unsupported ? " · not yet" : "")
                }
                Text {
                    width: (parent.width - Look.space.xxl * 3) * 0.45 - 2 * parent.spacing
                    text: line.modelData.unsupported ?? line.modelData.run.join("; ")
                    font.family: FilesLook.mono
                    font.pixelSize: Look.type.caption.size
                    color: Theme.outline
                    elide: Text.ElideRight
                }
            }
            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    FilesKeys.helpCursor = line.index;
                    FilesKeys.local("help", "close --submit");
                }
            }
        }
    }
}
