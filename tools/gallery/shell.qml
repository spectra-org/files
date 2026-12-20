import Quickshell
import Quickshell.Io
import QtQuick
import "shell/core"
import "shell/modules/files"
import "shell/designs/minimal/files/window"
import "fake.js" as Fake
import "toolbar.js" as Toolbar
import "phase2.js" as Phase2
import "search.js" as Search
import "groups.js" as Groups
import "pick.js" as Pick
import "archives.js" as Archives
import "phone.js" as Phone
import "nextcloud.js" as Nextcloud
import "ncskip.js" as NcSkip

// The files window off-screen with fake data (render.sh): one page per
// state of mockup FilesApp (153, FM1), each written as a PNG.
ShellRoot {
    id: root

    readonly property string out: Quickshell.env("GALLERY_OUT") || "."
    readonly property string style: Quickshell.env("GALLERY_STYLE") || "filled"
    readonly property string tmp: Quickshell.env("GALLERY_TMP") || "/tmp"
    readonly property string cwd: tmp + "/Pictures/Holiday 2026"
    readonly property var all: ["FilesWindow", "FilesVisual", "FilesTasks", "FilesRename", "FilesHelp", "FilesImage", "FilesWhich", "FilesConfirm", "FilesMarks", "FilesPlaces", "FilesConnect", "FilesPassword", "FilesHostKey", "FilesRemote", "FilesPins", "FilesRoot", "FilesSudo", "FilesShare", "FilesIcons", "FilesHover", "FilesMenu", "FilesDrag"].concat(Toolbar.pages, Phase2.pages, Search.pages, Groups.pages, ["FilesPicker"], Pick.pages, Archives.pages, Phone.pages, Nextcloud.pages, NcSkip.pages)
    readonly property var pages: {
        const want = (Quickshell.env("GALLERY_PAGES") || "").split(",").filter(p => p !== "");
        // FilesStates: every state page.
        // No flatMap: Qt's JS engine lacks it.
        return want.length === 0 ? all : want.reduce((acc, p) => acc.concat(p === "FilesStates" ? all.slice(1) : [p]), []);
    }
    property int index: -1
    property var keymap: ({})

    FileView {
        path: Quickshell.shellDir + "/../files-keys-test/keymap.json"
        blockLoading: true
        onLoaded: root.keymap = JSON.parse(text()).layers
    }

    function reset(o: var): void {
        host.ownControls = false;
        host.frameless = false;
        host.maximized = false;
        FilesLink.live = false;
        FilesLink.keymap = keymap;
        FilesLink.rows = {
            path: cwd,
            rev: 1,
            offset: 0,
            count: Fake.current.length,
            rows: Fake.current
        };
        FilesLink.parent = {
            offset: 0,
            count: Fake.parent.length,
            rows: Fake.parent
        };
        FilesLink.parentCursor = 1;
        FilesLink.tasks = [];
        FilesLink.preview = null;
        Files.seq = 0;
        FilesLink.view = Fake.view(cwd, o ?? {});
        FilesKeys.ask = null;
        FilesKeys.editor = null;
        FilesKeys.notice = null;
        FilesKeys.overlay = "";
        FilesKeys.pending = [];
        FilesMouse.hot = "";
        FilesMouse.menu = null;
        FilesMouse.subOpen = -1;
        FilesMouse.subCursor = -1;
        FilesNc.panel = null;
        FilesKeys.notice = null;
        FilesMouse.drag = null;
        FilesBar.tip = null;
        FilesLink.places = [];
        FilesLink.settings = null;
        FilesLink.spot = null;
    }

    // A listing at `cwd` with the cursor on `cursor`; `o`: view fields.
    function show(cwd: string, rows: var, cursor: int, o: var): void {
        FilesLink.rows = {
            path: cwd,
            rev: 2,
            offset: 0,
            count: rows.length,
            rows: rows
        };
        FilesLink.view = Fake.view(cwd, Object.assign({
            rev: 2,
            cursor: cursor,
            count: rows.length,
            yanked: [],
            yanked_count: 0
        }, o));
    }

    // Each page: the window size and what it sets.
    function setUp(name: string): size {
        const g = {
            root: root,
            link: FilesLink,
            keys: FilesKeys,
            mouse: FilesMouse,
            fake: Fake,
            nc: FilesNc,
            host: host
        };
        const paged = Toolbar.setUp(name, g) ?? Phase2.setUp(name, g) ?? Search.setUp(name, g) ?? Groups.setUp(name, g) ?? Pick.setUp(name, g) ?? Archives.setUp(name, g) ?? Phone.setUp(name, g) ?? Nextcloud.setUp(name, g) ?? NcSkip.setUp(name, g);
        if (paged !== null)
            return paged;
        const small = Qt.size(680, 440);
        const one = {
            tabs: [Fake.view(cwd).tabs[0]]
        };
        switch (name) {
        case "FilesWindow":
            reset({});
            return Qt.size(1200, 720);
        case "FilesShare":
            // A screen share (155 round 3): names and columns as they are, the
            // preview not rendered at all (the calendar's "hidden").
            reset({
                sharing: true,
                share_known: true
            });
            return Qt.size(1200, 720);
        case "FilesVisual":
            reset(Object.assign({}, one, {
                cursor: 6,
                mode: "select",
                anchor: 3,
                selected: [3, 4, 5, 6],
                selected_count: 4,
                yanked: []
            }));
            return small;
        case "FilesTasks":
            reset(Object.assign({}, one, {
                tasks: 2
            }));
            FilesLink.tasks = Fake.tasks;
            FilesKeys.overlay = "tasks";
            return small;
        case "FilesRename":
            reset(one);
            FilesLink.asked({
                kind: "input",
                id: 1,
                title: "Rename:",
                value: "beach-sunset-2026.jpg",
                cursor: 17,
                origin: "hovered",
                live: false
            });
            return small;
        case "FilesHelp":
            reset(one);
            FilesKeys.helpLayer = "mgr";
            FilesKeys.helpCursor = 20;
            FilesKeys.overlay = "help";
            return small;
        case "FilesImage":
            reset(Object.assign({}, one, {
                yanked: []
            }));
            return small;
        case "FilesWhich":
            reset(one);
            FilesKeys.pending = ["g"];
            return small;
        case "FilesMarks":
            // F2 (YM1): cut rows with the cursor on one (5), one selected
            // (6, the selection wins) and one under the pointer (4).
            reset(Object.assign({}, one, {
                cursor: 5,
                selected: [6],
                selected_count: 1,
                yanked: [4, 5, 6, 7],
                yanked_count: 4,
                cut: true
            }));
            FilesMouse.hot = "current:4";
            return small;
        case "FilesConfirm":
            reset(Object.assign({}, one, {
                selected: [6, 7],
                selected_count: 2,
                yanked: []
            }));
            FilesLink.asked({
                kind: "confirm",
                id: 2,
                title: "Permanently delete 2 selected files?",
                body: "Deleted for good: u can't undo it.",
                lines: ["lighthouse.jpg", "map.pdf"],
                danger: true,
                accept: "Delete"
            });
            return small;
        case "FilesPlaces":
            reset({});
            show("places:", Fake.places.filter(p => !p.hid), 10, {
                places: true,
                tabs: [
                    {
                        name: "Places",
                        cwd: "places:"
                    }
                ]
            });
            FilesLink.preview = {
                path: "places:/KINGSTON",
                kind: "place",
                place: Fake.kingston,
                rows: {
                    rows: Fake.onDrive
                }
            };
            return Qt.size(1200, 720);
        case "FilesConnect":
            reset(one);
            FilesLink.asked({
                kind: "input",
                id: 3,
                title: "Connect to server:",
                body: "sftp smb dav(s) ftp, sftp+sudo:// as root, or a ~/.ssh/config host",
                value: "",
                cursor: 0,
                origin: "top",
                suggest: [
                    {
                        value: "smb://nas.lan/photos",
                        kind: "recent",
                        note: "recent"
                    },
                    {
                        value: "davs://cloud.example.org/remote.php/dav/files/me",
                        kind: "recent",
                        note: "recent"
                    },
                    {
                        value: "pi-garage",
                        kind: "ssh",
                        note: "~/.ssh/config"
                    },
                    {
                        value: "vps",
                        kind: "ssh",
                        note: "~/.ssh/config"
                    }
                ]
            });
            return Qt.size(1200, 720);
        case "FilesPassword":
            reset(one);
            FilesLink.asked({
                kind: "input",
                id: 4,
                title: "Password for me@nas.lan",
                body: "Enter password for nas.lan",
                value: "hunter22",
                cursor: 8,
                origin: "top",
                secret: true,
                choices: ["Forget password immediately", "Remember password until you logout", "Remember forever"],
                choice: 1
            });
            return Qt.size(1200, 720);
        case "FilesHostKey":
            reset(one);
            FilesLink.asked({
                kind: "confirm",
                id: 5,
                title: "The identity of the remote computer (nas.lan) is unknown.",
                body: "",
                lines: ["This happens when you log in to a computer the first time.", "The identity sent by the remote computer is", "ED25519 SHA256:3fQkU1d0Zr9Lw. If you want to be absolutely sure", "it is safe to continue, contact the system administrator."],
                danger: false,
                icon: "key",
                accept: "Log In Anyway",
                cancel: "Cancel Login"
            });
            return Qt.size(1200, 720);
        case "FilesRemote":
            {
                reset(one);
                const dir = tmp + "/gvfs/sftp:host=nas.lan,user=me/srv/media";
                show(dir, Fake.remote, 4, {
                    remote: {
                        scheme: "sftp",
                        host: "nas.lan",
                        preview_max: 67108864
                    },
                    tasks: 1,
                    linemode: "size"
                });
                FilesLink.parent = {
                    offset: 0,
                    count: 3,
                    rows: [Fake.row("backups", "folder"), Fake.row("media", "folder"), Fake.row("shared", "folder")]
                };
                FilesLink.tasks = [Fake.tasks[0]];
                FilesLink.preview = {
                    path: dir + "/big-buck-bunny.mkv",
                    kind: "file",
                    mime: "video/x-matroska",
                    meta: [["Type", "Video"], ["Size", "4.2 GB"], ["Mime", "video/x-matroska"], ["Preview", "not over the network (o opens it)"]]
                };
                return Qt.size(1200, 720);
            }
        case "FilesPins":
            // Network (155 round 3): pins first (filled: in the config), a
            // root server, recent ones; `.` shows the hidden one dimmed.
            reset({});
            show("places:", Fake.places, Fake.places.findIndex(p => p.root), {
                places: true,
                hidden: true,
                tabs: [
                    {
                        name: "Places",
                        cwd: "places:"
                    }
                ]
            });
            FilesLink.preview = {
                path: "places:/nas.lan as root",
                kind: "place",
                place: Fake.rootNas
            };
            return Qt.size(1200, 720);
        case "FilesRoot":
            {
                // A folder opened as root (g r): the red chip and ROOT pill.
                reset(one);
                const dir = tmp + "/spectra-files/root/sftp+sudo:host=nas.lan,user=admin/etc/nginx";
                show(dir, [Fake.row("conf.d", "folder"), Fake.row("sites-enabled", "folder"), Fake.row("mime.types", "text", 5200), Fake.row("nginx.conf", "code", 2900)], 3, {
                    remote: {
                        scheme: "sftp",
                        host: "nas.lan",
                        user: "admin",
                        root: true,
                        preview_max: 67108864
                    },
                    linemode: "permissions"
                });
                FilesLink.parent = {
                    offset: 0,
                    count: 3,
                    rows: [Fake.row("hosts", "text", 220), Fake.row("nginx", "folder"), Fake.row("ssh", "folder")]
                };
                return Qt.size(1200, 720);
            }
        case "FilesSudo":
            reset(one);
            FilesLink.asked({
                kind: "input",
                id: 6,
                title: "sudo password of admin",
                body: "To open nas.lan as root (sudo).",
                value: "hunter22",
                cursor: 8,
                origin: "top",
                secret: true,
                choices: ["Forget password immediately", "Remember password until you logout", "Remember forever"],
                choice: 0
            });
            return Qt.size(1200, 720);
        case "FilesIcons":
            reset(one);
            show(tmp, Fake.home, 0, {});
            FilesLink.parent = {
                offset: 0,
                count: 1,
                rows: [Fake.row("me", "folder", 0, {
                        k: "home"
                    })]
            };
            return Qt.size(1200, 720);
        case "FilesHover":
            // The mouse (153 round 4): the pointer over a row.
            reset(one);
            FilesMouse.hot = "current:5";
            return small;
        case "FilesMenu":
            // A right click on a file: the menu with each item's key.
            reset(Object.assign({}, one, {
                cursor: 5
            }));
            FilesMouse.hot = "current:5";
            FilesMouse.openMenu("files", 330, 230);
            FilesMouse.menuCursor = 3;
            return Qt.size(900, 640);
        case "FilesDrag":
            // Three photos dragged onto the folder "raw".
            reset(Object.assign({}, one, {
                cursor: 6,
                selected: [3, 5, 6],
                selected_count: 3,
                yanked: []
            }));
            FilesMouse.drag = {
                paths: [cwd + "/beach-sunset.jpg", cwd + "/harbour-morning.jpg", cwd + "/lighthouse.jpg"],
                name: "lighthouse.jpg",
                kind: "image",
                over: cwd + "/raw",
                shown: true,
                x: 300,
                y: 70
            };
            return small;
        case "FilesPicker":
            reset(Object.assign({}, one, {
                yanked: [],
                pick: {
                    kind: "open",
                    title: "Upload a photo",
                    accept: "Upload",
                    multiple: true,
                    directory: false,
                    filters: ["Images", "All files"],
                    filter: 0,
                    name: "",
                    app_id: "org.mozilla.firefox"
                }
            }));
            return Qt.size(1000, 608);
        }
        return small;
    }

    function next(): void {
        index++;
        if (index >= pages.length) {
            console.log("GALLERY DONE");
            Qt.quit();
            return;
        }
        win.size = setUp(pages[index]);
        grab.restart();
    }

    // A made-up photo at the hovered file's path (the preview loads it).
    Process {
        id: mkdir
        command: ["mkdir", "-p", root.cwd]
        running: true
        onExited: photo.grabToImage(r => {
            for (const n of ["beach-sunset.jpg", "harbour-morning.jpg", "lighthouse.jpg"])
                r.saveToFile(root.cwd + "/" + n);
            ThemeFile.fake = {
                style: root.style,
                font: "rubik"
            };
            Qt.callLater(root.next);
        })
    }
    // The window the pages draw in; a page sets how the desktop frames it
    // (179 WC1: AppWindow's `ownControls`, `frameless`).
    FloatingWindow {
        id: host
        property bool ownControls: false
        property bool frameless: false
        implicitWidth: 1600
        implicitHeight: 900
        color: Theme.surface

        Item {
            id: photo
            width: 1200
            height: 800
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: Theme.peach
                    }
                    GradientStop {
                        position: 0.48
                        color: Theme.mauve
                    }
                    GradientStop {
                        position: 0.62
                        color: Theme.primaryContainer
                    }
                    GradientStop {
                        position: 1
                        color: Theme.surface
                    }
                }
            }
            Rectangle {
                x: parent.width * 0.39
                y: parent.height * 0.3
                width: parent.width * 0.22
                height: width
                radius: width / 2
                color: Theme.yellow
            }
            Rectangle {
                y: parent.height * 0.56
                width: parent.width
                height: parent.height * 0.44
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: Theme.blue
                    }
                    GradientStop {
                        position: 1
                        color: Theme.surfaceContainerHigh
                    }
                }
            }
        }

        Item {
            id: win
            property size size: Qt.size(1200, 720)
            width: size.width
            height: size.height
            FilesView {
                anchors.fill: parent
                home: root.tmp
            }
        }
        Timer {
            id: grab
            interval: 900
            onTriggered: {
                const path = root.out + "/" + root.pages[root.index] + "-" + root.style + ".png";
                win.grabToImage(r => {
                    r.saveToFile(path);
                    console.log("GALLERY WROTE " + path);
                    root.next();
                });
            }
        }
    }
}
