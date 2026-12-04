import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."

// The foot of a picker window (the FileChooser portal, 153, 158): what the
// app asked for; a save says where its file lands ("saves x.png in
// ~/Pictures", cut: `p` puts it here); an open shows its file type filter
// (F for the next) and counts the selection on its button ("Open 3"); a
// folder pick says "Select". The app's own options (the portal's
// choices: a click moves one on, C lists them), Cancel and the button.
// Nothing here needs the mouse: Enter or Ctrl+Enter do what the button
// does, q or Esc cancel.
//   pick: the view's pick; selected: how many are selected; home; run(cmds)
Item {
    id: root

    property var pick: null
    property int selected: 0
    property string home: ""
    signal run(var cmds)

    readonly property bool save: pick !== null && pick.kind !== "open"
    readonly property string where: {
        const d = pick?.save_dir ?? "";
        return home !== "" && (d === home || d.startsWith(home + "/")) ? "~" + d.slice(home.length) : d;
    }
    readonly property string app: pick?.title || pick?.app_id || "An app"
    readonly property string what: {
        if (!pick)
            return "";
        if (save) {
            const s = pick.saving ?? [];
            const names = s.length === 1 ? s[0] : s.length + " files";
            return "saves <b>" + esc(names) + "</b> in <b>" + esc(where) + "</b>" + (pick.save_cut ? " · cut: <b>p</b> puts it where you are" : "");
        }
        if (pick.directory)
            return pick.multiple ? "Choose folders" : "Choose a folder";
        return pick.multiple ? "Choose files" : "Choose a file";
    }
    readonly property string accept: {
        if (save)
            return pick?.accept || "Save";
        if (pick?.directory && (pick?.accept === "" || pick?.accept === "Open"))
            return "Select";
        return pick?.accept || "Open";
    }

    function esc(s: string): string {
        return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    }

    implicitHeight: Look.control.lg + Look.space.sm

    Row {
        id: left
        anchors.left: parent.left
        anchors.leftMargin: FilesLook.pad
        anchors.right: buttons.left
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.md
        clip: true
        Label {
            id: label
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, left.width - (chip.visible ? chip.width + left.spacing : 0))
            role: "label"
            textFormat: Text.StyledText
            elide: Text.ElideMiddle
            text: root.app + " · " + root.what
        }
        Chip {
            id: chip
            anchors.verticalCenter: parent.verticalCenter
            // A save's type follows its name (158): no filter there.
            visible: !root.save && (root.pick?.filters ?? []).length > 0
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
        id: buttons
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
            // The selection's count when it opens several (158).
            text: root.accept + (!root.save && root.selected > 1 ? " " + root.selected : "")
            size: "sm"
            onClicked: root.run(["pick_accept"])
        }
    }
}
