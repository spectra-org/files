import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import "../../motion"
import ".."

// The rows of one menu card (FilesMenu: the menu and its submenu): the
// kit's menu rows (control.sm, an icon, the label) with the key at the
// right, a line between groups, a section's name (`head`), a radio or
// check mark, an item not there yet (dimmed, why at the right: `off`), a
// place's icon, a submenu's chevron (`sub`) and a button at a row's end
// (`out`).
//   items, cursor; hovered(i) (-1: left), clicked(i), outClicked(i);
//   rowAt(i): the row's item (for the tip and the submenu's place)
Column {
    id: root

    property var items: []
    property int cursor: -1
    property int hover: -1

    signal clicked(int i)
    signal outClicked(int i)

    function rowAt(i: int): Item {
        return rep.itemAt(i);
    }

    Repeater {
        id: rep
        model: root.items

        Column {
            id: entry
            required property var modelData
            required property int index
            readonly property var it: modelData
            width: root.width

            Rectangle {
                visible: entry.it.gap && entry.index > 0
                x: Look.space.md
                width: parent.width - 2 * Look.space.md
                height: visible ? Look.space.sm + Look.stroke.hairline : 0
                color: Qt.alpha(Theme.outlineVariant, 0)
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    height: Look.stroke.hairline
                    color: Theme.outlineVariant
                }
            }
            // A section's name.
            Label {
                visible: entry.it.head === true
                x: Look.space.md
                height: visible ? Look.space.xl : 0
                verticalAlignment: Text.AlignVCenter
                role: "caption"
                font.weight: Look.type.label.weight
                color: Theme.outline
                text: entry.it.text
            }
            Item {
                id: row
                readonly property bool off: (entry.it.off ?? "") !== "" || entry.it.disabled === true
                readonly property bool lit: !off && (area.containsMouse || root.cursor === entry.index)
                readonly property color fg: entry.it.danger ? Theme.error : off ? Theme.outline : Theme.onSurface
                readonly property string glyph: entry.it.place ? FilesLook.icon(entry.it.place) : entry.it.icon
                visible: entry.it.head !== true
                width: parent.width
                height: visible ? Look.control.sm : 0

                Rectangle {
                    anchors.fill: parent
                    radius: Look.menuRowRadius
                    color: row.fg
                    opacity: area.pressed ? Look.stateLayer.press : row.lit ? Look.stateLayer.hover : 0
                    Behavior on opacity {
                        SmallAnim {}
                    }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: row.off ? Qt.ArrowCursor : Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse)
                            root.hover = entry.index;
                        else if (root.hover === entry.index)
                            root.hover = -1;
                    }
                    onClicked: root.clicked(entry.index)
                }
                Row {
                    x: Look.space.md
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 2 * Look.space.md
                    spacing: Look.menuGap
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: row.glyph
                        visible: row.glyph !== ""
                        size: Look.menuIconSize
                        color: entry.it.danger ? Theme.error : row.off ? Theme.outline : entry.it.nc ? FilesLook.ncTint(entry.it.nc) : Theme.onSurfaceVariant
                    }
                    Item {
                        visible: row.glyph === ""
                        width: Look.menuIconSize
                        height: 1
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - Look.menuIconSize - parent.spacing - (tail.width > 0 ? tail.width + parent.spacing : 0)
                        role: "body"
                        color: row.fg
                        elide: Text.ElideRight
                        text: entry.it.text
                    }
                    Row {
                        id: tail
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Look.space.xs
                        Label {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: row.off
                            role: "caption"
                            color: Theme.outline
                            text: entry.it.off ?? ""
                        }
                        FilesKey {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: !row.off && (entry.it.hint ?? "") !== ""
                            text: entry.it.hint ?? ""
                            tint: Theme.onSurfaceVariant
                        }
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: (entry.it.mark ?? "") !== "" && entry.it.on === true
                            name: entry.it.mark === "radio" ? "radio_button_checked" : "check"
                            size: Look.icon.sm
                            color: Theme.primary
                        }
                        // A synced Nextcloud folder's state (Places, 174).
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: (entry.it.sync ?? "") !== ""
                            name: FilesLook.ncGlyph(entry.it.sync ?? "")
                            size: Look.icon.sm
                            color: FilesLook.ncTint(entry.it.sync ?? "")
                        }
                        // A submenu's chevron.
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: entry.it.sub !== undefined
                            name: "chevron_right"
                            size: Look.icon.sm
                            color: Theme.onSurfaceVariant
                        }
                        // The button at the row's end (eject, close a tab).
                        IconButton {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: entry.it.out !== undefined
                            size: "sm"
                            kind: "plain"
                            width: Look.icon.lg
                            height: Look.icon.lg
                            icon: entry.it.out?.icon ?? ""
                            iconSize: Look.icon.sm
                            contentColor: Theme.primary
                            accessibleName: entry.it.out?.text ?? ""
                            onClicked: root.outClicked(entry.index)
                        }
                    }
                }
            }
        }
    }
}
