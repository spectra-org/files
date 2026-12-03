import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../files.js" as F
import "../../../../modules/files"

// The status line (yazi's fields, FM1): the mode as a pill (NOR, SEL,
// UNS), the hovered file's size and name (a link with its target), the
// selected / yanked / cut / task counts as pills (a click drops the
// selection or the yank, shows the tasks); at the right the
// permissions (type and rwx coloured), Top / Bot / %, position / count.
// A folder opened as root (155) gets a red ROOT pill beside the mode (a
// click: Places).
//   mode, row, showSymlink, selected, yanked, cut, tasks, scroll, cursor,
//   count, admin, search (the view's: a pill with its pattern, a click
//   leaves it)
Item {
    id: root

    property string mode: "normal"
    property var row: null
    property bool showSymlink: true
    property int selected: 0
    property int yanked: 0
    property bool cut: false
    property int tasks: 0
    property string scroll: "Top"
    property int cursor: 0
    property int count: 0
    property bool admin: false
    property var search: null

    // Where the left part ends and the right one starts (the toolbar's
    // action chips go between).
    readonly property real leftEnd: left.x + left.width
    readonly property real rightStart: right.x

    implicitHeight: FilesLook.bar

    // A count as a pill; a click acts on it (`closes`: it drops what it
    // counts, a cross on hover says so).
    component Pill: Rectangle {
        id: pill
        property string icon: ""
        property color tint: Theme.primary
        property string text: ""
        property bool closes: false
        signal clicked
        height: FilesLook.pill
        width: pr.implicitWidth + 2 * Look.space.sm
        radius: Look.radiusFull
        color: Theme.surfaceContainerHigh
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: Theme.onSurface
            opacity: pillArea.pressed ? Look.stateLayer.press : pillArea.containsMouse ? Look.stateLayer.hover : 0
        }
        Row {
            id: pr
            anchors.centerIn: parent
            spacing: Look.space.xs
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: pill.closes && pillArea.containsMouse ? "close" : pill.icon
                size: Look.icon.sm - 2
                filled: true
                color: pill.tint
            }
            Label {
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                font.weight: Look.type.label.weight
                text: pill.text
            }
        }
        MouseArea {
            id: pillArea
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: pill.clicked()
        }
    }

    Row {
        id: left
        anchors.left: parent.left
        anchors.leftMargin: FilesLook.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            height: FilesLook.pill
            width: modeText.implicitWidth + 2 * Look.space.md
            radius: Look.radiusFull
            color: root.mode === "select" ? Theme.tertiary : root.mode === "unset" ? Theme.error : Theme.primary
            Label {
                id: modeText
                anchors.centerIn: parent
                role: "caption"
                font.weight: Look.type.label.weight
                font.letterSpacing: 0.6
                color: root.mode === "select" ? Theme.onTertiary : root.mode === "unset" ? Theme.onError : Theme.onPrimary
                text: root.mode === "select" ? "SEL" : root.mode === "unset" ? "UNS" : "NOR"
            }
        }
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.admin
            height: FilesLook.pill
            width: rootText.implicitWidth + 2 * Look.space.md
            radius: Look.radiusFull
            color: Theme.error
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: FilesMouse.run(["places"])
            }
            Label {
                id: rootText
                anchors.centerIn: parent
                role: "caption"
                font.weight: Look.type.label.weight
                font.letterSpacing: 0.6
                color: Theme.onError
                text: "ROOT"
            }
        }
        // A search (`s`, `S`): what it looks for; a click goes back to the
        // folder (Esc, Ctrl+s).
        Pill {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.search !== null
            icon: root.search?.via === "rg" ? "manage_search" : "travel_explore"
            tint: Theme.secondary
            text: (root.search?.via === "rg" ? "contents: " : "names: ") + (root.search?.subject ?? "") + (root.search?.running ? " …" : "")
            closes: true
            onClicked: FilesMouse.run(["escape --search"])
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: root.row && !root.row.d ? F.size(root.row.s) : ""
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            text: (root.row?.n ?? "") + (root.showSymlink && root.row?.t ? " → " + root.row.t : "")
        }
        Pill {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.selected > 0
            icon: "check_circle"
            tint: Theme.tertiary
            text: root.selected + " selected"
            closes: true
            onClicked: FilesMouse.clearSelection()
        }
        Pill {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.yanked > 0
            icon: root.cut ? "content_cut" : "content_copy"
            tint: root.cut ? Theme.red : Theme.green
            text: root.yanked + (root.cut ? " cut" : " yanked")
            closes: true
            onClicked: FilesMouse.run(["unyank"])
        }
        Pill {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.tasks > 0
            icon: "progress_activity"
            text: root.tasks + (root.tasks === 1 ? " task" : " tasks")
            onClicked: FilesMouse.tasks()
        }
    }

    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: FilesLook.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm

        Row {
            anchors.verticalCenter: parent.verticalCenter
            Repeater {
                model: root.row && !root.row.sec ? F.perms(root.row.p ?? 0).split("") : []
                Text {
                    required property string modelData
                    required property int index
                    text: modelData
                    font.family: FilesLook.mono
                    font.pixelSize: FilesLook.monoSize
                    color: index === 0 ? Theme.primary : modelData === "r" ? Theme.yellow : modelData === "w" ? Theme.red : modelData === "x" ? Theme.green : Theme.outline
                }
            }
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            visible: text !== ""
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: F.who(root.row)
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            color: Theme.onSurfaceVariant
            text: root.scroll
        }
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            tabular: true
            color: Theme.onSurfaceVariant
            text: root.count > 0 ? (root.cursor + 1) + "/" + root.count : "0/0"
        }
    }
}
