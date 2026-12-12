import Quickshell.Widgets
import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."
import "../files.js" as F

// The preview column: a folder's first rows; text and code (highlighted,
// `K`/`J` seek); a picture with its facts: an image Qt reads (decoded here
// from the hovered path, so it follows the cursor at once, EXIF from the
// service), or one the service made (a video's frame, a PDF's first page,
// SVG, HEIC, AVIF); an archive's listing; a font's sample; else a card
// with the file's type, size and mime, never an empty pane. During a
// screen share (`[modes] sharing = "hide"`) a file's preview is not
// rendered at all, only "hidden while sharing" as in the calendar; a
// folder's rows stay (names, like the columns).
//   hovered: the hovered row; path: its path; preview: the service's
//   (only used when it is for `path`); seek; hidden; linemode
Rectangle {
    id: root

    property var hovered: null
    property string path: ""
    property var preview: null
    property int seek: 0
    property bool hidden: false
    property string linemode: "none"
    // On a server: the largest image loaded here (-1: no limit).
    property real remoteMax: -1

    readonly property string ext: path.includes(".") ? path.slice(path.lastIndexOf(".") + 1).toLowerCase() : ""
    // What Qt reads itself: shown before the service answers.
    readonly property bool shut: hidden && hovered !== null && !(hovered?.d ?? false)
    readonly property bool qtReads: !shut && !(hovered?.sv ?? false) && hovered?.k === "image" && ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico"].includes(ext) && (remoteMax < 0 || (hovered?.s ?? 0) <= remoteMax)
    property real aspect: 2 / 3
    readonly property var mine: preview && preview.path === path ? preview : null
    // A save pick's file to save (158): nothing on disk yet.
    readonly property string kind: hovered === null ? "none" : hovered?.sv ? "save" : shut ? "hidden" : qtReads ? "image" : mine?.kind ?? "wait"
    readonly property string picture: shut ? "" : qtReads ? path : (mine?.image ?? "")
    readonly property var meta: mine?.meta ?? []
    // The view's `nextcloud` (174): the hovered file's state and where it is
    // on the server, at the pane's foot.
    property var nextcloud: null
    readonly property var ncFacts: {
        const nc = nextcloud;
        const h = hovered;
        if (!nc || !h || (h.n ?? "").indexOf("/") >= 0)
            return [];
        const where = ["On the server", nc.remote.replace(/\/$/, "") + "/" + h.n];
        if (nc.server)
            return [["Nextcloud", h.nc ? "A synced folder" : "On the server only"], where];
        const words = (nc.config_skips ?? []).includes(h.n) && h.nc === "skipped" ? "Not synced: set in nextcloud.toml" : FilesLook.ncWords(h.nc ?? "");
        // The official client (179): its state; it says nothing of the server.
        if (nc.client)
            return words === "" ? [] : [["Nextcloud", words + (h.ncs ? " · shared" : "")], ["Synced by", "The Nextcloud desktop client"]];
        return words === "" ? [] : [["Nextcloud", words + (h.ncs ? " · shared" : "")], where];
    }

    // A highlight class's Theme role.
    function tint(c: string): color {
        switch (c) {
        case "comment":
            return Theme.outline;
        case "string":
            return Theme.green;
        case "constant":
            return Theme.peach;
        case "keyword":
            return Theme.mauve;
        case "function":
            return Theme.blue;
        case "type":
            return Theme.yellow;
        case "tag":
            return Theme.red;
        }
        return Theme.onSurface;
    }
    function styled(runs: var): string {
        return runs.map(r => "<font color='" + tint(r[0]) + "'>" + r[1].replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;") + "</font>").join("");
    }

    radius: FilesLook.cardRadius
    color: Theme.surface
    clip: true

    FilesFacts {
        id: ncBox
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: FilesLook.cardPad + Look.space.xs
        visible: root.ncFacts.length > 0
        facts: root.ncFacts
    }
    Item {
        id: body
        anchors.fill: parent
        anchors.margins: FilesLook.cardPad
        anchors.bottomMargin: FilesLook.cardPad + (ncBox.visible ? ncBox.height + Look.space.sm : 0)

        // During a share: nothing of the file, one calm placeholder (the
        // calendar's).
        Column {
            visible: root.kind === "hidden"
            anchors.centerIn: parent
            width: parent.width - 2 * Look.space.lg
            spacing: Look.space.sm
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Look.control.lg
                height: width
                radius: width / 2
                color: Look.surfaceColor("high")
                Icon {
                    anchors.centerIn: parent
                    name: "visibility_off"
                    size: Look.icon.lg
                    color: Theme.onSurfaceVariant
                }
            }
            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                role: "title"
                text: "Preview hidden while sharing"
            }
            Label {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                role: "bodySmall"
                color: Theme.outline
                wrapMode: Text.WordWrap
                text: "It comes back when the screen share ends."
            }
        }

        FilesColumn {
            anchors.fill: parent
            anchors.margins: -FilesLook.cardPad
            visible: root.kind === "folder"
            color: Qt.alpha(Theme.surface, 0)
            count: root.mine?.rows?.rows?.length ?? 0
            seek: root.seek
            role: "preview"
            dir: root.kind === "folder" ? root.path : ""
            rowAt: i => root.mine?.rows?.rows?.[i] ?? null
            linemode: root.linemode
        }

        // Text, code and an archive's listing (its counts on top).
        Column {
            visible: root.kind === "text" || root.kind === "archive"
            anchors.fill: parent
            anchors.margins: Look.space.xs
            spacing: Look.space.sm
            clip: true
            FilesFacts {
                id: counts
                width: parent.width
                visible: root.kind === "archive"
                facts: visible ? root.meta : []
            }
            // K / J seek; the wheel scrolls it as every list.
            StyledListView {
                id: lines
                readonly property bool code: (root.mine?.tokens ?? []).length > 0
                readonly property int seek: root.seek
                width: parent.width
                height: parent.height - (counts.visible ? counts.height + parent.spacing : 0)
                clip: true
                acceptedButtons: Qt.NoButton
                boundsBehavior: Flickable.StopAtBounds
                model: root.mine?.lines ?? []
                onSeekChanged: contentY = Math.max(0, Math.min(seek * FilesLook.monoLine, contentHeight - height))
                onModelChanged: contentY = 0
                delegate: Text {
                    required property string modelData
                    required property int index
                    width: lines.width
                    height: FilesLook.monoLine
                    textFormat: Text.StyledText
                    text: root.styled(lines.code ? (root.mine.tokens[index] ?? []) : [["", modelData]])
                    elide: Text.ElideRight
                    color: Theme.onSurface
                    font.family: FilesLook.mono
                    font.pixelSize: FilesLook.monoSize
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        // A picture and its facts.
        Column {
            visible: ["image", "video", "pdf"].includes(root.kind)
            anchors.fill: parent
            spacing: Look.space.md

            ClippingRectangle {
                width: parent.width
                height: Math.min(body.height - facts.height - Look.space.md, width * root.aspect)
                radius: Look.radiusSmall
                color: Theme.surfaceContainerHigh
                Image {
                    id: img
                    anchors.fill: parent
                    source: root.picture !== "" ? "file://" + root.picture : ""
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    sourceSize.width: 1600
                    sourceSize.height: 1600
                    // Set once loaded, not bound: the frame's height follows it.
                    onStatusChanged: {
                        if (status === Image.Ready && implicitWidth > 0)
                            root.aspect = implicitHeight / implicitWidth;
                    }
                }
                Icon {
                    anchors.centerIn: parent
                    visible: root.kind === "video"
                    name: "play_circle"
                    size: Look.icon.xl
                    filled: true
                    color: Qt.alpha(Theme.onSurface, 0.85)
                }
                // Twice: opened with its opener (o).
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onDoubleClicked: FilesMouse.previewOpen()
                }
            }
            FilesFacts {
                id: facts
                width: parent.width
                facts: root.meta.filter(m => m[0] === "Dimensions").concat([["Size", F.size(root.hovered?.s)], ["Modified", F.time(root.hovered?.m)]]).concat(root.meta.filter(m => m[0] !== "Dimensions"))
            }
        }

        // A font: its name and a sample at three sizes (loaded only then:
        // an empty FontLoader warns).
        Loader {
            anchors.fill: parent
            active: root.kind === "font"
            sourceComponent: Column {
                anchors.margins: Look.space.xs
                spacing: Look.space.md
                clip: true
                FontLoader {
                    id: loader
                    source: "file://" + root.path
                }
                Label {
                    width: parent.width
                    role: "title"
                    elide: Text.ElideRight
                    text: loader.status === FontLoader.Ready ? loader.name : ""
                }
                Repeater {
                    model: [Look.type.display.size, Look.type.title.size, Look.type.body.size]
                    Text {
                        required property int modelData
                        width: parent.width
                        wrapMode: Text.Wrap
                        maximumLineCount: 3
                        visible: loader.status === FontLoader.Ready
                        text: "The quick brown fox jumps over the lazy dog 0123456789"
                        font.family: loader.name
                        font.pixelSize: modelData
                        color: Theme.onSurface
                    }
                }
                FilesFacts {
                    width: parent.width
                    facts: root.meta
                }
            }
        }

        // The card: whatever has no better preview, still loading, empty.
        Column {
            anchors.centerIn: parent
            width: Math.min(parent.width, Look.space.xxl * 9)
            spacing: Look.space.md
            visible: ["file", "empty", "binary", "error", "none", "wait", "save"].includes(root.kind)
            Icon {
                anchors.horizontalCenter: parent.horizontalCenter
                name: root.kind === "save" ? "save" : root.kind === "error" ? "error" : root.kind === "empty" ? "draft" : root.kind === "none" ? "folder_open" : FilesLook.icon(root.hovered?.k ?? "file")
                size: Look.icon.xl
                filled: true
                color: root.kind === "save" ? Theme.primary : root.kind === "error" ? Theme.error : root.kind === "file" || root.kind === "wait" ? FilesLook.tint(root.hovered?.k ?? "file") : Theme.outline
            }
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(implicitWidth, parent.width)
                role: "bodySmall"
                elide: Text.ElideMiddle
                color: Theme.onSurfaceVariant
                text: root.kind === "empty" ? "Empty file" : root.kind === "error" ? (root.mine?.error ?? "") : root.kind === "none" ? "Empty folder" : root.kind === "wait" ? F.size(root.hovered?.s) : (root.hovered?.n ?? "")
            }
            FilesFacts {
                width: parent.width
                visible: root.kind === "file"
                facts: visible ? root.meta.concat([["Modified", F.time(root.hovered?.m)]]) : []
            }
            FilesFacts {
                readonly property var pick: FilesLink.view?.pick ?? null
                width: parent.width
                visible: root.kind === "save"
                facts: visible ? [["On disk", "once saved"], ["Type", (pick?.filters ?? [])[pick?.filter ?? -1] ?? "its name's"], ["Rename", "r"], ["Move", "x, then p"], ["Save", "Enter"]] : []
            }
        }
    }
}
