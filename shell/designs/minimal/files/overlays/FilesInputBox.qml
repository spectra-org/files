import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// yazi's input line (create, rename, filter, find, save as): its title and
// the field with the caret (a bar while inserting, a block in normal mode),
// the visual selection and the vi mode. A password shows dots and
// Nautilus' remember choices; Connect to server its completions (yazi's
// cmp layer, 155). The mouse: a click puts the caret, a drag selects (vi
// visual, so d y c act on it), a click takes a choice or a completion.
//   ask: the service's ask; editor: input.js state; rev: bumped per edit;
//   items: the cmp layer's (choices or matching suggestions), itemCursor,
//   choice
FilesOverlay {
    id: root

    property var ask: null
    property var editor: null
    property int rev: 0
    property var items: []
    property int itemCursor: 0
    property int choice: 0

    readonly property string value: (rev, editor?.value ?? "")
    readonly property bool secret: ask?.secret ?? false
    // What the field shows: dots for a password.
    readonly property string shown: secret ? "•".repeat(value.length) : value
    readonly property bool choices: (ask?.choices ?? []).length > 0
    readonly property var suggestions: choices ? [] : items.slice(0, 6)
    readonly property int cursor: (rev, editor?.cursor ?? 0)
    readonly property string mode: (rev, editor?.mode ?? "insert")
    readonly property int anchorAt: (rev, editor?.anchor ?? 0)
    // The line under the title: `body`, else a hint by what is typed (the
    // shell prompt: earlier commands while empty, what %h and %s name once
    // a % is there).
    readonly property string bodyText: (ask?.body ?? "") || (value === "" ? (ask?.hint_empty ?? "") : value.indexOf("%") >= 0 ? (ask?.hint_percent ?? "") : "")

    title: ask?.title ?? ""
    icon: secret ? "key" : (ask?.suggest ?? []).length > 0 ? "add_link" : ""
    height: FilesLook.bar + (bodyLabel.visible ? Look.control.sm : 0) + Look.control.md + Look.space.md + (choices ? (root.ask?.choices ?? []).length * Look.control.sm + Look.space.sm : 0) + suggestions.length * Look.control.sm + (suggestions.length > 0 ? Look.space.sm : 0) + (keys.length > 0 ? Look.control.md - Look.space.md : 0)
    keys: choices ? [["↑ ↓", "remember"], ["Enter", "ok", "<Enter>"], ["Esc", "cancel"]] : suggestions.length > 0 ? [["Tab", "complete", "<Tab>"], ["↑ ↓", "move"], ["Enter", "ok", "<Enter>"]] : []

    TextMetrics {
        id: before
        font: field.font
        text: root.shown.slice(0, root.cursor)
    }
    TextMetrics {
        id: here
        font: field.font
        text: root.shown.slice(root.cursor, root.cursor + 1) || " "
    }
    TextMetrics {
        id: selFrom
        font: field.font
        text: root.shown.slice(0, Math.min(root.anchorAt, root.cursor))
    }
    TextMetrics {
        id: selTo
        font: field.font
        text: root.shown.slice(0, Math.max(root.anchorAt, root.cursor) + 1)
    }

    Label {
        id: bodyLabel
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: visible ? Look.control.sm : 0
        visible: root.bodyText !== ""
        verticalAlignment: Text.AlignTop
        role: "bodySmall"
        color: Theme.onSurfaceVariant
        elide: Text.ElideRight
        text: root.bodyText
    }
    Rectangle {
        id: fieldBox
        anchors.top: bodyLabel.bottom
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: Look.control.md
        radius: Look.radiusSmall
        color: Theme.surface
        border.width: Look.stroke.ring
        border.color: Theme.primary

        Item {
            anchors.fill: parent
            anchors.leftMargin: Look.space.md
            anchors.rightMargin: Look.space.md + modeLabel.width
            clip: true

            Rectangle {
                visible: root.mode === "visual"
                x: selFrom.advanceWidth
                width: selTo.advanceWidth - selFrom.advanceWidth
                anchors.verticalCenter: parent.verticalCenter
                height: field.font.pixelSize + Look.space.xs
                color: Theme.primaryContainer
            }
            Rectangle {
                x: before.advanceWidth
                anchors.verticalCenter: parent.verticalCenter
                width: root.mode === "insert" ? Look.stroke.ring : here.advanceWidth
                height: field.font.pixelSize + Look.space.xs
                color: Theme.primary
                opacity: root.mode === "insert" ? 1 : 0.5
            }
            Label {
                id: field
                anchors.verticalCenter: parent.verticalCenter
                role: "input"
                text: root.shown
            }
            // A click puts the caret there, a drag selects (FilesMouse.caret).
            FontMetrics {
                id: metrics
                font: field.font
            }
            MouseArea {
                id: fieldArea
                property int from: 0
                anchors.fill: parent
                cursorShape: Qt.IBeamCursor
                function at(x: real): int {
                    let best = 0;
                    for (let i = 1; i <= root.shown.length; i++)
                        if (Math.abs(metrics.advanceWidth(root.shown.slice(0, i)) - x) < Math.abs(metrics.advanceWidth(root.shown.slice(0, best)) - x))
                            best = i;
                    return best;
                }
                onPressed: m => {
                    from = at(m.x);
                    FilesMouse.caret(from, null);
                }
                onPositionChanged: m => FilesMouse.caret(at(m.x), from)
                onDoubleClicked: FilesMouse.caret(root.shown.length, 0)
            }
        }
        Label {
            id: modeLabel
            anchors.right: parent.right
            anchors.rightMargin: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            font.weight: Look.type.label.weight
            color: Theme.outline
            text: ({
                    insert: "INS",
                    normal: "NOR",
                    visual: "VIS",
                    replace: "REP"
                })[root.mode] ?? ""
        }
    }

    // Nautilus' three: forget, until logout, forever.
    Column {
        anchors.top: fieldBox.bottom
        anchors.topMargin: Look.space.sm
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        visible: root.choices
        Repeater {
            model: root.ask?.choices ?? []
            Rectangle {
                id: ch
                required property string modelData
                required property int index
                readonly property bool on: index === root.choice
                width: parent.width
                height: Look.control.sm
                radius: Look.radiusFull
                color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: FilesKeys.askChoice = ch.index
                }
                Row {
                    x: Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Look.space.sm
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: ch.on ? "radio_button_checked" : "radio_button_unchecked"
                        size: Look.icon.sm
                        color: Theme.primary
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "body"
                        color: ch.on ? Theme.onPrimaryContainer : Theme.onSurface
                        text: ch.modelData
                    }
                }
            }
        }
    }
    Column {
        anchors.top: fieldBox.bottom
        anchors.topMargin: Look.space.sm
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        visible: root.suggestions.length > 0
        Repeater {
            model: root.suggestions
            Rectangle {
                id: sug
                required property var modelData
                required property int index
                readonly property bool on: index === root.itemCursor
                width: parent.width
                height: Look.control.sm
                radius: Look.radiusFull
                color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        FilesKeys.cmpCursor = sug.index;
                        FilesKeys.local("cmp", "close --submit");
                    }
                }
                Row {
                    x: Look.space.sm
                    width: parent.width - 2 * Look.space.sm
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Look.space.sm
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: FilesLook.icon(sug.modelData?.kind ?? "server")
                        size: Look.icon.sm
                        color: Theme.primary
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - Look.icon.sm - note.implicitWidth - 2 * parent.spacing
                        role: "body"
                        elide: Text.ElideRight
                        color: sug.on ? Theme.onPrimaryContainer : Theme.onSurface
                        text: sug.modelData?.value ?? ""
                    }
                    Label {
                        id: note
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: Theme.outline
                        text: sug.modelData?.note ?? ""
                    }
                }
            }
        }
    }
}
