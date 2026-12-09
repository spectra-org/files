.pragma library

// The gallery's phone pages (shell decision 170, PF1 and the phone in
// Places): "Send to Pixel 8" in a file's menu, "Send to:" with two phones,
// the task in the tasks box, and the phone's storage folders in Places
// with its menu. setUp returns the window size, or null for another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesPhoneMenu", "FilesPhonePick", "FilesPhoneTask", "FilesPhonePlaces"];

const pixel = {
    id: "a1b2c3",
    name: "Pixel 8",
    kind: "phone"
};
const tab = {
    id: "d4e5f6",
    name: "Galaxy Tab",
    kind: "tablet"
};

function one(g) {
    return {
        tabs: [g.fake.view(g.root.cwd).tabs[0]]
    };
}

const tasks = [
    {
        id: 4,
        kind: "phone",
        title: "Send 3 files to Pixel 8",
        state: "running",
        done_bytes: 0,
        total_bytes: 0,
        done_files: 1,
        total_files: 3
    },
    {
        id: 5,
        kind: "phone",
        title: "Send map.pdf to Galaxy Tab",
        state: "waiting",
        done_bytes: 0,
        total_bytes: 0,
        done_files: 0,
        total_files: 1
    },
    {
        id: 3,
        kind: "phone",
        title: "Send lighthouse.jpg to Pixel 8",
        state: "done",
        done_bytes: 0,
        total_bytes: 0,
        done_files: 1,
        total_files: 1,
        log: ["KDE Connect took 1 file; it does not say when the phone has them"]
    }
];

// Places as the service lists them with Pixel 8 mounted: one row per
// storage folder (Internal storage, SD card).
function places(g) {
    const p = g.fake.places.filter(x => !x.hid && x.k !== "phone");
    const at = p.findIndex(x => x.n === "Backup") + 1;
    const rows = [["Pixel 8 · Internal storage", "KDE Connect"], ["Pixel 8 · SD card", "KDE Connect"]].map(([n, sub]) => ({
                n: n,
                k: "phone",
                d: true,
                sec: "devices",
                sub: sub,
                out: "unmount"
            }));
    return p.slice(0, at).concat(rows, p.slice(at));
}

const internal = {
    id: "phone:a1b2c3:0",
    section: "devices",
    kind: "phone",
    name: "Pixel 8 · Internal storage",
    detail: "KDE Connect",
    path: "/run/user/1000/a1b2c3/storage/emulated/0",
    fs: "sftp",
    mounted: true,
    can_unmount: true
};

const onPhone = ["Alarms", "DCIM", "Documents", "Download", "Movies", "Music", "Pictures", "Recordings"];

function setUp(name, g) {
    switch (name) {
    case "FilesPhoneMenu":
        // Two photos selected, a right click: the phone's own group.
        g.root.reset(Object.assign(one(g), {
            cursor: 5,
            selected: [3, 5],
            selected_count: 2,
            yanked: [],
            phones: [pixel]
        }));
        g.mouse.hot = "current:5";
        g.mouse.openMenu("files", 330, 150);
        g.mouse.menuCursor = g.mouse.menuItems.findIndex(x => x.key === "phone:" + pixel.id);
        return Qt.size(900, 640);
    case "FilesPhonePick":
        // `g s` with two in reach: which one.
        g.root.reset(Object.assign(one(g), {
            cursor: 6,
            phones: [pixel, tab]
        }));
        g.link.asked({
            kind: "pick",
            id: 3,
            title: "Send to:",
            options: [pixel.name, tab.name],
            icon: "smartphone"
        });
        return Qt.size(680, 440);
    case "FilesPhoneTask":
        g.root.reset(Object.assign(one(g), {
            tasks: 2
        }));
        g.link.tasks = tasks;
        g.keys.overlay = "tasks";
        return Qt.size(680, 440);
    case "FilesPhonePlaces":
        g.root.reset({});
        const rows = places(g);
        const i = rows.findIndex(x => x.n === internal.name);
        g.root.show("places:", rows, i, {
            places: true,
            tabs: [
                {
                    name: "Places",
                    cwd: "places:"
                }
            ]
        });
        g.link.preview = {
            path: "places:/" + internal.name,
            kind: "place",
            place: internal,
            rows: {
                rows: onPhone.map(n => g.fake.row(n, "folder"))
            }
        };
        g.mouse.openMenu("places", 300, 300);
        g.mouse.menuCursor = g.mouse.menuItems.findIndex(x => x.key === "unmount");
        return Qt.size(1200, 720);
    }
    return null;
}
