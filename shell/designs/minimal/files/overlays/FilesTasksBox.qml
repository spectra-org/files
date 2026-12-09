import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"
import "../files.js" as F

// The task manager (`w`): every task with its progress from the service's
// queue; `x` cancels the one under the cursor, Enter shows its log
// (inspect: what went wrong). The mouse: a click picks a task, twice
// shows its log (a click there goes back), its × cancels it.
//   tasks, cursor, inspect
FilesOverlay {
    id: root

    property var tasks: []
    property int cursor: 0
    property bool inspect: false

    readonly property var current: tasks[cursor] ?? null
    readonly property var kinds: ({
            copy: ["content_copy", Theme.primary],
            move: ["drive_file_move", Theme.peach],
            link: ["link", Theme.teal],
            hardlink: ["link", Theme.teal],
            trash: ["delete", Theme.green],
            delete: ["delete_forever", Theme.red],
            undo: ["undo", Theme.primary],
            redo: ["redo", Theme.primary],
            extract: ["unarchive", Theme.peach],
            phone: ["smartphone", Theme.primary]
        })

    // A phone's task (170): KDE Connect says only when kdeconnectd took a
    // file, never how far the phone is, so files taken and no percentage.
    function phoneState(t: var): string {
        switch (t.state) {
        case "waiting":
            return "queued";
        case "running":
            return t.done_files + " of " + t.total_files + " handed over";
        case "done":
            return "handed to KDE Connect";
        }
        return t.state;
    }

    function state(t: var): string {
        if (t.kind === "phone")
            return phoneState(t);
        switch (t.state) {
        case "waiting":
            return "waiting";
        case "running":
            return t.total_bytes > 0 ? F.size(t.done_bytes) + " of " + F.size(t.total_bytes) + " · " + Math.round(t.done_bytes * 100 / t.total_bytes) + " %" : t.done_files + " of " + t.total_files;
        case "failed":
            return "failed";
        case "cancelled":
            return "cancelled";
        }
        return "done";
    }

    icon: inspect ? "info" : "task_alt"
    title: inspect ? (current?.title ?? "") : "Tasks"
    count: inspect ? "" : tasks.length + (tasks.length === 1 ? " task" : " tasks")
    keys: inspect ? [["Enter", "back", "<Enter>"], ["w", "close", "w"]] : [["k j", "move"], ["x", "cancel", "x"], ["Enter", "inspect", "<Enter>"], ["w", "close", "w"]]
    onCursorChanged: list.positionViewAtIndex(cursor, ListView.Contain)

    Label {
        visible: !root.inspect && root.tasks.length === 0
        x: Look.space.lg
        role: "bodySmall"
        color: Theme.outline
        text: "No tasks"
    }
    // A click picks a task, twice shows its log; its button cancels it.
    StyledListView {
        id: list
        visible: !root.inspect
        x: Look.space.sm
        width: parent.width - 2 * Look.space.sm
        height: parent.height
        clip: true
        spacing: Look.space.xs
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        model: root.tasks
        delegate: Rectangle {
            id: task
            required property var modelData
            required property int index
            readonly property var look: root.kinds[modelData.kind] ?? ["task", Theme.primary]
            readonly property bool on: index === root.cursor
            readonly property bool live: modelData.state === "running" || modelData.state === "waiting"
            width: list.width
            height: Look.control.lg + Look.space.sm
            radius: Look.radiusSmall
            color: on ? Theme.primaryContainer : Qt.alpha(Theme.primaryContainer, 0)
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: task.on ? Theme.onPrimaryContainer : Theme.onSurface
                opacity: area.pressed ? Look.stateLayer.press : area.containsMouse ? Look.stateLayer.hover : 0
            }
            MouseArea {
                id: area
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: FilesKeys.tasksCursor = task.index
                onDoubleClicked: {
                    FilesKeys.tasksCursor = task.index;
                    FilesKeys.local("tasks", "inspect");
                }
            }
            Row {
                x: Look.space.md
                y: Look.space.sm
                width: parent.width - 2 * Look.space.md
                spacing: Look.space.sm
                Icon {
                    name: task.look[0]
                    color: task.look[1]
                    filled: true
                }
                Label {
                    width: parent.width - Look.icon.md - st.implicitWidth - (cancel.visible ? cancel.width + parent.spacing : 0) - 2 * parent.spacing
                    role: "body"
                    elide: Text.ElideMiddle
                    text: task.modelData.title
                }
                Label {
                    id: st
                    role: "caption"
                    color: Theme.onSurfaceVariant
                    text: root.state(task.modelData)
                }
                IconButton {
                    id: cancel
                    visible: task.live
                    y: -Look.space.xs
                    size: "sm"
                    kind: "plain"
                    width: Look.icon.md + Look.space.sm
                    height: width
                    icon: "close"
                    iconSize: Look.icon.sm
                    accessibleName: "Cancel"
                    contentColor: task.on ? Theme.onPrimaryContainer : Theme.onSurfaceVariant
                    onClicked: Files.run(["task_cancel " + task.modelData.id])
                }
            }
            Rectangle {
                x: Look.space.md
                anchors.bottom: parent.bottom
                anchors.bottomMargin: Look.space.sm
                width: parent.width - 2 * Look.space.md
                height: Look.space.xs
                radius: height / 2
                color: Theme.surfaceContainerHighest
                Rectangle {
                    height: parent.height
                    radius: parent.radius
                    readonly property real p: task.modelData.state === "done" ? 1 : task.modelData.total_bytes > 0 ? task.modelData.done_bytes / task.modelData.total_bytes : task.modelData.total_files > 0 ? task.modelData.done_files / task.modelData.total_files : 0
                    width: parent.width * Math.max(0, Math.min(1, p))
                    color: task.modelData.state === "done" ? Theme.green : task.modelData.state === "failed" ? Theme.error : Theme.primary
                }
            }
        }
    }

    // The log: a click goes back to the list.
    MouseArea {
        anchors.fill: parent
        visible: root.inspect
        cursorShape: Qt.PointingHandCursor
        onClicked: FilesKeys.local("tasks", "inspect")
    }
    Column {
        visible: root.inspect
        x: Look.space.lg
        width: parent.width - 2 * Look.space.lg
        spacing: Look.space.xs
        Repeater {
            model: (root.current?.log ?? []).length > 0 ? root.current.log : ["No errors"]
            Text {
                required property string modelData
                width: parent.width
                wrapMode: Text.WrapAnywhere
                text: modelData
                font.family: FilesLook.mono
                font.pixelSize: FilesLook.monoSize
                color: Theme.onSurfaceVariant
            }
        }
    }
}
