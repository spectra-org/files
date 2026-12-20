import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import "../../motion"
import ".."
import "../files.js" as F

// One file in a column (FM1): a pill row with the kind's icon and colour,
// the name (folders medium), the linemode at the end; the cursor in
// primaryContainer, the parent column's current folder in
// surfaceContainerHigh, selected rows in tertiaryContainer with a check;
// yazi's mark at the left edge: mauve selected, green yanked, red cut;
// a yanked or cut row also a wash of that colour and a copy / cut icon.
// Under the pointer a state layer (Look.stateLayer, pressed deeper); a
// folder a drag is over gets a primary ring.
// In Places (155): a pin (filled: in the config), a red "root" chip, and
// hidden rows dimmed with a crossed eye (listed only while `.` shows them);
// a device's eject or unmount button with `outButton`.
// A save pick's file to save (158): a "to save" chip and, off the cursor,
// a primary hairline ring (no file behind it yet).
// A search's row (`s`, `S`): its path from the searched folder, and a
// content search's matching line before the linemode.
//   row: the wire row ({n, d, k, s, ...}); cursor, current, selected,
//   yanked, cut; linemode; hot, pressed, dropping; outButton;
//   outClicked()
Item {
    id: root

    property var row: null
    property bool cursor: false
    property bool current: false
    property bool selected: false
    property bool yanked: false
    property bool cut: false
    property string linemode: "none"
    property bool hot: false
    property bool pressed: false
    property bool dropping: false
    property bool outButton: false
    // `[nextcloud] emblems` (174): badges on the icon; a place (a row of
    // Places) shows its state at the end instead.
    property string emblems: ""

    // A skipped Nextcloud folder (180, NS1): grey, "not synced" at the end.
    readonly property bool skipped: (root.row?.sec ?? "") === "" && root.row?.nc === "skipped"
    // Yanked or cut (F2, YM1): a wash of the mark's colour and its icon at
    // the end; a selection, the cursor and a save row's chip win.
    readonly property color markColor: cut ? Theme.red : Theme.green
    readonly property bool marked: yanked && !selected && !(row?.sv ?? false)

    signal outClicked

    implicitHeight: FilesLook.row
    readonly property real extras: (pin.visible ? pin.width + Look.space.sm : 0) + (saveChip.visible ? saveChip.width + Look.space.sm : 0) + (rootChip.visible ? rootChip.width + Look.space.sm : 0) + (hid.visible ? hid.width + Look.space.sm : 0) + (out.visible ? out.width + Look.space.sm : 0) + (ncTail.visible ? ncTail.width + Look.space.sm : 0) + (ncSkip.visible ? ncSkip.width + Look.space.sm : 0) + (badge.visible ? badge.width + Look.space.sm : 0)

    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        visible: root.cursor || root.current || root.selected
        color: root.cursor ? Theme.primaryContainer : root.selected ? Theme.tertiaryContainer : Theme.surfaceContainerHigh
        border.width: root.cursor && root.selected ? Look.stroke.ring : 0
        border.color: Theme.tertiary
    }
    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        visible: root.marked && !root.cursor && !root.current
        color: Qt.alpha(root.markColor, Look.stateLayer.press)
    }
    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        color: root.dropping ? Theme.primary : root.cursor ? Theme.onPrimaryContainer : root.selected ? Theme.onTertiaryContainer : Theme.onSurface
        opacity: root.pressed ? Look.stateLayer.press : root.hot || root.dropping ? Look.stateLayer.hover : 0
        Behavior on opacity {
            SmallAnim {}
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: Look.radiusFull
        visible: root.dropping || ((root.row?.sv ?? false) && !root.cursor)
        color: Qt.alpha(Theme.primary, 0)
        border.width: root.dropping ? Look.stroke.ring : Look.stroke.hairline
        border.color: Theme.primary
    }
    Rectangle {
        x: -FilesLook.cardPad + Look.stroke.ring
        anchors.verticalCenter: parent.verticalCenter
        width: FilesLook.mark
        height: Look.icon.sm
        radius: width / 2
        visible: root.selected || root.yanked
        color: root.selected ? Theme.tertiary : root.cut ? Theme.red : Theme.green
    }
    Row {
        anchors.fill: parent
        anchors.leftMargin: Look.space.sm
        anchors.rightMargin: Look.space.md
        spacing: Look.space.sm
        opacity: root.row?.hid ? 0.5 : 1

        Item {
            anchors.verticalCenter: parent.verticalCenter
            width: Look.icon.md
            height: Look.icon.md
            Icon {
                anchors.centerIn: parent
                name: FilesLook.icon(root.row?.k ?? "file")
                // Every folder in the one accent, whatever its own icon.
                color: root.skipped ? Theme.outline : FilesLook.tint(root.row?.d ? "folder" : (root.row?.k ?? "file"))
                filled: true
            }
            // A Nextcloud state's badge on the icon (174, NF1), ringed in
            // the row's own colour so it reads on any background.
            Rectangle {
                readonly property string ncState: (root.row?.sec ?? "") === "" ? FilesLook.ncBadge(root.row, root.emblems) : ""
                visible: ncState !== ""
                x: parent.width - width + Look.space.xs
                y: parent.height - height + Look.space.xs
                width: Look.space.md + 2 * Look.stroke.ring
                height: width
                radius: width / 2
                color: FilesLook.ncTint(ncState)
                border.width: Look.stroke.ring
                border.color: root.cursor ? Theme.primaryContainer : root.selected ? Theme.tertiaryContainer : root.current ? Theme.surfaceContainerHigh : Theme.surface
                Icon {
                    anchors.centerIn: parent
                    name: FilesLook.ncGlyph(parent.ncState)
                    size: Look.space.md - Look.stroke.ring
                    filled: true
                    color: Theme.surfaceContainerLowest
                }
            }
        }
        Label {
            id: name
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - Look.icon.md - parent.spacing - (check.visible ? check.width + parent.spacing : 0) - (lm.text !== "" ? lm.implicitWidth + parent.spacing : 0) - (cap.visible ? cap.width + parent.spacing : 0) - (hit.visible ? hit.width + parent.spacing : 0) - root.extras
            text: root.row?.n ?? ""
            role: root.row?.d ? "bodyStrong" : "body"
            color: root.cursor ? Theme.onPrimaryContainer : Theme.onSurface
            // A search's row is a path: its folders give way first.
            elide: (root.row?.n ?? "").indexOf("/") >= 0 ? Text.ElideMiddle : Text.ElideRight
        }
        // A content search's match: its line number and text.
        Label {
            id: hit
            anchors.verticalCenter: parent.verticalCenter
            visible: (root.row?.h ?? "") !== ""
            width: Math.min(implicitWidth, root.width * 0.45)
            role: "bodySmall"
            elide: Text.ElideRight
            color: root.cursor ? Theme.onSurfaceVariant : Theme.outline
            text: root.row?.h ?? ""
        }
        Icon {
            id: check
            anchors.verticalCenter: parent.verticalCenter
            visible: root.selected
            name: "check_circle"
            size: Look.icon.sm
            filled: true
            color: Theme.tertiary
        }
        Icon {
            id: badge
            anchors.verticalCenter: parent.verticalCenter
            visible: root.marked
            name: root.cut ? "content_cut" : "content_copy"
            size: Look.icon.sm
            color: root.markColor
        }
        Icon {
            id: pin
            anchors.verticalCenter: parent.verticalCenter
            visible: root.row?.pin ?? false
            name: "push_pin"
            size: Look.icon.sm
            filled: root.row?.lock ?? false
            color: root.cursor ? Theme.onPrimaryContainer : Theme.primary
        }
        Rectangle {
            id: saveChip
            anchors.verticalCenter: parent.verticalCenter
            visible: root.row?.sv ?? false
            height: Look.icon.sm
            width: saveLabel.implicitWidth + 2 * Look.space.sm
            radius: Look.radiusFull
            color: root.cursor ? Theme.primary : Theme.primaryContainer
            Label {
                id: saveLabel
                anchors.centerIn: parent
                role: "caption"
                text: root.yanked && root.cut ? "to save · cut" : "to save"
                color: root.cursor ? Theme.onPrimary : Theme.onPrimaryContainer
            }
        }
        Rectangle {
            id: rootChip
            anchors.verticalCenter: parent.verticalCenter
            visible: root.row?.root ?? false
            height: Look.icon.sm
            width: rootLabel.implicitWidth + 2 * Look.space.sm
            radius: Look.radiusFull
            color: Theme.errorContainer
            Label {
                id: rootLabel
                anchors.centerIn: parent
                role: "caption"
                text: "root"
                color: Theme.onErrorContainer
            }
        }
        Icon {
            id: hid
            anchors.verticalCenter: parent.verticalCenter
            visible: root.row?.hid ?? false
            name: "visibility_off"
            size: Look.icon.sm
            color: Theme.outline
        }
        IconButton {
            id: out
            anchors.verticalCenter: parent.verticalCenter
            visible: root.outButton && (root.row?.out ?? "") !== ""
            size: "sm"
            kind: "plain"
            width: Look.icon.md + Look.space.sm
            height: width
            iconSize: Look.icon.sm
            icon: root.row?.out === "eject" ? "eject" : "link_off"
            accessibleName: root.row?.out ?? ""
            contentColor: root.cursor ? Theme.onPrimaryContainer : Theme.onSurfaceVariant
            onClicked: root.outClicked()
        }
        // A skipped Nextcloud folder's copy here (180, NS1): "not synced".
        Row {
            id: ncSkip
            anchors.verticalCenter: parent.verticalCenter
            visible: root.skipped
            spacing: Look.space.xs
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "cloud_off"
                size: Look.icon.sm
                color: skipLabel.color
            }
            Label {
                id: skipLabel
                anchors.verticalCenter: parent.verticalCenter
                role: "caption"
                text: "not synced"
                color: root.cursor ? Theme.onPrimaryContainer : Theme.outline
            }
        }
        // A synced Nextcloud folder in Places (NP1), under NEXTCLOUD or a
        // place that is one (~/Documents): its state at the end.
        Icon {
            id: ncTail
            anchors.verticalCenter: parent.verticalCenter
            visible: (root.row?.sec ?? "") !== "" && (root.row?.nc ?? "") !== ""
            name: FilesLook.ncGlyph(root.row?.nc ?? "")
            size: Look.icon.sm
            color: root.cursor ? Theme.onPrimaryContainer : FilesLook.ncTint(root.row?.nc ?? "")
        }
        // A device's capacity in Places.
        Rectangle {
            id: cap
            anchors.verticalCenter: parent.verticalCenter
            visible: root.row?.u !== undefined && root.row?.u !== null
            width: Look.space.xxl * 2
            height: Look.space.xs
            radius: height / 2
            color: root.cursor ? Qt.alpha(Theme.onPrimaryContainer, 0.2) : Theme.surfaceContainerHighest
            Rectangle {
                width: parent.width * Math.min(1, root.row?.u ?? 0)
                height: parent.height
                radius: parent.radius
                color: (root.row?.u ?? 0) > 0.9 ? Theme.error : Theme.primary
            }
        }
        Label {
            id: lm
            anchors.verticalCenter: parent.verticalCenter
            role: "caption"
            tabular: true
            text: root.row?.sub ? root.row.sub : F.linemode(root.row, root.linemode)
            color: root.cursor ? Theme.onSurfaceVariant : Theme.outline
        }
    }
}
