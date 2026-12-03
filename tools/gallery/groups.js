.pragma library

// The gallery's pages of date groups (157, DG2; mockup FilesDateGroups):
// Downloads newest first by birth time with its group labels, the top
// group's label pinned while scrolled, a visual range across two groups,
// the 800 px window and the View menu once a sort was changed here. setUp returns the window size, or null for
// another page.
//   g: {root, link, keys, mouse, fake}

const pages = ["FilesGroups", "FilesGroupsScrolled", "FilesGroupsVisual", "FilesGroupsNarrow", "FilesGroupsView"];

// Local time, seconds.
function at(y, mo, d, h, mi) {
    return Math.floor(new Date(y, mo - 1, d, h, mi).getTime() / 1000);
}

function rows(g) {
    const r = (n, k, s, t) => g.fake.row(n, k, s, {
            b: t,
            m: t
        });
    return [r("invoice-2026-11.pdf", "pdf", 182000, at(2026, 12, 3, 14, 2)), r("spectra-demo.mp4", "video", 48000000, at(2026, 12, 3, 11, 47)), r("Screenshot 2026-12-03 09-12-44.png", "image", 1400000, at(2026, 12, 3, 9, 12)), r("hyprland-0.57.1.tar.gz", "archive", 21000000, at(2026, 12, 2, 22, 31)), r("flight-tickets.pdf", "pdf", 96000, at(2026, 12, 2, 18, 5)), r("IMG_4410.jpg", "image", 3900000, at(2026, 12, 2, 8, 40)), r("nixos-minimal-26.05.iso", "file", 1200000000, at(2026, 12, 1, 10, 15)), r("receipt-ikea.pdf", "pdf", 64000, at(2026, 11, 30, 9, 1)), r("catppuccin-wallpapers", "folder", 0, at(2026, 11, 27, 16, 40)), r("cover-letter.odt", "doc", 38000, at(2026, 11, 25, 20, 12)), r("qml-notes.md", "text", 4200, at(2026, 11, 24, 13, 55)), r("thesis-draft-v3.pdf", "pdf", 2800000, at(2026, 11, 14, 9, 30)), r("mixtape.zip", "archive", 212000000, at(2026, 11, 9, 23, 4)), r("firmware-update.bin", "file", 16000000, at(2026, 10, 21, 17, 20)), r("boarding-pass.pdf", "pdf", 120000, at(2026, 10, 3, 6, 15)), r("tax-return-2025.pdf", "pdf", 640000, at(2025, 4, 2, 11, 10)), r("old-phone-backup.zip", "archive", 3100000000, at(2025, 1, 18, 19, 45))];
}

// As the service sends them for "today" 2026-12-03.
const groups = [
    {
        s: 0,
        l: "Today"
    },
    {
        s: 3,
        l: "Yesterday"
    },
    {
        s: 6,
        l: "This week"
    },
    {
        s: 8,
        l: "Last week"
    },
    {
        s: 11,
        l: "November"
    },
    {
        s: 13,
        l: "October"
    },
    {
        s: 15,
        l: "2025"
    }
];

function show(g, cursor, o) {
    const cwd = "/home/me/Downloads";
    const rs = rows(g);
    g.root.reset({});
    g.root.show(cwd, rs, cursor, Object.assign({
        tabs: [
            {
                name: "Downloads",
                cwd: cwd
            }
        ],
        sort: "btime",
        sort_reverse: true,
        sort_dir_first: false,
        groups: "date",
        linemode: "btime"
    }, o ?? {}));
    g.link.rows = Object.assign({}, g.link.rows, {
        groups: groups
    });
}

function setUp(name, g) {
    switch (name) {
    case "FilesGroups":
        show(g, 4);
        return Qt.size(1200, 720);
    case "FilesGroupsScrolled":
        show(g, 13);
        return Qt.size(1200, 520);
    case "FilesGroupsVisual":
        show(g, 4, {
            mode: "select",
            anchor: 1,
            selected: [1, 2, 3, 4],
            selected_count: 4
        });
        return Qt.size(1200, 520);
    case "FilesGroupsNarrow":
        show(g, 9);
        return Qt.size(800, 600);
    case "FilesGroupsView":
        // A sort changed here (kept): the View menu goes back to the default.
        show(g, 0, {
            sort_kept: true
        });
        g.mouse.openMenu("view", 1184, 44);
        g.mouse.menu = Object.assign({}, g.mouse.menu, {
            right: true
        });
        return Qt.size(1200, 720);
    }
    return null;
}
