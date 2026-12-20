.pragma library

// The gallery's picker pages (158; mockup FilesPicker PS4 and PO3): a save
// whose file is a row (to save, renamed, cut, saved over an existing file,
// a 640 px window) and an open with three selected ("Open 3") and a folder
// pick ("Select"). setUp returns the window size, or null for another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesPickSave", "FilesPickRename", "FilesPickCut", "FilesPickOver", "FilesPickNarrow", "FilesPickOpen", "FilesPickFolder"];

function saveRow(g, name, extra) {
    return g.fake.row(name, "image", 0, Object.assign({
        sv: true
    }, extra ?? {}));
}

function savePick(dir, name, o) {
    return Object.assign({
        kind: "save",
        title: "Save Image",
        accept: "Save",
        multiple: false,
        directory: false,
        filters: ["PNG image", "JPEG image", "All files"],
        filter: 0,
        name: name,
        app_id: "org.mozilla.firefox",
        saving: [name],
        save_dir: dir
    }, o ?? {});
}

function save(g, name, cursor, o, rowExtra) {
    const cwd = g.root.cwd;
    const rows = [saveRow(g, name, rowExtra)].concat(g.fake.current);
    g.root.reset({});
    g.root.show(cwd, rows, cursor, Object.assign({
        tabs: [g.fake.view(cwd).tabs[0]],
        pick: savePick(cwd, name, o?.pick)
    }, o?.view ?? {}));
}

function open(g, o) {
    const cwd = g.root.cwd;
    g.root.reset({});
    g.root.show(cwd, g.fake.current, 6, Object.assign({
        tabs: [g.fake.view(cwd).tabs[0]],
        pick: Object.assign({
            kind: "open",
            title: "File Upload",
            accept: "",
            multiple: true,
            directory: false,
            filters: ["Images", "All files"],
            filter: 0,
            name: "",
            app_id: "org.mozilla.firefox"
        }, o?.pick ?? {})
    }, o?.view ?? {}));
}

function setUp(name, g) {
    const size = Qt.size(1000, 640);
    switch (name) {
    case "FilesPickSave":
        save(g, "sunset-over-harbour.png", 0);
        return size;
    case "FilesPickRename":
        save(g, "sunset-over-harbour.png", 0);
        g.link.asked({
            kind: "input",
            id: 1,
            title: "Rename:",
            value: "harbour-sunset.png",
            cursor: 14,
            origin: "hovered",
            live: false
        });
        return size;
    case "FilesPickCut":
        // `x` on the row, then on to another row: `p` puts it where you are.
        save(g, "harbour-sunset.png", 1, {
            pick: {
                save_cut: true
            },
            view: {
                yanked: [0],
                yanked_count: 1,
                cut: true
            }
        });
        return size;
    case "FilesPickOver":
        save(g, "harbour-morning.jpg", 6, {
            pick: {
                filter: 1
            }
        }, {
            sub: "replaces the file of this name"
        });
        g.link.asked({
            kind: "confirm",
            id: 2,
            title: "Save over this file?",
            body: "Will overwrite the following file (the old one goes to the trash; u brings it back):",
            lines: [g.root.cwd + "/harbour-morning.jpg"],
            danger: true,
            icon: "save_as",
            accept: "Save over"
        });
        return size;
    case "FilesPickNarrow":
        save(g, "sunset-over-harbour.png", 0);
        return Qt.size(640, 520);
    case "FilesPickOpen":
        open(g, {
            view: {
                selected: [3, 5, 6],
                selected_count: 3
            }
        });
        return size;
    case "FilesPickFolder":
        open(g, {
            pick: {
                title: "Choose a folder to sync",
                app_id: "syncthing",
                multiple: false,
                directory: true,
                filters: []
            },
            view: {
                cursor: 0
            }
        });
        return size;
    }
    return null;
}
