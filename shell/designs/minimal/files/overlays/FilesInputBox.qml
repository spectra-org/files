import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// yazi's input line (create, rename, filter, find, save as): its title and
// the field (FilesInputField). A password shows dots and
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
    keys: choices ? [["↑ ↓", "remember"], ["Enter", "ok", "<Enter>"], ["Esc", "cancel"]] : suggestions.length > 0 ? [["Tab", "complete", "<Tab>"], ["↑ ↓", "move"], ["Enter", "ok", "<Enter>"]] : (ask?.complete ?? "") !== "" ? [["Tab", "complete", "<Tab>"], ["Ctrl+V", "paste", "<C-v>"], ["Enter", "go", "<Enter>"]] : []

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
    FilesInputField {
        id: fieldBox
        anchors.top: bodyLabel.bottom
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        shown: root.shown
        cursor: root.cursor
        mode: root.mode
        anchorAt: root.anchorAt
        all: (root.rev, root.editor?.all ?? false)
        secret: root.secret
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
