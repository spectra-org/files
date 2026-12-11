.pragma library

// The gallery's Nextcloud pages (174, mockup Nextcloud NF, "What the menu
// opens", NP, NC): the badges on the icons (NF1) and `emblems =
// "problems"` (NF3's behaviour), the "Nextcloud ▸" submenu, a conflict's
// menu, the toast, Share options, Versions, Activity, a conflict, Places'
// NEXTCLOUD section and the account's WebDAV with "Sync this folder…".
// Fake data only (alice on cloud.example.org, bob). setUp returns the
// window size, or null for another page.
//   g: {root, link, keys, mouse, fake}; g.nc: FilesNc

const pages = ["FilesNcEmblems", "FilesNcHome", "FilesNcRootMenu", "FilesNcProblems", "FilesNcFailed", "FilesNcMenu", "FilesNcConflictMenu", "FilesNcToast", "FilesNcShare", "FilesNcShareShared", "FilesNcVersions", "FilesNcActivity", "FilesNcConflict", "FilesNcPlaces", "FilesNcServer", "FilesNcClient", "FilesNcClientMenu"];

const T = 1796895600;

function rows(fake) {
    const r = (n, k, s, nc, more) => fake.row(n, k, s, Object.assign({
            nc: nc,
            m: T - 3600
        }, more ?? {}));
    return [r("Invoices", "folder", 0, "synced"), r("Notes", "folder", 0, "syncing"), r("Shared with Bob", "folder", 0, "synced", {
            ncs: true
        }), r("budget.ods", "doc", 24000, "conflict"), r("budget (conflicted copy 2026-12-10 101512).ods", "doc", 23000, "conflict"), r("draft.md", "text", 3000, "pending"), r("report-2026.odt", "doc", 88000, "synced", {
            ncs: true
        }), r("scan:aux.pdf", "pdf", 1200000, "error"), r("thesis.pdf", "pdf", 4100000, "synced"), r("todo.txt", "text", 1000, "synced")];
}

function nc(emblems, more) {
    return Object.assign({
        folder: "Documents",
        remote: "/Documents",
        state: "conflict",
        last_sync: T - 120,
        conflicts: 2,
        emblems: emblems,
        activity: true
    }, more ?? {});
}

// Home's folders as the service lists them: the synced ones (Documents,
// Pictures) carry their pair's state on their own row.
function home(fake) {
    const r = (n, k, nc) => fake.row(n, "folder", 0, nc ? {
            k: k,
            nc: nc
        } : {
            k: k
        });
    return [r("Desktop", "desktop"), r("Documents", "documents", "conflict"), r("Downloads", "downloads"), r("Music", "music"), r("Pictures", "pictures", "synced"), r("Videos", "videos")];
}

// The view's settings with `[nextcloud] emblems`.
function conf(fake, emblems) {
    return Object.assign({}, fake.view("", {}).conf, {
        nc_emblems: emblems
    });
}

function docs(g, emblems, cursor, more, list) {
    const dir = g.root.tmp + "/Documents";
    list = list ?? rows(g.fake);
    g.root.reset({});
    g.root.show(dir, list, cursor, Object.assign({
        tabs: [
            {
                name: "Documents",
                cwd: dir
            }
        ],
        nextcloud: nc(emblems),
        conf: conf(g.fake, emblems)
    }, more ?? {}));
    // The parent column: home, Documents' own row with its state.
    const up = home(g.fake);
    g.link.parent = {
        offset: 0,
        count: up.length,
        rows: up
    };
    g.link.parentCursor = 1;
    // A fixed clock: "Synced 2 min ago".
    return dir;
}

const shares = [
    {
        id: "12",
        kind: "link",
        url: "https://cloud.example.org/s/Xk3pQ",
        edit: false,
        expires: "2027-01-10",
        password: false
    },
    {
        id: "13",
        kind: "user",
        with: "Bob Example",
        edit: true,
        password: false
    }
];

function panel(kind, more) {
    return Object.assign({
        type: "nextcloud",
        kind: kind,
        name: "report-2026.odt",
        remote: "/Documents/report-2026.odt",
        host: "cloud.example.org",
        busy: false
    }, more ?? {});
}

function setUp(name, g) {
    const big = Qt.size(1200, 640);
    switch (name) {
    case "FilesNcEmblems":
        docs(g, "all", 6);
        return big;
    case "FilesNcHome":
        {
            // Home, outside every pair: the synced folders' own rows.
            const list = home(g.fake);
            g.root.reset({});
            const dir = g.root.tmp + "/alice";
            g.root.show(dir, list, 1, {
                tabs: [
                    {
                        name: "Home",
                        cwd: dir
                    }
                ],
                conf: conf(g.fake, "all")
            });
            return big;
        }
    case "FilesNcRootMenu":
        {
            // Home: Documents' own row (outside its pair) has the
            // pair's Nextcloud menu (the view's `nc_roots`).
            const list = home(g.fake);
            g.root.reset({});
            const dir = g.root.tmp + "/alice";
            g.root.show(dir, list, 1, {
                tabs: [
                    {
                        name: "Home",
                        cwd: dir
                    }
                ],
                conf: conf(g.fake, "all"),
                nc_roots: [
                    {
                        name: "Documents",
                        paused: false,
                        activity: true
                    },
                    {
                        name: "Pictures",
                        paused: false,
                        activity: true
                    }
                ]
            });
            g.mouse.hot = "current:1";
            g.mouse.openMenu("files", 420, 120);
            g.mouse.subOpen = g.mouse.menuItems.findIndex(i => i.sub !== undefined);
            g.mouse.subCursor = 0;
            return big;
        }
    case "FilesNcProblems":
        docs(g, "problems", 7);
        return big;
    case "FilesNcFailed":
        // A failed synced folder: the chip says why (the service's reason).
        docs(g, "all", 7, {
            nextcloud: nc("all", {
                state: "error",
                reason: "The server can't deliver one file: Pertam-12345d60133.vx2 (it may be missing on the server)"
            })
        });
        return big;
    case "FilesNcClient":
    case "FilesNcClientMenu":
        {
            // The official desktop client (179): its statuses as badges, no
            // chip (HC3), and its menu verbatim (OM1).
            docs(g, "all", 6, {
                nextcloud: client()
            }, clientRows(g.fake));
            const up = home(g.fake);
            up[1].nc = "synced";
            up[4].nc = "";
            g.link.parent = Object.assign({}, g.link.parent, {
                rows: up
            });
            if (name === "FilesNcClientMenu") {
                g.mouse.hot = "current:6";
                g.mouse.openMenu("files", 420, 250);
                g.mouse.subOpen = g.mouse.menuItems.findIndex(i => i.sub !== undefined);
                g.mouse.subCursor = 0;
            }
            return big;
        }
    case "FilesNcMenu":
        docs(g, "all", 6);
        g.mouse.hot = "current:6";
        g.mouse.openMenu("files", 420, 250);
        g.mouse.subOpen = g.mouse.menuItems.findIndex(i => i.sub !== undefined);
        g.mouse.subCursor = 0;
        return big;
    case "FilesNcConflictMenu":
        docs(g, "all", 4);
        g.mouse.hot = "current:4";
        g.mouse.openMenu("files", 420, 200);
        g.mouse.menuCursor = 1;
        return big;
    case "FilesNcToast":
        docs(g, "all", 6);
        g.keys.say("info", "Share link copied");
        return big;
    case "FilesNcShare":
    case "FilesNcShareShared":
        docs(g, "all", 6, name === "FilesNcShareShared" ? {
            sharing: true,
            share_known: true
        } : {});
        g.nc.panel = panel("share", {
            shares: shares
        });
        g.nc.cursor = 0;
        g.keys.overlay = "nextcloud";
        return big;
    case "FilesNcVersions":
        docs(g, "all", 6);
        g.nc.panel = panel("versions", {
            versions: [
                {
                    id: "",
                    mtime: T - 3000,
                    size: 88000,
                    author: "alice",
                    current: true
                },
                {
                    id: "1796890320",
                    mtime: T - 8280,
                    size: 86000,
                    author: "bob",
                    current: false
                },
                {
                    id: "1796837700",
                    mtime: T - 60900,
                    size: 80000,
                    author: "alice",
                    current: false
                },
                {
                    id: "1796461320",
                    mtime: T - 437280,
                    size: 61000,
                    author: "alice",
                    current: false
                }
            ]
        });
        g.nc.cursor = 1;
        g.keys.overlay = "nextcloud";
        return big;
    case "FilesNcActivity":
        docs(g, "all", 6);
        g.nc.panel = panel("activity", {
            activity: [
                {
                    kind: "file_changed",
                    subject: "You changed report-2026.odt",
                    user: "alice",
                    time: "2026-12-10T09:40:00"
                },
                {
                    kind: "file_changed",
                    subject: "Bob changed report-2026.odt",
                    user: "bob",
                    time: "2026-12-10T08:12:00"
                },
                {
                    kind: "shared_link_self",
                    subject: "You shared report-2026.odt by public link",
                    user: "alice",
                    time: "2026-12-09T18:01:00"
                },
                {
                    kind: "file_created",
                    subject: "You created report-2026.odt",
                    user: "alice",
                    time: "2026-11-28T10:00:00"
                }
            ]
        });
        g.nc.cursor = 0;
        g.keys.overlay = "nextcloud";
        return big;
    case "FilesNcConflict":
        {
            const dir = docs(g, "all", 3);
            const side = (n, s, m, lines) => ({
                        name: n,
                        path: dir + "/" + n,
                        size: s,
                        mtime: m,
                        lines: lines,
                        kind: "text"
                    });
            g.nc.panel = panel("conflict", {
                name: "budget.ods",
                remote: "/Documents/budget.ods",
                conflict: {
                    mine: side("budget (conflicted copy 2026-12-10 101512).ods", 24000, T - 60, ["Rent ........ 1200", "Food ........ 450", "Bike repair . 180", "Internet .... 45", "Savings ..... 300"]),
                    theirs: side("budget.ods", 23000, T - 180, ["Rent ........ 1200", "Food ........ 480", "Internet .... 45", "Savings ..... 300"]),
                    index: 1,
                    total: 2,
                    folder: "~/Documents",
                    kind: "conflict"
                }
            });
            g.nc.side = "mine";
            g.keys.overlay = "nextcloud";
            return big;
        }
    case "FilesNcPlaces":
        {
            const p = (n, k, sec, sub, more) => Object.assign({
                    n: n,
                    k: k,
                    d: true,
                    sec: sec,
                    sub: sub
                }, more ?? {});
            const list = [p("Home", "home", "places", "~"), p("Documents", "documents", "places", "~/Documents · synced", {
                    nc: "synced"
                }), p("Downloads", "downloads", "places", "~/Downloads"), p("Pictures", "pictures", "places", "~/Pictures · conflicts", {
                    nc: "conflict"
                }), p("Trash", "trash", "places", "3 items"), p("alice@cloud.example.org", "nextcloud", "nextcloud", "davs · connected", {
                    u: 0.38,
                    out: "unmount"
                }), p("Music", "ncfolder", "nextcloud", "~/Music · syncing", {
                    nc: "syncing"
                }), p("Videos", "ncfolder", "nextcloud", "~/Videos · paused", {
                    nc: "paused"
                }), p("File system", "root", "devices", "/"), p("nas", "server", "network", "sftp")];
            g.root.reset({});
            g.root.show("places:", list, 5, {
                places: true,
                tabs: [
                    {
                        name: "Places",
                        cwd: "places:"
                    }
                ]
            });
            g.link.preview = {
                path: "places:/alice@cloud.example.org",
                kind: "place",
                place: {
                    section: "nextcloud",
                    kind: "nextcloud",
                    name: "alice@cloud.example.org",
                    detail: "davs · connected",
                    uri: "davs://alice@cloud.example.org/remote.php/dav/files/alice/",
                    fs: "davs",
                    size: 107374182400,
                    free: 66571993088,
                    mounted: true,
                    can_unmount: true
                },
                rows: {
                    rows: [g.fake.row("Archive", "folder"), g.fake.row("Documents", "folder", 0, {
                            nc: "synced"
                        }), g.fake.row("Photos", "folder", 0, {
                            nc: "conflict"
                        }), g.fake.row("Talk", "folder")]
                }
            };
            return big;
        }
    case "FilesNcServer":
        {
            const dir = g.root.tmp + "/gvfs/dav:host=cloud.example.org,ssl=true,user=alice,prefix=%2Fremote.php%2Fdav%2Ffiles%2Falice";
            const f = (n, k, s, more) => g.fake.row(n, k, s, more);
            const list = [f("Archive", "folder"), f("Documents", "folder", 0, {
                    nc: "synced"
                }), f("Music", "folder", 0, {
                    nc: "syncing"
                }), f("Photos", "folder", 0, {
                    nc: "conflict"
                }), f("Projects", "folder"), f("Talk", "folder"), f("Notes.md", "text", 2100), f("Nextcloud Manual.pdf", "pdf", 4600000)];
            g.root.reset({});
            g.root.show(dir, list, 0, {
                tabs: [
                    {
                        name: "alice",
                        cwd: dir
                    }
                ],
                remote: {
                    scheme: "davs",
                    host: "cloud.example.org",
                    preview_max: 67108864
                },
                nextcloud: {
                    remote: "/",
                    emblems: "all",
                    activity: true,
                    server: true,
                    synced: [["/Documents", "~/Documents"], ["/Music", "~/Music"], ["/Photos", "~/Pictures"]]
                }
            });
            g.mouse.hot = "current:0";
            g.mouse.openMenu("files", 420, 150);
            g.mouse.subOpen = g.mouse.menuItems.findIndex(i => i.sub !== undefined);
            g.mouse.subCursor = 0;
            return big;
        }
    }
    return null;
}

// The official client's view (179): no pair, no server path; the menu it
// sent for report-2026.odt (VFS on, so the last two appear).
function client() {
    const items = [["SHARE", "Share options"], ["ACTIVITY", "Activity"], ["COPY_PRIVATE_LINK", "Copy internal link"], ["OPEN_PRIVATE_LINK", "Open in browser"], ["LOCK_FILE", "Lock file"], ["EDIT", "Edit"], ["MAKE_AVAILABLE_LOCALLY", "Make always available locally"], ["MAKE_ONLINE_ONLY", "Free up local space"]];
    return {
        folder: "Documents",
        remote: "",
        state: "synced",
        emblems: "all",
        client: true,
        menu_for: "report-2026.odt",
        menu: items.map(([c, t]) => ({
                    command: c,
                    text: t
                }))
    };
}

// The rows as the client says them: no pending or conflict state (a
// conflict copy is an error), what it leaves out is plain.
function clientRows(fake) {
    const map = {
        conflict: "error",
        pending: "syncing"
    };
    return rows(fake).map(r => Object.assign(r, {
            nc: map[r.nc] ?? r.nc
        })).concat([fake.row("~lock.report-2026.odt#", "text", 100, {
            nc: "ignored",
            m: T - 60
        })]);
}
