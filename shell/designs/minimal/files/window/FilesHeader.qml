import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../toolbar"
import "../../../../modules/files"
import "../../../../modules/files/mouse.js" as M
import "../../../../modules/files/nextcloud.js" as Nc

// The header (FM1 with MS1's toolbar, 156): ← → ↑ (back, forward, leave),
// the Places button (Places, `g p`; a right click: a popup of every
// place), the folder (its parents dimmed, ~ for home; each folder a click
// away, FilesCrumb), the tabs
// (two or more, as yazi; × on the current and the hovered one), the
// search field and New, View, Tasks (a badge while tasks run) and ⋯;
// without the desktop's title bar (179 WC1) the window's minimize,
// maximize and close after them, and the empty space moves the window.
// Every button runs the command its key runs; its tooltip says the key.
// Narrow: the crumbs shorten to … / folder, search and the tabs become
// buttons.
// Places shows its name; a folder on a server (155, NW2) a chip with the
// server (red while it is away; a click shows Places) and the path on the
// server; a folder opened as root a red chip that says so.
// The trash view (`g t`) is named Trash and has an Empty trash button.
// The path bar (Ctrl+L, a click on the folder's own crumb or beside the
// crumbs): while `editing` the crumbs make room for the field, which the
// view draws over everything at fieldX, fieldWidth (a click elsewhere
// closes it).
//   cwd, home, filter, find, search (the view's), tabs [{name, cwd}], tab,
//   places, trash,  remote, canBack, canForward, tasks, narrow, editing
Item {
    id: root

    property string cwd: ""
    property string home: ""
    property string filter: ""
    property string find: ""
    property var search: null
    property var tabs: []
    property int tab: 0
    property bool places: false
    property bool trash: false
    property var remote: null
    // The view's `nextcloud` (174): its chip shows only problems.
    property var nextcloud: null
    property bool canBack: false
    property bool canForward: false
    property int tasks: 0
    property bool narrow: false
    property bool editing: false
    readonly property real fieldX: lead.x + placesButton.x + placesButton.width + Look.space.sm
    // Without the desktop's title bar the path stops at pathMax (WC1).
    readonly property real pathEnd: drag.active ? Math.min(lead.width, fieldX - lead.x + FilesLook.pathMax) : lead.width
    readonly property real fieldWidth: lead.x + pathEnd - fieldX

    // On a server: the path inside the GVfs mount folder.
    readonly property string shownPath: {
        if (!remote)
            return cwd;
        const mark = cwd.indexOf("/gvfs/") >= 0 ? "/gvfs/" : "/spectra-files/root/";
        const i = cwd.indexOf(mark);
        const j = i < 0 ? -1 : cwd.indexOf("/", i + mark.length);
        return j < 0 ? "/" : cwd.slice(j);
    }
    // The path as folders to click (on a server its own path); narrow:
    // … and the folder.
    readonly property var allCrumbs: places || trash ? [
        {
            text: places ? "Places" : "Trash",
            path: ""
        }
    ] : M.crumbs(cwd, remote ? "" : home, remote ? shownPath : null)
    readonly property var crumbs: narrow && allCrumbs.length > 2 ? [
        {
            text: "…",
            path: allCrumbs[allCrumbs.length - 2].path
        },
        allCrumbs[allCrumbs.length - 1]] : allCrumbs
    readonly property string folder: allCrumbs.length > 0 ? allCrumbs[allCrumbs.length - 1].text : ""
    readonly property string menu: FilesMouse.menu?.kind ?? ""

    implicitHeight: FilesLook.bar

    // A button's menu below it (`right`: lined up with its right edge).
    function open(kind: string, item: var, right: bool): void {
        const p = item.mapToItem(null, right ? item.width : 0, item.height + Look.space.xs);
        FilesBar.open(kind, p.x, p.y, right);
    }

    // The empty space moves the window when the desktop draws no title
    // bar (179 WC1); on Hyprland it does nothing.
    WindowDragArea {
        id: drag
        anchors.fill: parent
    }

    Row {
        id: lead
        anchors.left: parent.left
        anchors.right: tools.left
        anchors.leftMargin: FilesLook.pad - Look.space.xs
        anchors.rightMargin: FilesLook.gap
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs
        clip: true

        FilesToolButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "arrow_back"
            tip: "Back"
            key: FilesBar.hint(["back"])
            enabled: root.canBack
            onClicked: FilesBar.back()
        }
        FilesToolButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "arrow_forward"
            tip: "Forward"
            key: FilesBar.hint(["forward"])
            enabled: root.canForward
            onClicked: FilesBar.forward()
        }
        FilesToolButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "arrow_upward"
            tip: "Up to the parent folder"
            key: FilesBar.hint(["leave"])
            enabled: !root.places
            onClicked: FilesBar.up()
        }
        Item {
            width: Look.space.xs
            height: 1
        }
        FilesToolButton {
            id: placesButton
            anchors.verticalCenter: parent.verticalCenter
            icon: "explore"
            primary: true
            on: root.menu === "placelist" || root.places
            tip: "Places, drives and servers · right-click: a quick list"
            key: FilesBar.hint(["places"])
            onClicked: FilesBar.run(["places"])
            TapHandler {
                acceptedButtons: Qt.RightButton
                onTapped: root.open("placelist", placesButton, false)
            }
        }
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.remote !== null && !root.editing
            readonly property bool away: root.remote?.offline ?? false
            readonly property bool admin: root.remote?.root ?? false
            height: Look.control.sm
            width: server.implicitWidth + 2 * Look.space.md
            radius: Look.radiusFull
            color: away || admin ? Theme.errorContainer : Theme.secondaryContainer
            // A click: Places, where the server is (disconnect, as root).
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: FilesMouse.run(["places"])
            }
            Row {
                id: server
                anchors.centerIn: parent
                spacing: Look.space.xs
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: parent.parent.away ? "cloud_off" : parent.parent.admin ? "shield_person" : "dns"
                    size: Look.icon.sm
                    filled: parent.parent.admin
                    color: parent.parent.away || parent.parent.admin ? Theme.error : Theme.secondary
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    role: "label"
                    color: parent.parent.away || parent.parent.admin ? Theme.onErrorContainer : Theme.onSecondaryContainer
                    text: (parent.parent.admin ? "root · " + (root.remote?.host ? root.remote.host : "this computer") : (root.remote?.scheme ?? "") + " · " + (root.remote?.host ?? "")) + (parent.parent.away ? " · connecting again" : "")
                }
            }
        }
        // In a synced Nextcloud folder (174): where it is on the server, or
        // how it is (`emblems = "problems"`).
        Rectangle {
            id: ncChip
            readonly property var c: Nc.chip(root.nextcloud)
            anchors.verticalCenter: parent.verticalCenter
            visible: c !== null && !root.narrow
            height: Look.control.sm
            width: ncRow.implicitWidth + 2 * Look.space.md
            radius: Look.radiusFull
            color: Theme.secondaryContainer
            Row {
                id: ncRow
                anchors.centerIn: parent
                spacing: Look.space.xs
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    name: ncChip.c?.icon ?? "cloud"
                    size: Look.icon.sm
                    color: (ncChip.c?.state ?? "") === "" ? Theme.secondary : FilesLook.ncTint(ncChip.c.state)
                }
                Label {
                    anchors.verticalCenter: parent.verticalCenter
                    // A failed folder's reason is a sentence: capped, the
                    // whole of it in Places' caption and the window.
                    width: Math.min(implicitWidth, root.width / 3)
                    elide: Text.ElideRight
                    role: "label"
                    color: Theme.onSecondaryContainer
                    text: ncChip.c?.text ?? ""
                }
            }
        }
        Item {
            width: Look.space.xs
            height: 1
        }
        Row {
            anchors.verticalCenter: parent.verticalCenter
            visible: !root.editing
            Repeater {
                model: root.crumbs
                FilesCrumb {
                    required property var modelData
                    required property int index
                    anchors.verticalCenter: parent.verticalCenter
                    last: index === root.crumbs.length - 1
                    text: modelData.text + (last || modelData.text === "/" ? "" : "/")
                    path: modelData.path ?? ""
                }
            }
        }
        Item {
            width: Look.space.sm
            height: 1
            visible: root.trash && !root.editing
        }
        Chip {
            id: emptyChip
            anchors.verticalCenter: parent.verticalCenter
            visible: root.trash && !root.editing
            kind: "tonal"
            icon: "delete_forever"
            text: "Empty trash"
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: FilesBar.run(["trash_empty"])
            }
        }
        // Beside the crumbs: a click opens the path bar.
        MouseArea {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, root.pathEnd - x)
            height: Look.control.md
            visible: !root.editing
            cursorShape: Qt.IBeamCursor
            onClicked: FilesMouse.pathBar()
        }
    }

    // The tabs, the search and the tools at the right.
    Row {
        id: tools
        anchors.right: parent.right
        anchors.rightMargin: FilesLook.pad - Look.space.xs
        anchors.verticalCenter: parent.verticalCenter
        spacing: Look.space.xs

        Repeater {
            model: !root.narrow && root.tabs.length > 1 ? root.tabs : []
            FilesTabChip {
                required property var modelData
                required property int index
                anchors.verticalCenter: parent.verticalCenter
                tab: modelData
                at: index
                on: index === root.tab
            }
        }
        // Narrow: the tabs as one chip, a menu of them.
        Chip {
            id: tabsChip
            anchors.verticalCenter: parent.verticalCenter
            visible: root.narrow && root.tabs.length > 1
            kind: root.menu === "tabs" ? "accent" : "tonal"
            icon: "tab"
            text: root.tabs.length + " tabs"
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.open("tabs", tabsChip, false)
            }
        }
        Item {
            width: Look.space.sm
            height: 1
        }
        FilesSearchField {
            id: searchField
            anchors.verticalCenter: parent.verticalCenter
            visible: !root.narrow
            folder: root.folder
            filter: root.filter
            find: root.find
            search: root.search
            mode: FilesBar.search
            on: root.menu === "search"
            onClicked: FilesBar.searchRun()
            onMenuClicked: root.open("search", searchField, false)
        }
        FilesToolButton {
            id: searchButton
            anchors.verticalCenter: parent.verticalCenter
            visible: root.narrow
            icon: root.filter !== "" ? "filter_alt" : "search"
            on: root.menu === "search" || root.filter !== "" || root.find !== "" || root.search !== null
            tip: "Filter, find, search, jump"
            key: FilesBar.hint(["find --smart"])
            onClicked: root.open("search", searchButton, true)
        }
        Item {
            width: Look.space.xs
            height: 1
        }
        FilesToolButton {
            id: newButton
            anchors.verticalCenter: parent.verticalCenter
            icon: "create_new_folder"
            on: root.menu === "new"
            tip: "New folder or file"
            key: FilesBar.hint(["create"])
            onClicked: root.open("new", newButton, true)
        }
        FilesToolButton {
            id: viewButton
            anchors.verticalCenter: parent.verticalCenter
            icon: "tune"
            on: root.menu === "view"
            tip: "Sort and view"
            key: FilesBar.prefix("sort ")
            onClicked: root.open("view", viewButton, true)
        }
        FilesToolButton {
            anchors.verticalCenter: parent.verticalCenter
            icon: "checklist"
            badge: root.tasks
            tip: "Tasks"
            key: FilesBar.hint(["tasks:show"])
            onClicked: FilesBar.run(["tasks:show"])
        }
        FilesToolButton {
            id: moreButton
            anchors.verticalCenter: parent.verticalCenter
            icon: "more_vert"
            on: root.menu === "more"
            tip: "More"
            onClicked: root.open("more", moreButton, true)
        }
        WindowControls {
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
