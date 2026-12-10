import Quickshell
import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../../../../modules/files/keys.js" as K
import "../../../../modules/files/mouse.js" as M
import "../../../../modules/files/input.js" as Ed
import "../.."
import "../../blocks"
import ".."
import "../list"
import "../overlays"
import "../toolbar"
import "../files.js" as F

// The files window's content (FM1 cards, 153): the header, yazi's three
// columns at `[mgr] ratio`, the status line, a picker's foot, and the
// layers over them (input, confirm, pick, tasks, help, spot, which). Every key
// goes to FilesKeys; the mouse to FilesMouse (the same commands), with
// the right-click menu over all. The gallery renders this with fake data.
FocusScope {
    id: root

    property string home: Quickshell.env("HOME") ?? ""

    readonly property var view: Files.view
    readonly property var conf: view?.conf ?? ({})
    // Below FilesLook.narrow the parent column hides (156).
    readonly property bool narrow: width < FilesLook.narrow
    readonly property var ratio: {
        const r = (conf.ratio ?? []).length === 3 ? conf.ratio : [1, 4, 3];
        // The trash view has no parent folder to show either.
        return narrow || (view?.trash ?? false) ? [0, r[1], r[2]] : r;
    }
    readonly property real unit: (body.width - 2 * FilesLook.gap) / Math.max(1, ratio[0] + ratio[1] + ratio[2])
    readonly property var pick: view?.pick ?? null
    // The Places folder (155): no parent column, its own list and preview.
    readonly property bool places: view?.places ?? false
    readonly property var placePreview: places && FilesLink.preview?.kind === "place" && FilesLink.preview.path === FilesKeys.hoveredPath ? FilesLink.preview : null
    readonly property bool scrim: FilesKeys.overlay !== "" || FilesKeys.ask?.kind === "confirm" || FilesKeys.ask?.kind === "pick" || FilesKeys.ask?.kind === "fuzzy"

    focus: true
    Keys.onPressed: ev => {
        ev.accepted = FilesKeys.key(ev);
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.surfaceContainer
    }

    FilesHeader {
        id: header
        width: parent.width
        cwd: Files.cwd
        home: root.home
        filter: root.view?.filter ?? ""
        find: root.view?.find ?? ""
        search: root.view?.search ?? null
        tabs: root.view?.tabs ?? []
        tab: root.view?.tab ?? 0
        places: root.places
        trash: root.view?.trash ?? false
        remote: root.view?.remote ?? null
        nextcloud: root.view?.nextcloud ?? null
        canBack: root.view?.can_back ?? false
        canForward: root.view?.can_forward ?? false
        tasks: root.view?.tasks ?? 0
        narrow: root.narrow
        editing: FilesKeys.bar
    }

    Row {
        id: body
        x: FilesLook.pad
        anchors.top: header.bottom
        anchors.bottom: status.top
        width: parent.width - 2 * FilesLook.pad
        spacing: FilesLook.gap

        FilesColumn {
            width: root.unit * root.ratio[0]
            height: parent.height
            visible: root.ratio[0] > 0 && !root.places
            count: FilesLink.parent.count ?? 0
            cursor: FilesLink.parentCursor
            current: true
            role: "parent"
            dir: Files.cwd === "/" ? "" : M.parentOf(Files.cwd)
            rowAt: i => (FilesLink.parent.rows ?? [])[i - (FilesLink.parent.offset ?? 0)] ?? null
            scrolloff: root.conf.scrolloff ?? 5
        }
        FilesColumn {
            id: current
            role: "current"
            dir: Files.cwd
            width: root.unit * root.ratio[1]
            height: parent.height
            visible: !root.places
            count: Files.count
            cursor: Files.cursor
            rowAt: i => Files.row(i)
            selectedAt: i => Files.isSelected(i)
            yankedAt: i => Files.isYanked(i)
            groups: Files.groups
            cut: root.view?.cut ?? false
            linemode: root.view?.linemode ?? "none"
            scrolloff: root.conf.scrolloff ?? 5
            onShownChanged: Files.page = shown
            Component.onCompleted: Files.page = shown
        }
        FilesPlacesColumn {
            width: root.unit * (root.ratio[0] + root.ratio[1]) + (root.ratio[0] > 0 ? FilesLook.gap : 0)
            height: parent.height
            visible: root.places
            count: Files.count
            cursor: Files.cursor
            rowAt: i => Files.row(i)
            selectedAt: i => Files.isSelected(i)
            scrolloff: root.conf.scrolloff ?? 5
            onShownChanged: {
                if (visible)
                    Files.page = shown;
            }
        }
        FilesPlacePreview {
            width: root.unit * root.ratio[2]
            height: parent.height
            visible: root.ratio[2] > 0 && root.places
            place: root.placePreview?.place ?? null
            rows: root.placePreview?.rows ?? null
        }
        FilesPreview {
            width: root.unit * root.ratio[2]
            height: parent.height
            visible: root.ratio[2] > 0 && !root.places
            remoteMax: root.view?.remote ? root.view.remote.preview_max : -1
            hovered: Files.hovered
            path: FilesKeys.hoveredPath
            preview: FilesLink.preview
            seek: FilesKeys.previewSeek
            hidden: (root.view?.sharing ?? false) && root.conf.sharing !== "shown"
            nextcloud: root.view?.nextcloud ?? null
            linemode: root.view?.linemode ?? "none"
        }
    }

    // A search's state where its rows go: still looking, nothing, or why.
    Label {
        readonly property var s: root.view?.search ?? null
        x: body.x + current.x + (current.width - width) / 2
        y: body.y + Look.space.xxl
        width: Math.min(implicitWidth, current.width - 2 * Look.space.lg)
        visible: s !== null && Files.count === 0 && current.visible
        role: "bodySmall"
        elide: Text.ElideRight
        color: (s?.error ?? "") !== "" ? Theme.error : Theme.outline
        text: !s ? "" : s.running ? "Searching…" : (s.error ?? "") !== "" ? s.error : "Nothing found"
    }

    FilesStatus {
        id: status
        anchors.bottom: carryBar.top
        width: parent.width
        mode: Files.mode
        row: Files.hovered
        showSymlink: root.conf.show_symlink ?? true
        selected: Files.selectedCount
        yanked: root.view?.yanked_count ?? 0
        cut: root.view?.cut ?? false
        tasks: root.view?.tasks ?? 0
        admin: root.view?.remote?.root ?? false
        search: root.view?.search ?? null
        scroll: F.scroll(current.first, current.shown, Files.count)
        cursor: Files.cursor
        count: Files.count
    }
    // A selection's actions in the status line (156): icons only when
    // narrow, none when even those do not fit (the right-click menu has them).
    FilesActionChips {
        x: status.leftEnd + Look.space.sm
        anchors.verticalCenter: status.verticalCenter
        visible: Files.selectedCount > 0 && !root.places && root.pick === null && x + width + Look.space.sm <= status.rightStart
        compact: root.narrow
    }
    FilesCarryBar {
        id: carryBar
        anchors.bottom: pickBar.top
        width: parent.width
        height: FilesBar.carry ? implicitHeight : 0
        visible: FilesBar.carry !== null
        carry: FilesBar.carry
        folder: Files.cwd.startsWith(root.home + "/") ? "~" + Files.cwd.slice(root.home.length) : Files.cwd
    }
    FilesPickBar {
        id: pickBar
        anchors.bottom: parent.bottom
        width: parent.width
        height: root.pick ? implicitHeight : 0
        visible: root.pick !== null
        pick: root.pick
        selected: Files.selectedCount
        home: root.home
        onRun: cmds => Files.run(cmds)
    }

    Surface {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: status.top
        anchors.bottomMargin: Look.space.sm
        visible: FilesKeys.notice !== null
        level: "highest"
        floating: true
        radius: Look.radiusFull
        width: noticeText.implicitWidth + 2 * Look.space.lg
        height: Look.control.sm
        Label {
            id: noticeText
            anchors.centerIn: parent
            role: "bodySmall"
            color: FilesKeys.notice?.level === "error" ? Theme.error : Theme.onSurface
            text: FilesKeys.notice?.text ?? ""
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: root.scrim
        color: Qt.alpha(Theme.scrim, 0.45)
    }
    // A click outside an overlay, a question or an input closes it (Esc).
    MouseArea {
        anchors.fill: parent
        visible: root.scrim || FilesKeys.ask?.kind === "input"
        acceptedButtons: Qt.AllButtons
        onPressed: FilesMouse.dismiss()
        onWheel: w => w.accepted = true
    }
    FilesWhich {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: status.top
        anchors.margins: FilesLook.pad
        visible: FilesKeys.which.length > 0
        pending: FilesKeys.pending
        items: FilesKeys.which
        cursor: FilesLists.whichCursor
    }
    FilesTasksBox {
        anchors.fill: parent
        anchors.leftMargin: Look.space.xxl * 2
        anchors.rightMargin: Look.space.xxl * 2
        anchors.topMargin: FilesLook.bar
        anchors.bottomMargin: FilesLook.bar
        visible: FilesKeys.overlay === "tasks" || FilesKeys.overlay === "inspect"
        tasks: FilesLink.tasks
        cursor: FilesKeys.tasksCursor
        inspect: FilesKeys.overlay === "inspect"
        search: FilesLists.label
    }
    FilesHelpBox {
        id: helpBox
        anchors.fill: parent
        anchors.margins: Look.space.xl
        visible: FilesKeys.overlay === "help"
        keysLayer: FilesKeys.helpLayer
        rows: FilesKeys.overlay === "help" ? FilesKeys.helpRows : []
        cursor: FilesKeys.helpCursor
        search: FilesLists.label
    }
    FilesSettingsBox {
        anchors.fill: parent
        anchors.margins: Look.space.xl
        visible: FilesKeys.overlay === "settings"
        page: FilesLink.settings
        cursor: FilesKeys.helpCursor
        search: FilesLists.label
    }
    Binding {
        target: FilesLists
        property: "helpPage"
        value: helpBox.shown
    }
    FilesSpotBox {
        anchors.centerIn: parent
        width: Math.min(FilesLook.overlayWidth, parent.width - 2 * FilesLook.pad)
        height: Math.min(implicitHeight, parent.height - 2 * FilesLook.bar)
        visible: FilesKeys.overlay === "spot"
        spot: FilesLink.spot
        rows: visible ? FilesKeys.spotRows : []
        cursor: FilesKeys.spotCursor
    }
    // The Nextcloud menu's overlays (174): share options, versions,
    // activity, a conflict.
    FilesNcBox {
        anchors.centerIn: parent
        width: Math.min(FilesLook.overlayWidth, parent.width - 2 * FilesLook.pad)
        height: Math.min(implicitHeight, parent.height - 2 * FilesLook.bar)
        visible: FilesKeys.overlay === "nextcloud" && (FilesNc.panel?.kind ?? "") !== "conflict"
        panel: FilesNc.panel
        cursor: FilesNc.cursor
        sharing: (root.view?.sharing ?? false) && root.conf.sharing !== "shown"
    }
    FilesConflictBox {
        anchors.centerIn: parent
        width: Math.min(FilesLook.overlayWidth * 1.5, parent.width - 2 * FilesLook.pad)
        height: Math.min(implicitHeight, parent.height - 2 * FilesLook.pad)
        visible: FilesKeys.overlay === "nextcloud" && (FilesNc.panel?.kind ?? "") === "conflict"
        panel: FilesNc.panel
        side: FilesNc.side
        sharing: (root.view?.sharing ?? false) && root.conf.sharing !== "shown"
    }
    FilesConfirmBox {
        anchors.centerIn: parent
        width: Math.min(FilesLook.overlayWidth, parent.width - 2 * FilesLook.pad)
        visible: FilesKeys.ask?.kind === "confirm" || FilesKeys.ask?.kind === "pick"
        ask: visible ? FilesKeys.ask : null
        cursor: FilesKeys.askCursor
        search: FilesLists.label
    }
    FilesFuzzyBox {
        anchors.horizontalCenter: parent.horizontalCenter
        y: header.height + Look.space.sm
        width: Math.min(FilesLook.overlayWidth + Look.space.xxl * 4, parent.width - 2 * FilesLook.pad)
        height: Math.min(parent.height - y - FilesLook.bar, FilesLook.bar * 2 + Look.control.md + Look.control.sm * 14)
        visible: FilesKeys.ask?.kind === "fuzzy"
        ask: visible ? FilesKeys.ask : null
        model: FilesKeys.fuzzy
    }
    FilesInputBox {
        readonly property bool hoveredOrigin: FilesKeys.ask?.origin === "hovered"
        visible: FilesKeys.ask?.kind === "input" && !FilesKeys.bar
        ask: FilesKeys.ask
        editor: FilesKeys.editor
        rev: FilesKeys.editorRev
        items: FilesKeys.cmpItems
        itemCursor: FilesKeys.cmpCursor
        choice: FilesKeys.askChoice
        width: hoveredOrigin ? Math.min(current.width, FilesLook.overlayWidth * 0.6) : Math.min(FilesLook.overlayWidth, parent.width - 2 * FilesLook.pad)
        x: hoveredOrigin ? body.x + current.x + FilesLook.cardPad : (parent.width - width) / 2
        y: hoveredOrigin ? Math.min(parent.height - height - FilesLook.bar, body.y + current.bottomOf(Files.cursor) + Look.space.xs) : header.height + Look.space.sm
    }
    // The path bar (Ctrl+L): over the header's crumbs, above the click that
    // closes it.
    FilesInputField {
        readonly property int rev: FilesKeys.editorRev
        visible: FilesKeys.bar
        x: header.fieldX
        y: header.y + (header.height - height) / 2
        width: header.fieldWidth
        height: Look.control[FilesLook.tool]
        radius: Look.radiusFull
        showMode: false
        textRole: "body"
        shown: (rev, FilesKeys.editor?.value ?? "")
        cursor: (rev, FilesKeys.editor?.cursor ?? 0)
        mode: (rev, FilesKeys.editor?.mode ?? "insert")
        selection: (rev, Ed.range(FilesKeys.editor))
    }

    // The right-click menu, over everything.
    FilesMenu {
        anchors.fill: parent
        items: FilesMouse.menuItems
        at: FilesMouse.menu
        cursor: FilesMouse.menuCursor
        subItems: FilesMouse.subItems
        subOpen: FilesMouse.subOpen
        subCursor: FilesMouse.subCursor
    }
    // A toolbar button's tooltip, under it (above it near the foot).
    FilesTip {
        readonly property var t: FilesBar.tip
        readonly property point at: t?.item ? t.item.mapToItem(root, t.item.width / 2, 0) : Qt.point(0, 0)
        readonly property real below: at.y + (t?.item?.height ?? 0) + Look.space.xs
        visible: t !== null && (t.item?.visible ?? false) && FilesMouse.menu === null
        text: t?.text ?? ""
        key: t?.key ?? ""
        x: Math.max(FilesLook.pad, Math.min(root.width - width - FilesLook.pad, at.x - width / 2))
        y: below + height > root.height - Look.space.xs ? at.y - height - Look.space.xs : below
    }
    // A drag drawn in the window itself (the gallery; a real drag's
    // picture is the platform's).
    FilesDragChip {
        visible: (FilesMouse.drag?.shown ?? false) === true
        x: FilesMouse.drag?.x ?? 0
        y: FilesMouse.drag?.y ?? 0
        drag: FilesMouse.drag
    }
    // The mouse's back and forward buttons: yazi's H and L.
    TapHandler {
        acceptedButtons: Qt.BackButton | Qt.ForwardButton
        onTapped: (ev, button) => FilesMouse.history(button === Qt.ForwardButton)
    }
}
