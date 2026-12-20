.pragma library

// The gallery's pages of phase 2 (153): the shell prompt (`;`) with the
// files `%s` names, the spot (Tab), the trash view (`g t`), a bulk
// rename's confirm and a picker with an app's options. setUp returns the
// window size, or null for another page.
//   g: {root, files, link, keys, mouse, bar, fake}

const pages = ["FilesShell", "FilesSpot", "FilesTrash", "FilesBulkRename", "FilesChoices"];

function trashRow(n, k, size, sub, dir) {
    return {
        n: n,
        k: k,
        s: size,
        d: dir ?? false,
        sub: sub,
        at: "/home/me/.local/share/Trash/files/" + n,
        m: 1764770000
    };
}

const trash = [trashRow("old-drafts", "folder", 0, "~/Documents · 2026-11-28 09:12", true), trashRow("IMG_2031.jpg", "image", 3400000, "~/Pictures/Phone · 2026-12-02 18:40"), trashRow("IMG_2031.jpg (2)", "image", 2900000, "/run/media/me/KINGSTON/DCIM · 2026-12-03 08:05"), trashRow("invoice-0412.pdf", "pdf", 210000, "~/Downloads · 2026-12-01 11:02"), trashRow("notes-backup.md", "text", 5400, "~/Notes · 2026-11-30 22:17"), trashRow("setup.log", "text", 81000, "/tmp · 2026-12-03 07:55")];

const spot = {
    type: "spot",
    path: "/tmp/Pictures/Holiday 2026/harbour-morning.jpg",
    name: "harbour-morning.jpg",
    kind: "image",
    sections: [
        {
            title: "Base",
            rows: [["Folder", "~/Pictures/Holiday 2026"], ["Size", "3.8 MB (3800000 bytes)"], ["Created", "2026-08-14 07:41:09"], ["Modified", "2026-08-14 07:41:09"], ["Mimetype", "image/jpeg"], ["Permissions", "-rw-r--r--"], ["Owner", "me:users"]]
        }
    ]
};

function setUp(name, g) {
    const one = {
        tabs: [g.fake.view(g.root.cwd).tabs[0]]
    };
    switch (name) {
    case "FilesShell":
        g.root.reset(Object.assign({}, one, {
            cursor: 6,
            selected: [3, 5, 6],
            selected_count: 3,
            yanked: [],
            yanked_count: 0
        }));
        g.link.asked({
            kind: "input",
            id: 11,
            title: "Shell:",
            value: "magick mogrify -resize 50% %s",
            cursor: 29,
            origin: "top",
            live: false,
            hint_empty: "Up: earlier commands",
            hint_percent: "%h → lighthouse.jpg (hovered) · %s → 3 files",
            history: ["du -sh %s", "exiftool %h", "magick mogrify -resize 50% %s"]
        });
        return Qt.size(1000, 560);
    case "FilesSpot":
        g.root.reset(Object.assign({}, one, {
            cursor: 5,
            yanked: []
        }));
        g.link.preview = {
            path: spot.path,
            kind: "image",
            meta: [["Resolution", "4032 × 3024"], ["Camera", "Pixel 8"], ["Exposure", "1/320 s · f/1.7 · ISO 50"]]
        };
        g.link.spot = spot;
        g.keys.spotCursor = 5;
        g.keys.overlay = "spot";
        return Qt.size(1000, 640);
    case "FilesTrash":
        g.root.reset({});
        g.root.show("trash:", trash, 2, {
            trash: true,
            selected: [1, 2],
            selected_count: 2,
            sort: "alphabetical",
            tabs: [
                {
                    name: "Trash",
                    cwd: "trash:"
                }
            ]
        });
        return Qt.size(1200, 560);
    case "FilesBulkRename":
        g.root.reset(Object.assign({}, one, {
            selected: [3, 5, 6],
            selected_count: 3,
            yanked: []
        }));
        g.link.asked({
            kind: "confirm",
            id: 12,
            title: "Rename 3 files?",
            body: "",
            lines: ["beach-sunset.jpg → 2026-08-12 beach.jpg", "harbour-morning.jpg → 2026-08-14 harbour.jpg", "lighthouse.jpg → 2026-08-15 lighthouse.jpg"],
            danger: false,
            icon: "edit",
            accept: "Rename"
        });
        return Qt.size(1000, 560);
    case "FilesChoices":
        g.root.reset(Object.assign({}, one, {
            yanked: [],
            pick: {
                kind: "open",
                title: "Open document",
                accept: "Open",
                multiple: false,
                directory: false,
                filters: ["Documents", "All files"],
                filter: 0,
                name: "",
                app_id: "org.libreoffice.LibreOffice",
                choices: [
                    {
                        id: "ro",
                        label: "Read-only",
                        value: "true"
                    },
                    {
                        id: "enc",
                        label: "Encoding",
                        options: [["utf8", "UTF-8"], ["latin1", "Latin-1"]],
                        value: "utf8"
                    }
                ]
            }
        }));
        return Qt.size(1000, 608);
    }
    return null;
}
