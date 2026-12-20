.pragma library
.import "nextcloud.js" as Nc

// The gallery's "Don't sync this folder" pages (180, mockup NextcloudSkip
// FM and NS1): the item first in the "Nextcloud ▸" submenu (FM1), its
// confirmation (the copy here to the trash, the files only here), and a
// skipped folder's copy with its "not synced" badge and menu (NS1); Raw is
// skipped in the config. Fake data only. setUp returns the window size, or
// null for another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesNcSkipMenu", "FilesNcSkipConfirm", "FilesNcSkipped", "FilesNcSkippedConfig"];

const T = 1796895600;

function rows(fake) {
    const r = (n, k, s, nc) => fake.row(n, k, s, {
            nc: nc,
            m: T - 3600
        });
    return [r("2025", "folder", 0, "synced"), r("2026", "folder", 0, "synced"), r("Raw", "folder", 0, "skipped"), r("Screenshots", "folder", 0, "synced"), r("Wallpapers", "folder", 0, "skipped"), r("cat.jpg", "image", 2400000, "synced"), r("desk.png", "image", 1800000, "synced"), r("scan-001.pdf", "pdf", 640000, "synced")];
}

function pictures(g, cursor) {
    const dir = g.root.tmp + "/Pictures";
    const list = rows(g.fake);
    g.root.reset({});
    g.root.show(dir, list, cursor, {
        tabs: [
            {
                name: "Pictures",
                cwd: dir
            }
        ],
        nextcloud: {
            folder: "Pictures",
            remote: "/Photos",
            state: "idle",
            last_sync: T - 120,
            emblems: "all",
            activity: true,
            config_skips: ["Raw"]
        },
        conf: Nc.conf(g.fake, "all")
    });
    const up = Nc.home(g.fake);
    g.link.parent = {
        offset: 0,
        count: up.length,
        rows: up
    };
    g.link.parentCursor = 4;
}

function menu(g, cursor) {
    pictures(g, cursor);
    g.mouse.hot = "current:" + cursor;
    g.mouse.openMenu("files", 160, 130 + 32 * cursor);
    g.mouse.subOpen = g.mouse.menuItems.findIndex(i => i.sub !== undefined);
    g.mouse.subCursor = 0;
}

function setUp(name, g) {
    const big = Qt.size(1200, 640);
    switch (name) {
    case "FilesNcSkipMenu":
        menu(g, 3);
        return big;
    case "FilesNcSkipConfirm":
        pictures(g, 3);
        // As the service's skip_preview makes it (manager/nextcloud/skip).
        g.link.asked({
            kind: "confirm",
            id: 3,
            title: "Stop syncing Screenshots?",
            body: "/Photos/Screenshots stays on the server; changes there no longer come here, and changes here no longer go up.",
            lines: ["The copy here (318 files, 1.3 GB) goes to the trash", "3 files changed or new only here stay, not synced"],
            danger: false,
            icon: "cloud_off",
            accept: "Don't sync"
        });
        return big;
    case "FilesNcSkipped":
        menu(g, 4);
        return big;
    case "FilesNcSkippedConfig":
        menu(g, 2);
        return big;
    default:
        return null;
    }
}
