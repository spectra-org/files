.pragma library

// The gallery's made-up folder: mockup FilesApp's ~/Pictures/Holiday 2026,
// the cursor on beach-sunset.jpg.

const T = 1786700000;
function row(n, k, s, extra) {
    return Object.assign({
        n: n,
        k: k,
        s: s ?? 0,
        m: T,
        b: T,
        p: k === "folder" ? 0o40755 : 0o100644,
        o: "me",
        g: "users"
    }, k === "folder" ? {
        d: true
    } : {}, extra ?? {});
}

const parent = [row("Family", "folder"), row("Holiday 2026", "folder"), row("Scans", "folder"), row("Screenshots", "folder"), row("Wallpapers", "folder"), row("avatar.png", "image", 182000)];

const current = [row("edits", "folder"), row("raw", "folder"), row("videos", "folder"), row("beach-sunset.jpg", "image", 4100000), row("clips.zip", "archive", 318000000), row("harbour-morning.jpg", "image", 3800000), row("lighthouse.jpg", "image", 5200000), row("map.pdf", "pdf", 1200000), row("notes.md", "text", 2300), row("packing-list.txt", "text", 612), row("route.gpx", "file", 88000), row("timelapse.mp4", "video", 142000000), row("voice-memo.m4a", "audio", 3100000)];

function view(cwd, o) {
    return Object.assign({
        type: "view",
        ack: 0,
        tabs: [
            {
                name: "Holiday 2026",
                cwd: cwd
            },
            {
                name: "shell",
                cwd: "/home/me/shell"
            },
            {
                name: "Downloads",
                cwd: "/home/me/Downloads"
            }
        ],
        tab: 0,
        cwd: cwd,
        rev: 1,
        cursor: 3,
        count: current.length,
        mode: "normal",
        selected: [],
        selected_count: 0,
        yanked: [5],
        yanked_count: 1,
        cut: false,
        filter: "",
        find: "",
        sort: "alphabetical",
        sort_reverse: false,
        linemode: "none",
        hidden: false,
        tasks: 0,
        progress: 0,
        sharing: false,
        conf: {
            ratio: [1, 4, 3],
            scrolloff: 5,
            show_symlink: true,
            window: "float",
            close: "hide",
            sharing: "hide"
        }
    }, o ?? {});
}

const tasks = [
    {
        id: 1,
        kind: "copy",
        title: "Copy clips.zip → Holiday",
        state: "running",
        done_bytes: 134000000,
        total_bytes: 318000000,
        done_files: 0,
        total_files: 1
    },
    {
        id: 2,
        kind: "move",
        title: "Move 3 files → edits",
        state: "waiting",
        done_bytes: 0,
        total_bytes: 0,
        done_files: 0,
        total_files: 3
    },
    {
        id: 3,
        kind: "trash",
        title: "Trash 2 files",
        state: "done",
        done_bytes: 0,
        total_bytes: 0,
        done_files: 2,
        total_files: 2
    }
];

const notes = ["# Holiday 2026", "", "## Days", "- Mon: harbour, the morning light", "- Tue: lighthouse walk (4 km)", "- Wed: beach, sunset at 20:41", "", "## To print", "- beach-sunset.jpg (A3)", "- lighthouse.jpg", "", "```toml", "camera = \"Pixel 9\"", "lens = \"main\"", "```"];

// Places (155, PL3): made-up places, drives and servers.
function place(n, k, sec, sub, extra) {
    return Object.assign({
        n: n,
        k: k,
        d: true,
        sec: sec,
        sub: sub
    }, extra ?? {});
}
const places = [place("Home", "home", "places", "~"), place("Desktop", "desktop", "places", "~/Desktop"), place("Documents", "documents", "places", "~/Documents"), place("Downloads", "downloads", "places", "~/Downloads"), place("Music", "music", "places", "~/Music"), place("Pictures", "pictures", "places", "~/Pictures"), place("Videos", "videos", "places", "~/Videos"), place("Trash", "trash", "places", "12 items"), place("Projects", "bookmark", "places", "~/Projects"), place("File system", "root", "devices", "/"), place("KINGSTON", "usb", "devices", "64 GB", {
        u: 0.33,
        out: "eject"
    }), place("Backup", "drive", "devices", "locked"), place("Pixel 9", "phone", "devices", "256 GB", {
        u: 0.41,
        out: "unmount"
    }), place("me on nas.lan", "server", "network", "sftp · connected", {
        pin: true,
        out: "unmount"
    }), place("nas.lan as root", "server", "network", "sftp · as root", {
        pin: true,
        lock: true,
        root: true
    }), place("backup-box", "server", "network", "sftp", {
        pin: true
    }), place("nas/photos", "recent", "network", "smb · recent"), place("cloud.example.org", "recent", "network", "davs · recent"), place("old-vps", "recent", "network", "sftp · recent", {
        hid: true
    }), place("Connect to server…", "connect", "network", "g n")];

const rootNas = {
    section: "network",
    kind: "server",
    name: "nas.lan as root",
    detail: "sftp · as root",
    uri: "sftp+sudo://admin@nas.lan/",
    can_mount: true,
    pinned: true,
    locked: true,
    root: true
};

const kingston = {
    id: "vol:1234",
    section: "devices",
    kind: "usb",
    name: "KINGSTON",
    detail: "Kingston DataTraveler 3.0",
    path: "/run/media/me/KINGSTON",
    device: "/dev/sdb1",
    fs: "exfat",
    size: 64000000000,
    free: 42900000000,
    mounted: true,
    can_unmount: true,
    can_eject: true,
    removable: true
};

const onDrive = [row("DCIM", "folder"), row("Documents", "folder"), row("Music", "folder"), row("backup-2026.tar", "archive", 2100000000), row("README.txt", "text", 1200)];

// A home with folders of their own icons (the service's fs/icons.rs).
const home = [row("Desktop", "folder", 0, {
        k: "desktop"
    }), row("Documents", "folder", 0, {
        k: "documents"
    }), row("Downloads", "folder", 0, {
        k: "downloads"
    }), row("Music", "folder", 0, {
        k: "music"
    }), row("Pictures", "folder", 0, {
        k: "pictures"
    }), row("Projects", "folder", 0, {
        k: "projects"
    }), row("Public", "folder", 0, {
        k: "public"
    }), row("Templates", "folder", 0, {
        k: "templates"
    }), row("Videos", "folder", 0, {
        k: "videos"
    }), row(".cache", "folder", 0, {
        k: "cache"
    }), row(".config", "folder", 0, {
        k: "config"
    }), row(".git", "folder", 0, {
        k: "git"
    }), row(".local", "folder", 0, {
        k: "local"
    }), row(".ssh", "folder", 0, {
        k: "keys"
    }), row("node_modules", "folder", 0, {
        k: "packages"
    }), row("target", "folder", 0, {
        k: "build"
    }), row("notes.md", "text", 2300)];

// A folder on a server (NW2).
const remote = [row("Films", "folder"), row("Series", "folder"), row("Music", "folder"), row("Photos", "folder"), row("big-buck-bunny.mkv", "video", 4200000000), row("index.txt", "text", 18000), row("poster.jpg", "image", 1100000)];
