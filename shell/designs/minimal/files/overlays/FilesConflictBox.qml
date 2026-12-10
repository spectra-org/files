import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."
import "../files.js" as F

// A Nextcloud conflict (174, NC): this computer's copy and the server's
// side by side (a text file's first lines, a picture, else the facts),
// the selected card ringed; Keep mine (m), Keep theirs (t), Keep both (b),
// Open both (O), Later (Esc); j k the next or previous conflict, h l the
// card, Enter keeps the selected one. While the screen is shared the
// files' contents stay out (as previews do).
//   panel (FilesNc.panel), side (mine | theirs), sharing
FilesOverlay {
    id: root

    property var panel: null
    property string side: "mine"
    property bool sharing: false

    readonly property var c: panel?.conflict ?? null

    icon: "call_split"
    iconColor: Theme.yellow
    title: (panel?.name ?? "") + " changed here and on the server"
    count: c ? "conflict " + c.index + " of " + c.total : ""
    keys: FilesNc.buttons.map(b => [b.key, b.text, b.key]).concat([["j k", "next"], ["Esc", "later", "<Esc>"]])
    implicitHeight: FilesLook.bar + Look.control.sm + Look.space.sm + cards.height + Look.space.md + banner.height + Look.space.md + Look.control.md

    Label {
        id: sub
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: Look.control.sm
        verticalAlignment: Text.AlignVCenter
        role: "bodySmall"
        color: Theme.outline
        elide: Text.ElideMiddle
        text: (root.c?.folder ?? "") + (root.c?.kind === "case_clash" ? " · names that differ only in case" : "")
    }

    Row {
        id: cards
        anchors.top: sub.bottom
        anchors.topMargin: Look.space.sm
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: Look.space.xxl * 7
        spacing: Look.space.md

        Repeater {
            model: [["mine", "computer", "Mine (this computer)"], ["theirs", "cloud", "Theirs (the server)"]]
            Rectangle {
                id: card
                required property var modelData
                readonly property var s: root.c ? root.c[modelData[0]] : null
                readonly property bool on: root.side === modelData[0]
                width: (cards.width - cards.spacing) / 2
                height: cards.height
                radius: Look.radiusNormal
                color: Theme.surface
                border.width: on ? Look.stroke.ring : 0
                border.color: Theme.primary

                Column {
                    x: Look.space.md
                    y: Look.space.md
                    width: parent.width - 2 * Look.space.md
                    spacing: Look.space.sm
                    Row {
                        spacing: Look.space.sm
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: card.modelData[1]
                            size: Look.icon.md
                            color: Theme.primary
                        }
                        Label {
                            anchors.verticalCenter: parent.verticalCenter
                            role: "label"
                            text: card.modelData[2]
                        }
                    }
                    Rectangle {
                        width: parent.width
                        height: Look.space.xxl * 4
                        radius: Look.radiusSmall
                        color: Theme.surfaceContainer
                        clip: true
                        Text {
                            x: Look.space.md
                            y: Look.space.sm
                            width: parent.width - 2 * Look.space.md
                            visible: !root.sharing && (card.s?.lines ?? []).length > 0
                            text: (card.s?.lines ?? []).join("\n")
                            font.family: FilesLook.mono
                            font.pixelSize: FilesLook.monoSize
                            lineHeight: FilesLook.monoLine
                            lineHeightMode: Text.FixedHeight
                            color: Theme.onSurfaceVariant
                            elide: Text.ElideRight
                        }
                        Image {
                            anchors.fill: parent
                            anchors.margins: Look.space.xs
                            visible: !root.sharing && card.s?.kind === "image"
                            source: visible ? "file://" + card.s.path : ""
                            fillMode: Image.PreserveAspectFit
                            asynchronous: true
                            sourceSize.height: height
                        }
                        Column {
                            anchors.centerIn: parent
                            visible: root.sharing || ((card.s?.lines ?? []).length === 0 && card.s?.kind !== "image")
                            Icon {
                                anchors.horizontalCenter: parent.horizontalCenter
                                name: root.sharing ? "visibility_off" : FilesLook.icon(card.s?.kind ?? "file")
                                size: Look.icon.lg
                                color: root.sharing ? Theme.outline : FilesLook.tint(card.s?.kind ?? "file")
                            }
                            Label {
                                anchors.horizontalCenter: parent.horizontalCenter
                                visible: root.sharing
                                role: "caption"
                                color: Theme.outline
                                text: "hidden while sharing"
                            }
                        }
                    }
                    Label {
                        width: parent.width
                        role: "bodySmall"
                        color: Theme.onSurfaceVariant
                        elide: Text.ElideRight
                        text: "Modified " + F.time(card.s?.mtime ?? 0) + " · " + F.size(card.s?.size ?? 0)
                    }
                    Label {
                        width: parent.width
                        role: "caption"
                        color: Theme.outline
                        elide: Text.ElideMiddle
                        text: card.modelData[0] === "mine" ? "kept as " + (card.s?.name ?? "") : "now at " + (card.s?.name ?? "") + " (the server's copy)"
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: FilesNc.side = card.modelData[0]
                }
            }
        }
    }

    Rectangle {
        id: banner
        anchors.top: cards.bottom
        anchors.topMargin: Look.space.md
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: bannerText.implicitHeight + 2 * Look.space.sm
        radius: Look.radiusSmall
        color: Theme.primaryContainer
        Row {
            x: Look.space.md
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 2 * Look.space.md
            spacing: Look.space.sm
            Icon {
                name: "info"
                size: Look.icon.sm
                color: Theme.onPrimaryContainer
            }
            Label {
                id: bannerText
                width: parent.width - Look.icon.sm - parent.spacing
                role: "bodySmall"
                wrapMode: Text.WordWrap
                color: Theme.onPrimaryContainer
                text: "Nextcloud kept both: the server's copy took the name, yours became the conflicted copy. Nothing is lost whatever you pick: the replaced one goes to the trash here and to the server's versions there."
            }
        }
    }
}
