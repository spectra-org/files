import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import "../../motion"
import ".."

// The right-click menu and the toolbar's menus (FilesMouse.menu): the
// kit's menu rows (control.sm, an icon, the label; the tray and calendar
// menus' sizes) with the key that does the same at the right, a line
// between groups. The toolbar's add a section's name (`head`), a radio or
// check mark, an item not there yet (dimmed, why at the right: `off`), a
// place's icon, and a button at a row's end (`out`: eject). It fills the
// window: a click outside closes it. Keys: j k / arrows move, Enter runs,
// Esc closes; any other key closes it and works as usual.
// An item with a `tip` (Undo: the operation it undoes) shows it beside the
// card while hovered or the keys' cursor is on it.
//   items: FilesMouse.menuItems; at: {x, y, right} (the window's; right:
//   the card's right edge at x); cursor
Item {
    id: root

    property var items: []
    property var at: null
    property int cursor: -1

    readonly property int pad: Look.space.sm
    // The row the pointer is on (-1 none); its tip, else the cursor's.
    property int hover: -1
    readonly property int tipIndex: hover >= 0 ? hover : cursor
    readonly property string tipText: items[tipIndex]?.tip ?? ""
    readonly property bool tool: FilesBar.isTool(at?.kind ?? "")

    visible: at !== null && items.length > 0

    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: FilesMouse.closeMenu()
        onWheel: w => FilesMouse.closeMenu()
    }

    Surface {
        id: card
        readonly property real want: (root.at?.y ?? 0)
        readonly property real wantX: (root.at?.right ?? false) ? (root.at?.x ?? 0) - width : (root.at?.x ?? 0)
        x: Math.max(root.pad, Math.min(root.width - width - root.pad, wantX))
        y: want + height > root.height - root.pad ? Math.max(root.pad, Math.min(want - height, root.height - root.pad - height)) : want
        width: root.tool ? FilesLook.menuWidth : Look.barPopoutMinWidth + 2 * Look.space.xxl
        height: Math.min(col.implicitHeight + 2 * Look.space.xs, root.height - 2 * root.pad)
        radius: Look.radiusNormal
        floating: true
        level: "high"
        clip: true

        MouseArea {
            anchors.fill: parent
        }
        Column {
            id: col
            x: Look.space.xs
            y: Look.space.xs
            width: parent.width - 2 * Look.space.xs

            Repeater {
                id: rep
                model: root.items

                Column {
                    id: entry
                    required property var modelData
                    required property int index
                    readonly property var it: modelData
                    width: col.width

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
                        readonly property bool off: (entry.it.off ?? "") !== ""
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
                            onClicked: FilesMouse.menuRun(entry.index)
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
                                color: entry.it.danger ? Theme.error : row.off ? Theme.outline : Theme.onSurfaceVariant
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
                                    onClicked: FilesMouse.menuOut(entry.index)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // The hovered item's tip, beside the card (left of it when the window
    // ends), level with its row.
    Surface {
        id: tip
        readonly property Item tipRow: root.tipText !== "" ? rep.itemAt(root.tipIndex) : null
        readonly property real toRight: card.x + card.width + Look.space.xs
        visible: root.visible && tipRow !== null
        level: "highest"
        floating: true
        radius: Look.radiusSmall
        width: Math.min(tipLabel.implicitWidth + 2 * Look.space.sm, root.width - 2 * root.pad)
        height: Look.control.sm - Look.space.xs
        x: toRight + width <= root.width - root.pad ? toRight : Math.max(root.pad, card.x - width - Look.space.xs)
        y: tipRow ? card.y + col.y + tipRow.y + tipRow.height - Look.control.sm + (Look.control.sm - height) / 2 : 0

        Label {
            id: tipLabel
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.width - 2 * Look.space.sm)
            role: "bodySmall"
            elide: Text.ElideMiddle
            text: root.tipText
        }
    }
}
