pragma Singleton

import Quickshell
import QtQuick
import "../../../core"
import ".."

// The files window's sizes and the per-kind icons and colours (FM1 cards,
// 153), on Look's scale and Theme's roles only.
Singleton {
    readonly property size floatSize: Qt.size(1200, 720)
    // A picker opens smaller than the app (158), then as you left it.
    readonly property size pickSize: Qt.size(1000, 640)
    readonly property real floatShare: 0.8
    readonly property size windowMin: Qt.size(640, 400)
    // The header and the status line.
    readonly property int bar: Look.control.lg
    readonly property int row: Look.control.sm
    readonly property int pad: Look.space.lg
    readonly property int gap: Look.space.md
    readonly property int cardPad: Look.space.sm
    readonly property int cardRadius: Look.radiusNormal
    readonly property int mark: Look.space.xs
    readonly property int pill: Look.space.xl
    readonly property int bar2: Look.space.xs
    // The text preview and permissions: a fixed width font (the system's).
    readonly property string mono: "monospace"
    readonly property int monoSize: Look.type.bodySmall.size
    readonly property int monoLine: Look.space.lg + Look.space.xs
    readonly property int overlayWidth: 560
    readonly property int whichColumns: 3
    // The header's toolbar (156, MS1): its buttons' size (a touch density
    // later switches it to "lg"), the search field, the toolbar's menus,
    // and below `narrow` the parent column hides and the crumbs, search
    // and tabs shorten.
    readonly property string tool: "sm"
    readonly property int searchWidth: 220
    readonly property int menuWidth: 280
    readonly property int narrow: 880
    // Without the desktop's title bar (179 WC1) the path (crumbs and the
    // click beside them, the path bar) stops here so the header keeps a
    // stretch that moves the window.
    readonly property int pathMax: 560
    readonly property int tipDelay: 500

    readonly property var icons: ({
            folder: "folder",
            image: "image",
            video: "movie",
            audio: "audio_file",
            archive: "folder_zip",
            pdf: "picture_as_pdf",
            text: "article",
            code: "code",
            doc: "description",
            font: "font_download",
            exec: "terminal",
            file: "draft",
            // Folders of their own (the service's `fs/icons.rs`) and the
            // rows of Places (155).
            home: "home",
            desktop: "desktop_windows",
            documents: "description",
            downloads: "download",
            music: "library_music",
            pictures: "photo_library",
            videos: "video_library",
            templates: "dashboard_customize",
            public: "folder_shared",
            config: "settings",
            local: "inventory_2",
            cache: "cached",
            keys: "key",
            projects: "code_blocks",
            git: "account_tree",
            packages: "deployed_code",
            build: "construction",
            trash: "delete",
            bookmark: "bookmark",
            root: "storage",
            drive: "hard_drive",
            usb: "usb",
            optical: "album",
            phone: "smartphone",
            camera: "photo_camera",
            server: "dns",
            ssh: "terminal",
            recent: "history",
            connect: "add_link",
            // Places' NEXTCLOUD section (174): the account, a synced folder.
            nextcloud: "cloud",
            ncfolder: "folder"
        })
    // A kind's icon; an unknown kind is a Material Symbols name already
    // (`[icons]` in the config).
    function icon(kind: string): string {
        return icons[kind] ?? (kind !== "" ? kind : "draft");
    }
    // A Nextcloud sync state's glyph and colour (174, NF): the same in the
    // badges, Places and the details.
    function ncGlyph(state: string): string {
        return ({
                synced: "check",
                syncing: "sync",
                pending: "schedule",
                conflict: "priority_high",
                error: "close",
                shared: "share",
                paused: "pause",
                skipped: "cloud_off"
            })[state] ?? "";
    }
    function ncTint(state: string): color {
        switch (state) {
        case "synced":
            return Theme.green;
        case "syncing":
            return Theme.primary;
        case "conflict":
            return Theme.yellow;
        case "error":
            return Theme.error;
        case "shared":
            return Theme.tertiary;
        case "paused":
            return Theme.outline;
        default:
            return Theme.onSurfaceVariant;
        }
    }
    function ncWords(state: string): string {
        return ({
                synced: "Synced",
                syncing: "Syncing",
                pending: "Changed, not synced yet",
                conflict: "Conflict",
                error: "Error",
                paused: "Paused",
                ignored: "Not synced (ignored)",
                skipped: "Not synced: the copy here is yours"
            })[state] ?? "";
    }
    // The badge a row shows under `[nextcloud] emblems` (all | problems |
    // off): shared wins over synced; "problems" leaves synced and paused
    // rows plain; what the official client ignores is always plain (179).
    function ncBadge(row: var, emblems: string): string {
        const s = row?.nc ?? "";
        if (s === "" || s === "ignored" || emblems === "off" || emblems === "")
            return "";
        const shared = row?.ncs === true;
        if (s === "synced" || (s === "paused" && emblems === "problems"))
            return shared ? "shared" : emblems === "all" && s === "synced" ? "synced" : "";
        return s;
    }

    function tint(kind: string): color {
        switch (kind) {
        case "folder":
            return Theme.primary;
        case "image":
            return Theme.yellow;
        case "video":
            return Theme.mauve;
        case "audio":
            return Theme.sky;
        case "archive":
            return Theme.peach;
        case "pdf":
            return Theme.red;
        case "code":
            return Theme.teal;
        case "exec":
            return Theme.green;
        default:
            return Theme.onSurfaceVariant;
        }
    }
}
