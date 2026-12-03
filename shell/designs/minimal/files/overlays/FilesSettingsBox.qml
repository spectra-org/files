import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."

// The settings page (156, ⋯ → Settings): every setting's value and where
// it comes from (the file, or the default). Read only: Files is set in
// the config (a Nix-made file is not even writable), so this says where
// to change it and never opens an editor on it. Moves as help (j k, /,
// Esc closes).
//   page (the service's `settings`), cursor
FilesOverlay {
    id: root

    property var page: null
    property int cursor: 0

    readonly property var rows: page?.rows ?? []
    readonly property string where: {
        const p = page;
        if (!p || p.kind === "none")
            return "No config file: every setting is its default. Set them in files.toml beside Spectra's config.toml, or in its [files] table.";
        const file = p.file + (p.kind === "config.toml" ? " [files]" : "");
        if (p.nix)
            return "From " + file + ", made by Nix: change programs.spectra.files.settings in your Nix config.";
        return "From " + file + (p.writable ? ": edit it there, Files reads it again by itself." : " (read only).");
    }

    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)

    icon: "settings"
    title: "Settings"
    count: rows.filter(r => r.set).length + " set · " + rows.length
    keys: [["k j", "move"], ["/", "search", "/"], ["Esc", "close", "<Esc>"]]

    Label {
        id: note
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: implicitHeight + Look.space.sm
        role: "bodySmall"
        wrapMode: Text.WordWrap
        color: root.page?.nix ? Theme.tertiary : Theme.onSurfaceVariant
        text: root.where
    }
    StyledListView {
        id: list
        x: Look.space.sm
        anchors.top: note.bottom
        anchors.bottom: parent.bottom
        width: parent.width - 2 * Look.space.sm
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
            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                spacing: Look.space.sm
                Text {
                    width: (parent.width - Look.space.xxl * 2) * 0.45
                    text: line.modelData.key
                    font.family: FilesLook.mono
                    font.pixelSize: Look.type.label.size
                    font.weight: line.modelData.set ? Font.DemiBold : Font.Normal
                    color: line.modelData.set ? Theme.primary : Theme.onSurfaceVariant
                    elide: Text.ElideRight
                }
                Text {
                    width: (parent.width - Look.space.xxl * 2) * 0.55 - 2 * parent.spacing
                    text: line.modelData.value
                    font.family: FilesLook.mono
                    font.pixelSize: Look.type.label.size
                    color: line.modelData.set ? Theme.onSurface : Theme.outline
                    elide: Text.ElideRight
                }
                Label {
                    width: Look.space.xxl * 2
                    horizontalAlignment: Text.AlignRight
                    role: "caption"
                    color: line.modelData.set ? Theme.primary : Theme.outline
                    text: line.modelData.set ? "file" : "default"
                }
            }
            MouseArea {
                anchors.fill: parent
                onClicked: FilesKeys.helpCursor = line.index
            }
        }
    }
}
