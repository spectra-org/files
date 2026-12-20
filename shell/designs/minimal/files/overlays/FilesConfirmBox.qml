import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// yazi's confirm (trash, delete, save over, every yes/no the service asks)
// and pick ("Open with:").
// A confirm (F1: CF1's card and buttons, CF2's list): the question, a
// line under it, the files that go in an inset well, then Cancel and the
// action (named by the service's `accept`; error colour when `danger`),
// the action ringed as the default. `y` / Enter yes, `n` / Esc no; a
// button presses its key.
// A pick: the options (the cursor on one) and a footer of key hints; a
// click on an option picks it, the wheel scrolls a long list.
//   ask: the service's ask; cursor
FilesOverlay {
    id: root

    property var ask: null
    property int cursor: 0

    readonly property bool pick: ask?.kind === "pick"
    readonly property var lines: pick ? (ask?.options ?? []) : (ask?.lines ?? [])
    readonly property int maxLines: 8
    readonly property int shownLines: Math.min(lines.length, maxLines)
    // The well's files get an icon; other confirms list plain lines.
    readonly property bool fileLines: !pick && ["", "save_as", "delete_forever"].includes(ask?.icon ?? "")
    onCursorChanged: list.positionViewAtIndex(cursor, pick ? ListView.Contain : ListView.Beginning)

    icon: ask?.icon ? ask.icon : pick ? "open_in_new" : ask?.danger ? "delete_forever" : "delete"
    iconColor: ask?.danger ? Theme.error : Theme.primary
    title: ask?.title ?? ""
    keys: pick ? [["j k", "move"], ["Enter", ask?.icon === "smartphone" ? "send" : "open", "<Enter>"], ["Esc", "cancel", "<Esc>"]] : []
    height: FilesLook.bar + bodyLabel.height + (pick ? shownLines * Look.control.sm + Look.space.sm + Look.control.md : (well.visible ? well.height + Look.space.sm : 0) + buttons.height + Look.space.md + Look.space.lg)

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
    // A confirm's lines sit in a well (CF2); a pick's options as before.
    Rectangle {
        id: well
        anchors.top: bodyLabel.bottom
        anchors.topMargin: root.pick ? 0 : (bodyLabel.visible ? Look.space.xs : 0)
        x: root.pick ? Look.space.sm : Look.space.lg
        width: parent.width - 2 * x
        height: root.shownLines * Look.control.sm + (root.pick ? 0 : 2 * Look.space.xs)
        visible: root.lines.length > 0
        radius: Look.radiusSmall
        color: root.pick ? Qt.alpha(Theme.surfaceContainer, 0) : Theme.surfaceContainer

        StyledListView {
            id: list
            anchors.fill: parent
            anchors.topMargin: root.pick ? 0 : Look.space.xs
            anchors.bottomMargin: root.pick ? 0 : Look.space.xs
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
                Row {
                    anchors.verticalCenter: parent.verticalCenter
                    x: root.pick ? Look.space.sm : Look.space.md
                    width: parent.width - x - Look.space.sm
                    spacing: Look.space.sm
                    Icon {
                        id: lineIcon
                        anchors.verticalCenter: parent.verticalCenter
                        visible: root.fileLines
                        name: line.modelData.endsWith("/") ? "folder" : "draft"
                        size: Look.icon.sm
                        color: Theme.outline
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - (lineIcon.visible ? lineIcon.width + parent.spacing : 0)
                        role: "body"
                        color: root.pick ? Theme.onSurface : Theme.onSurfaceVariant
                        elide: Text.ElideMiddle
                        text: line.modelData
                    }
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
    Row {
        id: buttons
        visible: !root.pick
        anchors.right: parent.right
        anchors.rightMargin: Look.space.lg
        y: (well.visible ? well.y + well.height + Look.space.sm : bodyLabel.y + bodyLabel.height) + Look.space.md
        height: Look.control.md
        spacing: Look.space.sm
        FilesAskButton {
            text: root.ask?.cancel || "Cancel"
            key: "n"
        }
        FilesAskButton {
            text: root.ask?.accept || "Yes"
            key: "y"
            kind: root.ask?.danger ? "danger" : "filled"
            isDefault: true
        }
    }
}
