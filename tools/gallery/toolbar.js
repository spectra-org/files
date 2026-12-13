.pragma library

// The gallery's pages of the header's toolbar (156, MS1; mockup
// FilesMouse): the main view with the View menu, the Places popup, a
// selection's chips, New, the settings page, "Move to…" and the 800 px
// window, the window's own controls (179 WC1), the path bar (164: as it opens, narrow with an error, the cd
// prompt's keys). setUp returns the window size, or null for another page.
//   g: {root, files, link, keys, mouse, bar, fake}

const pages = ["FilesToolbar", "FilesPlacesPop", "FilesChips", "FilesNew", "FilesSettings", "FilesCarry", "FilesNarrow", "FilesUndo", "FilesUndoMore", "FilesPathBar", "FilesPathBarNarrow", "FilesCdPaste", "FilesFieldSelect", "FilesWindowControls", "FilesWindowMax"];

const places = [
    {
        n: "Home",
        k: "home",
        sec: "places",
        d: true
    },
    {
        n: "Desktop",
        k: "desktop",
        sec: "places",
        d: true
    },
    {
        n: "Documents",
        k: "documents",
        sec: "places",
        nc: "synced",
        d: true
    },
    {
        n: "Downloads",
        k: "downloads",
        sec: "places",
        d: true
    },
    {
        n: "Pictures",
        k: "pictures",
        sec: "places",
        nc: "conflict",
        d: true
    },
    {
        n: "Trash",
        k: "trash",
        sec: "places",
        d: true
    },
    {
        n: "Projects",
        k: "projects",
        sec: "places",
        d: true
    },
    {
        n: "File system",
        k: "root",
        sec: "devices",
        d: true
    },
    {
        n: "KINGSTON",
        k: "usb",
        sec: "devices",
        d: true,
        out: "eject"
    },
    {
        n: "Backup",
        k: "drive",
        sec: "devices",
        d: true
    },
    {
        n: "me on nas.lan",
        k: "server",
        sec: "network",
        d: true,
        out: "unmount"
    },
    {
        n: "Connect to server…",
        k: "connect",
        sec: "network",
        d: true
    }
];

function row(key, value, set) {
    return {
        key: key,
        value: value,
        set: set
    };
}

const settings = {
    type: "settings",
    file: "/home/me/.config/spectra/files.toml",
    kind: "files.toml",
    nix: true,
    writable: false,
    rows: [row("enable", "true", true), row("icons", "none", false), row("keymap", "2 entries", true), row("mgr.linemode", "\"size\"", true), row("mgr.ratio", "[1,4,3]", false), row("mgr.scrolloff", "5", false), row("mgr.show_hidden", "false", false), row("mgr.show_symlink", "true", false), row("mgr.sort_by", "\"natural\"", true), row("mgr.sort_dir_first", "true", false), row("mgr.sort_reverse", "false", false), row("mgr.sort_sensitive", "false", false), row("modes.sharing", "\"hide\"", false), row("notify.copies", "true", false), row("open", "14 entries", false), row("opener", "none", false), row("places.bookmarks", "none", false), row("places.servers", "1 entry", true), row("tasks.file_workers", "3", false), row("terminal", "[\"foot\"]", true), row("window.close", "\"hide\"", false), row("window.window", "\"float\"", false)]
};

function setUp(name, g) {
    const two = {
        can_back: true,
        tabs: [g.fake.view(g.root.cwd).tabs[0], g.fake.view(g.root.cwd).tabs[2]]
    };
    switch (name) {
    // Without the desktop's title bar (179 WC1): the window's own buttons
    // at the header's end, the path capped; maximized: the restore icon.
    case "FilesWindowControls":
    case "FilesWindowMax":
        g.root.reset(two);
        g.host.ownControls = true;
        g.host.frameless = true;
        g.host.maximized = name === "FilesWindowMax";
        return Qt.size(1200, 720);
    case "FilesToolbar":
        g.root.reset(two);
        g.mouse.openMenu("view", 1184, 44);
        g.mouse.menu = Object.assign({}, g.mouse.menu, {
            right: true
        });
        return Qt.size(1200, 720);
    case "FilesPlacesPop":
        g.root.reset(two);
        g.link.places = places;
        g.mouse.openMenu("placelist", 152, 44);
        g.mouse.menuCursor = 5;
        return Qt.size(1200, 720);
    case "FilesChips":
        g.root.reset(Object.assign({}, two, {
            cursor: 6,
            selected: [3, 5, 6],
            selected_count: 3,
            yanked: [],
            yanked_count: 0
        }));
        return Qt.size(1200, 520);
    case "FilesNew":
        g.root.reset(Object.assign({}, two, {
            tasks: 2
        }));
        g.mouse.openMenu("new", 1104, 44);
        g.mouse.menu = Object.assign({}, g.mouse.menu, {
            right: true
        });
        return Qt.size(1200, 520);
    case "FilesSettings":
        g.root.reset(two);
        g.link.settings = settings;
        g.keys.helpCursor = 3;
        g.keys.overlay = "settings";
        return Qt.size(1200, 720);
    case "FilesCarry":
        g.root.reset(Object.assign({}, two, {
            cwd: g.root.cwd,
            carry: {
                copy: false,
                count: 3,
                name: ""
            },
            yanked: [],
            yanked_count: 0
        }));
        return Qt.size(1200, 520);
    case "FilesNarrow":
        g.root.reset(two);
        g.mouse.openMenu("more", 784, 44);
        g.mouse.menu = Object.assign({}, g.mouse.menu, {
            right: true
        });
        return Qt.size(800, 600);
    case "FilesUndo":
        // Undo (153): the empty space's menu, the cursor on Undo: its tooltip
        // names the operation.
        g.root.reset(Object.assign({}, two, {
            undo: "rename of beach-sunset.jpg → beach.jpg",
            redo: "copy of 3 files → raw"
        }));
        g.mouse.openMenu("empty", 330, 330);
        g.mouse.menuCursor = 4;
        return Qt.size(1200, 720);
    case "FilesUndoMore":
        // ⋯ with Undo on top, Redo dimmed: nothing to redo.
        g.root.reset(Object.assign({}, two, {
            undo: "trash of 3 files"
        }));
        g.mouse.openMenu("more", 1184, 44);
        g.mouse.menu = Object.assign({}, g.mouse.menu, {
            right: true
        });
        g.mouse.menuCursor = 0;
        return Qt.size(1200, 720);
    case "FilesPathBar":
        // Ctrl+L: the folder's full path, all selected (a paste replaces it).
        g.root.reset(two);
        g.link.asked(bar("/home/me/Pictures/Holiday 2026", true));
        return Qt.size(1200, 520);
    case "FilesPathBarNarrow":
        // Below 880 px the field takes the crumbs' room; a path that is not
        // there: the error, the field open with the text.
        g.root.reset(two);
        g.link.asked(bar("~/Pictures/Holidy/beach.jpg", false));
        g.keys.say("error", "Not found: ~/Pictures/Holidy/beach.jpg");
        return Qt.size(800, 520);
    case "FilesFieldSelect":
        // A word selected in the bar (a double click, Ctrl+Shift+Left):
        // typing or a paste replaces it, Ctrl+C copies it.
        g.root.reset(two);
        g.link.asked(bar("/home/me/Pictures/Holiday 2026", false));
        g.mouse.word(12);
        return Qt.size(1200, 520);
    case "FilesCdPaste":
        // g Space: a pasted path, its keys (Tab, Ctrl+V, Enter).
        g.root.reset(two);
        g.link.asked({
            kind: "input",
            id: 9,
            title: "Change directory:",
            value: "/srv/media/photos/2026",
            cursor: 21,
            origin: "top",
            complete: "folders"
        });
        return Qt.size(1200, 520);
    }
    return null;
}

// The path bar's ask as the service sends it (`goto`).
function bar(value, select) {
    return {
        kind: "input",
        id: 8,
        title: "Location:",
        value: value,
        cursor: value.length,
        origin: "bar",
        select: select,
        complete: "folders"
    };
}
