import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."

// The foot of a picker window (the FileChooser portal, FM4's footer):
// what the app asked for, its file type filter (F for the next), the
// app's own options (the portal's choices: a click moves one on, C lists
// them) and the buttons; Enter on a file chooses, Ctrl+Enter chooses the selection or
// this folder (save: the name), q / Esc cancel.
//   pick: the view's pick; run(cmds)
Item {
    id: root

    property var pick: null
    signal run(var cmds)

    readonly property bool save: pick?.kind !== "open"
    readonly property string what: {
        if (!pick)
            return "";
        if (pick.kind === "save")
            return "Save “" + pick.name + "”";
        if (pick.kind === "save_files")
            return "Choose a folder to save in";
        if (pick.directory)
            return pick.multiple ? "Choose folders" : "Choose a folder";
        return pick.multiple ? "Choose files" : "Choose a file";
    }

    implicitHeight: Look.control.lg + Look.space.sm

    Row {
        anchors.left: parent.left
        anchors.leftMargin: FilesLook.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.md
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "label"
            text: (root.pick?.title || root.pick?.app_id || "An app") + " · " + root.what
        }
        Chip {
            anchors.verticalCenter: parent.verticalCenter
            visible: (root.pick?.filters ?? []).length > 0
            icon: "filter_alt"
            text: (root.pick?.filters ?? [])[root.pick?.filter ?? 0] ?? ""
            MouseArea {
                anchors.fill: parent
                onClicked: root.run(["pick_filter"])
            }
        }
        Repeater {
            model: root.pick?.choices ?? []
            Chip {
                required property var modelData
                readonly property bool box: (modelData.options ?? []).length === 0
                readonly property bool checked: box && modelData.value === "true"
                anchors.verticalCenter: parent.verticalCenter
                kind: "tonal"
                icon: box ? (checked ? "check_box" : "check_box_outline_blank") : "tune"
                text: box ? modelData.label : modelData.label + ": " + ((modelData.options ?? []).find(o => o[0] === modelData.value)?.[1] ?? modelData.value)
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.run(["pick_choice " + JSON.stringify(parent.modelData.id)])
                }
            }
        }
    }
    Row {
        anchors.right: parent.right
        anchors.rightMargin: FilesLook.pad
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.sm
        Button {
            text: "Cancel"
            kind: "tonal"
            size: "sm"
            onClicked: root.run(["quit"])
        }
        Button {
            text: root.pick?.accept || (root.save ? "Save" : "Open")
            size: "sm"
            onClicked: root.run(["pick_accept"])
        }
    }
}
