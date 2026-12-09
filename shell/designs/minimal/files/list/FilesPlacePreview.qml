import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import "../overlays"
import ".."
import "../files.js" as F

// The preview of a row of Places (155, PL3, in FM1's card): the place's
// icon tile, name and kind; a device's capacity bar; its facts (file
// system, device, mount point, location); the keys that apply; and what is
// at its top level when it has a folder now.
//   place: the service's place; rows: its folder's first rows (or null);
//   (a screen share hides nothing here: names and capacity only)
Rectangle {
    id: root

    property var place: null
    property var rows: null

    readonly property var p: place ?? ({})
    readonly property bool device: (p.section ?? "") !== "places" && (p.kind ?? "") !== "connect"
    readonly property var keys: {
        const k = [];
        if (p.kind === "connect")
            return [["l", "connect"]];
        if (p.mounted || p.path)
            k.push(["l", "open"]);
        else if (p.encrypted)
            k.push(["l", "unlock and open"]);
        else if (p.can_mount || p.uri)
            k.push(["l", p.section === "network" ? "connect" : "mount and open"], ["M", p.section === "network" ? "connect" : "mount"]);
        if (p.can_unmount)
            k.push(["U", p.section === "network" ? "disconnect" : "unmount"]);
        if (p.can_eject)
            k.push(["E", "eject"]);
        if (p.uri && !p.root && (p.uri.startsWith("sftp:") || p.uri.startsWith("ssh:")))
            k.push(["g r", "as root"]);
        if (p.uri && !p.locked)
            k.push(["b", p.pinned ? "unpin" : "pin"]);
        if (p.kind === "recent")
            k.push(["x", "forget"]);
        if (!p.locked && p.kind !== "home")
            k.push(["d", p.hidden ? "show again" : "hide"]);
        return k;
    }

    radius: FilesLook.cardRadius
    color: Theme.surface
    clip: true

    Column {
        id: body
        x: Look.space.lg
        y: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        spacing: Look.space.lg

        Row {
            spacing: Look.space.md
            Rectangle {
                width: Look.control.lg
                height: Look.control.lg
                radius: Look.radiusNormal
                color: Theme.surfaceContainerHigh
                Icon {
                    anchors.centerIn: parent
                    name: FilesLook.icon(root.p.kind ?? "folder")
                    size: Look.icon.lg
                    filled: true
                    color: Theme.primary
                }
            }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: body.width - Look.control.lg - Look.space.md
                Label {
                    width: parent.width
                    role: "title"
                    elide: Text.ElideRight
                    text: root.p.name ?? ""
                }
                Label {
                    width: parent.width
                    role: "bodySmall"
                    color: Theme.onSurfaceVariant
                    elide: Text.ElideRight
                    text: [root.p.detail ?? "", root.p.encrypted ? "encrypted, locked" : ""].filter(x => x !== "").join(" · ")
                }
            }
        }

        Column {
            visible: (root.p.size ?? 0) > 0
            width: body.width
            spacing: Look.space.sm
            Item {
                width: parent.width
                height: used.implicitHeight
                Label {
                    id: used
                    role: "bodySmall"
                    color: Theme.onSurfaceVariant
                    text: F.size((root.p.size ?? 0) - (root.p.free ?? 0)) + " used"
                }
                Label {
                    anchors.right: parent.right
                    role: "bodySmall"
                    color: Theme.onSurfaceVariant
                    text: F.size(root.p.free ?? 0) + " free of " + F.size(root.p.size ?? 0)
                }
            }
            Rectangle {
                width: parent.width
                height: Look.space.sm
                radius: height / 2
                color: Theme.surfaceContainerHighest
                Rectangle {
                    readonly property real u: (root.p.size ?? 0) > 0 ? 1 - (root.p.free ?? 0) / root.p.size : 0
                    width: parent.width * Math.max(0, Math.min(1, u))
                    height: parent.height
                    radius: parent.radius
                    color: u > 0.9 ? Theme.error : Theme.primary
                }
            }
        }

        FilesFacts {
            width: body.width
            facts: [["File system", root.p.fs ?? ""], ["Device", root.p.device ?? ""], [root.p.section === "places" ? "Folder" : "Mounted at", root.p.path ?? ""], ["Location", root.p.uri ?? ""], ["Removable", root.p.removable ? (root.p.can_eject ? "yes · can be ejected" : "yes") : ""], ["Items", root.p.items !== undefined ? String(root.p.items) : ""], ["Pinned", root.p.locked ? "in your config" : root.p.pinned ? "yes · b unpins" : ""], ["Hidden", root.p.hidden ? "yes · d shows it again" : ""], ["Rights", root.p.root ? "root (sudo)" : ""]]
        }

        Flow {
            width: body.width
            spacing: Look.space.md
            visible: root.keys.length > 0
            Repeater {
                model: root.keys
                Row {
                    required property var modelData
                    spacing: Look.space.xs
                    FilesKey {
                        anchors.verticalCenter: parent.verticalCenter
                        text: parent.modelData[0]
                    }
                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        role: "caption"
                        color: Theme.outline
                        text: parent.modelData[1]
                    }
                }
            }
        }

        Label {
            visible: (root.rows?.rows?.length ?? 0) > 0
            role: "caption"
            font.weight: Look.type.label.weight
            color: Theme.outline
            text: root.p.kind === "phone" ? "On the phone" : root.p.section === "devices" ? "On the drive" : "Inside"
        }
    }

    FilesColumn {
        anchors.top: body.bottom
        anchors.topMargin: Look.space.xs
        anchors.bottom: parent.bottom
        width: parent.width
        visible: (root.rows?.rows?.length ?? 0) > 0
        color: Qt.alpha(Theme.surface, 0)
        count: root.rows?.rows?.length ?? 0
        rowAt: i => root.rows?.rows?.[i] ?? null
    }
}
