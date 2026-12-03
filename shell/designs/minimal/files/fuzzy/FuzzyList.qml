import QtQuick
import "../../../../core"
import "../../../../modules/files/fuzzy.js" as Z
import "../.."
import "../../blocks"

// A fuzzy list, fzf's look in the minimal design: the typed query (a caret
// at its end, a placeholder while empty) over the best matches, their
// matched characters in the primary colour and bold. A view of a
// FuzzyModel only (keys stay with whoever owns the model), so any list can
// use it; a click moves the cursor, a double click chooses.
//   model (FuzzyModel), placeholder, iconOf(text) -> Material Symbols
//   name, tintOf(text) -> color; shown (rows that fit); chosen(index)
Item {
    id: root

    property var model: null
    property string placeholder: ""
    property var iconOf: text => "draft"
    property var tintOf: text => Theme.onSurfaceVariant

    readonly property int rev: model?.rev ?? 0
    readonly property int cursor: model?.cursor ?? 0
    readonly property int shown: Math.max(1, Math.floor(list.height / Look.control.sm))
    signal chosen(int index)

    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)
    onShownChanged: {
        if (root.model)
            root.model.page = shown;
    }

    Rectangle {
        id: field
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: Look.control.md
        radius: Look.radiusSmall
        color: Theme.surface
        border.width: Look.stroke.ring
        border.color: Theme.primary
        Row {
            anchors.left: parent.left
            anchors.leftMargin: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            spacing: 0
            Label {
                id: query
                anchors.verticalCenter: parent.verticalCenter
                role: "input"
                text: root.model?.query ?? ""
            }
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: Look.stroke.ring
                height: query.font.pixelSize + Look.space.xs
                color: Theme.primary
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                leftPadding: Look.space.xs
                visible: (root.model?.query ?? "") === ""
                role: "input"
                color: Theme.outline
                text: root.placeholder
            }
        }
    }

    StyledListView {
        id: list
        anchors.top: field.bottom
        anchors.topMargin: Look.space.sm
        anchors.bottom: parent.bottom
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        clip: true
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: (root.rev, root.model?.top.length ?? 0)
        delegate: Rectangle {
            id: line
            required property int index
            readonly property var item: (root.rev, root.model?.at(index) ?? null)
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
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: root.iconOf(line.item?.text ?? "")
                    color: root.tintOf(line.item?.text ?? "")
                    filled: true
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - Look.icon.md - parent.spacing
                    role: "body"
                    elide: Text.ElideMiddle
                    textFormat: Text.StyledText
                    color: line.on ? Theme.onPrimaryContainer : Theme.onSurface
                    text: Z.marked(line.item?.text ?? "", line.item?.pos ?? [], "<b><font color=\"" + Theme.primary + "\">", "</font></b>")
                }
            }
            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    if (root.model)
                        root.model.cursor = line.index;
                }
                onDoubleClicked: root.chosen(line.index)
            }
        }
    }
}
