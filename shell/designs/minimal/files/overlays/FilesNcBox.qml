import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."
import "../files.js" as F

// What the Nextcloud menu opens (174): Share options (the public link and
// the people, a new link, a password, an expiry, a person, More in the
// browser), Versions (Enter opens a copy, r restores) and Activity, as a
// list overlay like Files' others: j k move, the keys at the foot are
// buttons. While the screen is shared people's names stay out (as Files
// keeps owners out): "a person", and activity by its kind only.
//   panel (FilesNc.panel), cursor, sharing
FilesOverlay {
    id: root

    property var panel: null
    property int cursor: 0
    property bool sharing: false

    readonly property string kind: panel?.kind ?? ""
    readonly property var rows: FilesNc.rows
    readonly property var titles: ({
            share: ["group_add", "Share "],
            versions: ["history", "Versions of "],
            activity: ["timeline", "Activity on "]
        })

    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)

    icon: (titles[kind] ?? ["cloud"])[0]
    title: (titles[kind] ?? ["", ""])[1] + (panel?.name ?? "")
    count: panel?.busy ? "asking your server…" : ""
    keys: FilesNc.buttons.map(b => [b.key, b.text, b.key]).concat([["Esc", "close", "<Esc>"]])
    implicitHeight: FilesLook.bar + Look.control.sm + Math.max(1, rows.length) * Look.control.md + Look.space.lg + Look.control.md

    // Who, unless the screen is shared.
    function person(name: string): string {
        return root.sharing ? "a person" : name;
    }
    function activityText(a: var): string {
        if (!root.sharing)
            return a.subject;
        return a.kind.indexOf("share") >= 0 ? "Shared" : a.kind === "file_created" ? "Created" : a.kind === "file_deleted" ? "Deleted" : "Changed";
    }
    function when(iso: string): string {
        const d = new Date(iso);
        return isNaN(d.getTime()) ? iso : F.time(d.getTime() / 1000);
    }

    Label {
        id: sub
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        height: Look.control.sm
        verticalAlignment: Text.AlignVCenter
        role: "bodySmall"
        color: (root.panel?.error ?? "") !== "" ? Theme.error : Theme.outline
        elide: Text.ElideMiddle
        text: (root.panel?.error ?? "") !== "" ? root.panel.error : root.kind === "share" ? "on " + (root.panel?.host ?? "") + " · " + (root.panel?.remote ?? "") : root.kind === "versions" ? "kept by the server · Enter opens a copy, r restores" : "from the server's activity app"
    }
    Label {
        anchors.top: sub.bottom
        x: Look.space.lg
        visible: root.rows.length === 0 && !(root.panel?.busy ?? true) && (root.panel?.error ?? "") === ""
        role: "body"
        color: Theme.outline
        text: root.kind === "share" ? "Not shared yet" : root.kind === "versions" ? "No other versions" : "Nothing yet"
    }

    StyledListView {
        id: list
        anchors.top: sub.bottom
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: Look.space.sm
        anchors.topMargin: 0
        clip: true
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.rows
        delegate: Rectangle {
            id: line
            required property var modelData
            required property int index
            readonly property var r: modelData
            readonly property bool on: index === root.cursor
            readonly property color fg: on ? Theme.onPrimaryContainer : Theme.onSurface
            readonly property color fg2: on ? Theme.onPrimaryContainer : Theme.outline
            width: list.width
            height: Look.control.md
            radius: Look.radiusSmall
            color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)

            Row {
                anchors.verticalCenter: parent.verticalCenter
                x: Look.space.sm
                width: parent.width - 2 * Look.space.sm
                spacing: Look.space.sm

                // A link's or an activity's glyph, else a person's initial.
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Look.icon.lg
                    height: width
                    radius: width / 2
                    color: root.kind === "versions" || (root.kind === "share" && line.r.kind !== "link") ? Theme.tertiaryContainer : Qt.alpha(Theme.tertiaryContainer, 0)
                    Icon {
                        anchors.centerIn: parent
                        visible: root.kind === "activity" || line.r.kind === "link"
                        name: root.kind === "activity" ? (line.r.kind.indexOf("share") >= 0 ? "link" : line.r.kind === "file_created" ? "add" : "edit") : "link"
                        size: Look.icon.md
                        color: Theme.tertiary
                    }
                    Label {
                        anchors.centerIn: parent
                        visible: root.kind === "versions" || (root.kind === "share" && line.r.kind !== "link")
                        role: "label"
                        color: Theme.onTertiaryContainer
                        text: root.sharing ? "·" : ((root.kind === "versions" ? line.r.author : line.r.with) || "?").charAt(0).toUpperCase()
                    }
                }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - Look.icon.lg - tail.width - 2 * parent.spacing
                    Label {
                        width: parent.width
                        role: "body"
                        color: line.fg
                        elide: Text.ElideRight
                        text: root.kind === "share" ? (line.r.kind === "link" ? "Public link" : root.person(line.r.with)) : root.kind === "versions" ? F.time(line.r.mtime) + (line.r.current ? " · current" : "") : root.activityText(line.r)
                    }
                    Label {
                        width: parent.width
                        visible: text !== ""
                        role: "caption"
                        color: line.fg2
                        elide: Text.ElideMiddle
                        text: root.kind === "share" ? [line.r.kind === "link" ? line.r.url : "", line.r.edit ? "can edit" : "read only", line.r.expires ? "expires " + line.r.expires : "", line.r.password ? "password" : ""].filter(s => s !== "").join(" · ") : root.kind === "versions" ? root.person(line.r.author || "") : ""
                    }
                }
                Label {
                    id: tail
                    anchors.verticalCenter: parent.verticalCenter
                    role: "caption"
                    tabular: true
                    color: line.fg2
                    text: root.kind === "versions" ? F.size(line.r.size) : root.kind === "activity" ? root.when(line.r.time) : ""
                }
            }
            MouseArea {
                anchors.fill: parent
                onClicked: FilesNc.cursor = line.index
                onDoubleClicked: {
                    FilesNc.cursor = line.index;
                    FilesKeys.press("<Enter>");
                }
            }
        }
    }
}
