.pragma library

// The gallery's pages of search and jumps (153 phase 2): a name search
// (`s`) streaming, a content search (`S`) with its matching lines, its
// field's menu, the zoxide (`Z`) and file (`z`) fuzzy lists. setUp
// returns the window size, or null for another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesSearch", "FilesSearchContent", "FilesSearchMenu", "FilesZoxide", "FilesFzf"];

function names(g) {
    const r = g.fake.row;
    return [r("edits", "folder"), r("edits/beach-sunset-crop.jpg", "image", 2100000), r("edits/beach-sunset-warm.jpg", "image", 2300000), r("raw/beach-sunset.cr3", "file", 31000000), r("beach-sunset.jpg", "image", 4100000), r("videos/beach-sunset-timelapse.mp4", "video", 142000000)];
}

function contents(g) {
    const r = g.fake.row;
    return [r("notes.md", "text", 2300, {
            h: "3: Sunset at the beach on day two, golden hour around 20:40"
        }), r("packing-list.txt", "text", 612, {
            h: "12: sunscreen, beach towel, sunset filter for the camera"
        }), r("edits/README.md", "text", 940, {
            h: "1: Edits of the beach sunset series (warm and crop)"
        }), r("raw/sidecar/beach-sunset.xmp", "code", 4200, {
            h: "27: <dc:description>Beach sunset, Holiday 2026</dc:description>"
        })];
}

// The fuzzy model as FilesKeys fills it from an ask and its `ask_more`.
function fuzzy(g, ask, more, query, cursor) {
    g.link.asked(ask);
    g.link.askMore({
        id: ask.id,
        items: more,
        done: true
    });
    g.keys.fuzzy.setQuery(query);
    g.keys.fuzzy.cursor = cursor;
}

function setUp(name, g) {
    const cwd = g.root.cwd;
    const home = g.root.tmp;
    switch (name) {
    case "FilesSearch":
        g.root.reset({});
        g.root.show(cwd, names(g), 4, {
            search: {
                via: "fd",
                subject: "sunset",
                running: true
            }
        });
        return Qt.size(1200, 720);
    case "FilesSearchContent":
        g.root.reset({});
        g.root.show(cwd, contents(g), 0, {
            search: {
                via: "rg",
                subject: "sunset",
                running: false
            }
        });
        return Qt.size(1200, 720);
    case "FilesSearchMenu":
        g.root.reset({});
        g.root.show(cwd, names(g), 4, {
            search: {
                via: "fd",
                subject: "sunset",
                running: false
            }
        });
        g.mouse.openMenu("search", 700, 44);
        return Qt.size(1200, 720);
    case "FilesZoxide":
        g.root.reset({});
        fuzzy(g, {
            kind: "fuzzy",
            id: 50,
            title: "Jump with zoxide",
            items: [home + "/Projects/spectra-org/shell", home + "/Projects/spectra-org/files", home + "/Pictures/Holiday 2026/edits"],
            done: false
        }, [home + "/Projects/spectra-org/kit", home + "/Downloads", "/etc/nixos", home + "/.config/hypr", home + "/Projects/spectra-org/music", home + "/Documents/taxes/2026", "/srv/media/photos"], "spo", 1);
        return Qt.size(1200, 720);
    case "FilesFzf":
        g.root.reset({});
        fuzzy(g, {
            kind: "fuzzy",
            id: 51,
            title: "Jump to a file or folder",
            base: cwd,
            items: ["edits/", "edits/beach-sunset-crop.jpg", "edits/beach-sunset-warm.jpg", "edits/README.md"],
            done: false
        }, ["raw/", "raw/beach-sunset.cr3", "raw/harbour-morning.cr3", "raw/sidecar/", "raw/sidecar/beach-sunset.xmp", "videos/", "videos/beach-sunset-timelapse.mp4", "beach-sunset.jpg", "harbour-morning.jpg", "lighthouse.jpg", "map.pdf", "notes.md", "packing-list.txt", "route.gpx"], "bsun", 0);
        return Qt.size(1200, 720);
    }
    return null;
}
