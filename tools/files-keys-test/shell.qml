import Quickshell
import Quickshell.Io
import QtQuick
import "shell/modules/files"
import "shell/modules/files/keys.js" as K
import "shell/modules/files/input.js" as Ed
import "shell/modules/files/lists.js" as L
import "shell/modules/files/mouse.js" as M
import "shell/modules/files/groups.js" as G
import "shell/modules/files/menus.js" as Mn
import "shell/modules/files/nextcloud.js" as Nk
import "shell/modules/files/toolbar.js" as T
import "shell/modules/files/fuzzy.js" as Z
import "shell/designs/minimal/files/files.js" as F

// The files window's key tests (run.sh). Prints "KEYS OK <n>" or "KEYS
// FAIL ..." lines, then quits.
ShellRoot {
    FileView {
        id: table
        path: Quickshell.shellDir + "/keymap.json"
        blockLoading: true
    }

    Component.onCompleted: {
        let n = 0, fails = 0;
        function eq(name, got, want) {
            n++;
            const g = JSON.stringify(got), w = JSON.stringify(want);
            if (g !== w) {
                fails++;
                console.log("KEYS FAIL " + name + ": got " + g + " want " + w);
            }
        }
        const S = Qt.ShiftModifier, C = Qt.ControlModifier, A = Qt.AltModifier;
        const doc = JSON.parse(table.text());

        // yazi's notation.
        eq("j", K.notation(Qt.Key_J, "j", 0), "j");
        eq("G", K.notation(Qt.Key_G, "G", S), "G");
        eq("~", K.notation(Qt.Key_AsciiTilde, "~", S), "~");
        eq("space", K.notation(Qt.Key_Space, " ", 0), "<Space>");
        eq("esc", K.notation(Qt.Key_Escape, "", 0), "<Esc>");
        eq("ctrl+a", K.notation(Qt.Key_A, "\u0001", C), "<C-a>");
        eq("ctrl+shift+a", K.notation(Qt.Key_A, "", C | S), "<C-A>");
        eq("ctrl+-", K.notation(Qt.Key_Minus, "", C), "<C-->");
        eq("shift+enter", K.notation(Qt.Key_Return, "\r", S), "<S-Enter>");
        eq("alt+b", K.notation(Qt.Key_B, "b", A), "<A-b>");
        eq("f1", K.notation(Qt.Key_F1, "", 0), "<F1>");
        eq("super: Hyprland's", K.notation(Qt.Key_E, "e", Qt.MetaModifier), "");

        // Sequences.
        const mgr = doc.layers.mgr;
        eq("g starts", K.find(mgr, ["g"]).more.length > 3, true);
        eq("g g", K.find(mgr, ["g", "g"]).exact.run, ["arrow top"]);
        eq("j", K.find(mgr, ["j"]).exact.run, ["arrow next"]);

        // yazi's arrow and scrolloff.
        eq("next wraps", K.arrow(4, 5, "next", 20), 0);
        eq("prev wraps", K.arrow(0, 5, "prev", 20), 4);
        eq("50% of 20", K.arrow(0, 100, "50%", 20), 10);
        eq("clamped", K.arrow(3, 5, "-100%", 20), 0);
        eq("scrolloff", K.scrollTop(0, 20, 100, 20, 5), 6);

        // The key engine: offline, the table from the fixture.
        FilesLink.live = false;
        FilesLink.keymap = doc.layers;
        FilesLink.rows = {
            path: "/x",
            rev: 1,
            offset: 0,
            count: 5,
            rows: [
                {
                    n: "a"
                },
                {
                    n: "b"
                },
                {
                    n: "c"
                },
                {
                    n: "d"
                },
                {
                    n: "e"
                }
            ]
        };
        FilesLink.view = {
            ack: 0,
            rev: 1,
            cursor: 0,
            selected: [],
            mode: "normal",
            cwd: "/x"
        };
        function key(k, t, m) {
            return FilesKeys.key({
                key: k,
                text: t,
                modifiers: m ?? 0
            });
        }
        key(Qt.Key_J, "j");
        key(Qt.Key_J, "j");
        eq("j j moves at once", Files.cursor, 2);
        eq("seq counts", Files.seq, 2);
        key(Qt.Key_Space, " ");
        eq("space selects and moves", [Files.isSelected(2), Files.cursor], [true, 3]);
        key(Qt.Key_V, "v");
        key(Qt.Key_J, "j");
        eq("visual", [Files.mode, Files.isSelected(4)], ["select", true]);
        key(Qt.Key_Escape, "");
        eq("escape applies", [Files.mode, Files.isSelected(3), Files.isSelected(4)], ["normal", true, true]);
        FilesLink.view = {
            ack: 1,
            rev: 1,
            cursor: 0,
            selected: [],
            mode: "normal",
            cwd: "/x"
        };
        eq("an old view does not move the cursor back", Files.cursor, 4);
        FilesLink.view = {
            ack: Files.seq,
            rev: 1,
            cursor: 1,
            selected: [1],
            mode: "normal",
            cwd: "/x"
        };
        eq("a caught-up view is taken", [Files.cursor, Files.isSelected(4)], [1, false]);
        key(Qt.Key_G, "g");
        eq("g waits", [FilesKeys.pending, FilesKeys.which.length > 3], [["g"], true]);
        key(Qt.Key_G, "g");
        eq("g g", [Files.cursor, FilesKeys.pending], [0, []]);
        key(Qt.Key_W, "w");
        eq("w opens the task manager", FilesKeys.layer, "tasks");
        key(Qt.Key_W, "w");
        key(Qt.Key_AsciiTilde, "~", S);
        eq("~ opens help", [FilesKeys.layer, FilesKeys.helpLayer], ["help", "mgr"]);
        key(Qt.Key_Escape, "");
        eq("esc closes help", FilesKeys.layer, "mgr");

        // The status line: owner and group beside the permissions.
        eq("who", F.who({
            o: "me",
            g: "users"
        }), "me users");
        eq("who without a group", F.who({
            o: "1001"
        }), "1001");
        eq("who, nothing hovered", F.who(null), "");

        // Every list overlay moves like the main view (the `list` layer).
        key(Qt.Key_F1, "");
        const helpN = FilesKeys.helpRows.length;
        eq("a list layer has the list keys too", FilesKeys.bindings("tasks").some(b => b.list && b.run[0] === "arrow bot"), true);
        key(Qt.Key_G, "G", S);
        eq("G in help", FilesKeys.helpCursor, helpN - 1);
        key(Qt.Key_G, "g");
        key(Qt.Key_G, "g");
        eq("g g in help", FilesKeys.helpCursor, 0);
        FilesLists.helpPage = 20;
        key(Qt.Key_D, "", C);
        eq("ctrl+d: half a page", FilesKeys.helpCursor, 10);
        key(Qt.Key_F, "", C);
        eq("ctrl+f: a page", FilesKeys.helpCursor, 30);
        key(Qt.Key_U, "", C);
        key(Qt.Key_B, "", C);
        eq("ctrl+u, ctrl+b", FilesKeys.helpCursor, 0);
        key(Qt.Key_Slash, "/");
        for (const c of "tab")
            key(c.toUpperCase().charCodeAt(0), c);
        eq("/ searches as typed", [FilesLists.typing, L.hit(L.texts("help", FilesKeys.helpRows)[FilesKeys.helpCursor], "tab")], [true, true]);
        key(Qt.Key_Return, "\r");
        const first = FilesKeys.helpCursor;
        key(Qt.Key_N, "n");
        eq("n: the next match", FilesKeys.helpCursor > first && L.hit(L.texts("help", FilesKeys.helpRows)[FilesKeys.helpCursor], "tab"), true);
        key(Qt.Key_N, "N", S);
        eq("N: back", FilesKeys.helpCursor, first);
        key(Qt.Key_Escape, "");
        eq("esc drops the search first", [FilesKeys.layer, FilesLists.query], ["help", ""]);
        key(Qt.Key_Escape, "");
        eq("then closes", FilesKeys.layer, "mgr");

        FilesLink.tasks = [
            {
                id: 1,
                title: "Copy a"
            },
            {
                id: 2,
                title: "Move b"
            },
            {
                id: 3,
                title: "Trash c"
            }
        ];
        key(Qt.Key_W, "w");
        key(Qt.Key_G, "G", S);
        eq("G in tasks", FilesKeys.tasksCursor, 2);
        key(Qt.Key_K, "k");
        key(Qt.Key_G, "g");
        key(Qt.Key_G, "g");
        eq("k, g g in tasks", FilesKeys.tasksCursor, 0);
        key(Qt.Key_Slash, "/");
        key(Qt.Key_M, "m");
        key(Qt.Key_Return, "\r");
        eq("/ in tasks", FilesKeys.tasksCursor, 1);
        key(Qt.Key_W, "w");
        eq("w closes tasks", FilesKeys.layer, "mgr");

        FilesLink.asked({
            kind: "pick",
            id: 4,
            title: "Open with:",
            options: ["nvim", "less", "xdg-open", "vlc", "mpv"]
        });
        key(Qt.Key_G, "G", S);
        eq("G in a pick", FilesKeys.askCursor, 4);
        key(Qt.Key_Slash, "/");
        key(Qt.Key_L, "l");
        key(Qt.Key_Return, "\r");
        eq("/ l in a pick", FilesKeys.askCursor, 1);
        key(Qt.Key_N, "n");
        eq("n in a pick", FilesKeys.askCursor, 3);
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");
        eq("esc cancels the pick", FilesKeys.ask, null);

        FilesLink.asked({
            kind: "confirm",
            id: 5,
            title: "Trash 3 selected files?",
            lines: ["a", "b", "c"]
        });
        key(Qt.Key_G, "G", S);
        eq("G in a confirm", FilesKeys.askCursor, 2);
        key(Qt.Key_N, "n");
        eq("n still cancels a confirm (its layer wins)", FilesKeys.ask, null);

        key(Qt.Key_Comma, ",");
        const sorts = FilesKeys.which.length;
        key(Qt.Key_J, "j");
        key(Qt.Key_J, "j");
        eq("j j in the which popup", [FilesLists.whichCursor, FilesKeys.pending], [1, [","]]);
        key(Qt.Key_K, "k");
        key(Qt.Key_K, "k");
        eq("k wraps in the which popup", FilesLists.whichCursor, sorts - 1);
        const before = Files.seq;
        key(Qt.Key_Return, "\r");
        eq("Enter runs the which row", [FilesKeys.pending, Files.seq], [[], before + 1]);

        // The input line.
        FilesLink.asked({
            kind: "input",
            id: 9,
            title: "Rename:",
            value: "notes.txt",
            cursor: 5,
            origin: "hovered"
        });
        key(Qt.Key_2, "2");
        eq("typed before the extension", FilesKeys.editor.value, "notes2.txt");
        key(Qt.Key_Escape, "");
        key(Qt.Key_0, "0");
        key(Qt.Key_D, "d");
        key(Qt.Key_W, "w");
        eq("d w", FilesKeys.editor.value, ".txt");
        key(Qt.Key_U, "u");
        eq("u undoes", FilesKeys.editor.value, "notes2.txt");
        key(Qt.Key_X, "x");
        eq("x", FilesKeys.editor.value, "otes2.txt");
        key(Qt.Key_Escape, "");
        eq("esc in normal mode cancels", FilesKeys.ask, null);

        // The editor alone.
        const e = Ed.make("hello world", 11);
        Ed.escape(e);
        Ed.run(e, "move bol");
        Ed.run(e, "visual");
        Ed.run(e, "forward --end-of-word");
        Ed.run(e, "casefy upper");
        eq("visual casefy", e.value, "HELLO world");
        Ed.run(e, "move eol");
        Ed.run(e, "delete --cut");
        Ed.run(e, "move bol");
        eq("d 0 from the end", [e.value, e.reg], ["d", "HELLO worl"]);
        Ed.run(e, "paste --before");
        eq("P", e.value, "HELLO world");

        // Places and servers (155): Files' own keys, sent to the service.
        eq("g p", K.find(mgr, ["g", "p"]).exact.run, ["places"]);
        eq("g n", K.find(mgr, ["g", "n"]).exact.run, ["connect"]);
        eq("M", K.find(mgr, ["M"]).exact.run, ["mount"]);
        eq("U", K.find(mgr, ["U"]).exact.run, ["unmount"]);
        eq("E", K.find(mgr, ["E"]).exact.run, ["eject"]);
        eq("R", K.find(mgr, ["R"]).exact.run, ["reconnect"]);
        FilesKeys.ask = null;
        FilesKeys.overlay = "";
        const placesSeq = Files.seq;
        key(Qt.Key_G, "g");
        key(Qt.Key_P, "p");
        key(Qt.Key_G, "g");
        key(Qt.Key_N, "n");
        key(Qt.Key_M, "M", S);
        key(Qt.Key_U, "U", S);
        key(Qt.Key_E, "E", S);
        eq("g p, g n, M, U, E each go to the service", [Files.seq - placesSeq, FilesKeys.pending], [5, []]);

        // Undo and redo (153): vim's u and Ctrl+r; yazi's invert moved to Alt+r.
        eq("u", K.find(mgr, ["u"]).exact.run, ["undo"]);
        eq("Ctrl+r", K.find(mgr, ["<C-r>"]).exact.run, ["redo"]);
        eq("Alt+r inverts", K.find(mgr, ["<A-r>"]).exact.run, ["toggle_all"]);
        const undoSeq = Files.seq;
        key(Qt.Key_U, "u");
        key(Qt.Key_R, "\x12", Qt.ControlModifier);
        eq("u and Ctrl+r go to the service", [Files.seq - undoSeq, FilesKeys.pending], [2, []]);

        // A password: dots, never in the history; the cmp layer moves
        // Nautilus' remember choice; Enter sends it.
        let sent = null;
        FilesKeys.answered.connect(m => sent = m);
        FilesLink.asked({
            kind: "input",
            id: 21,
            title: "Password for me@nas",
            value: "",
            cursor: 0,
            origin: "top",
            secret: true,
            choices: ["Forget password immediately", "Remember password until you logout", "Remember forever"],
            choice: 1
        });
        eq("the remember choices are the cmp layer's", FilesKeys.cmpActive, true);
        key(Qt.Key_P, "p");
        key(Qt.Key_W, "w");
        key(Qt.Key_Down, "");
        key(Qt.Key_Return, "\r");
        eq("Down: remember forever; Enter answers", [sent?.value, sent?.choice, FilesKeys.ask], ["pw", 2, null]);
        eq("a password is not kept in the history", FilesKeys.history["Password for me@nas"], undefined);

        // Connect to server: completions; Tab takes one, Enter connects.
        FilesLink.asked({
            kind: "input",
            id: 22,
            title: "Connect to server:",
            value: "",
            cursor: 0,
            origin: "top",
            suggest: [
                {
                    value: "smb://nas/photos",
                    kind: "recent",
                    note: "recent"
                },
                {
                    value: "pi",
                    kind: "ssh",
                    note: "~/.ssh/config"
                }
            ]
        });
        eq("all completions at first", FilesKeys.cmpItems.length, 2);
        key(Qt.Key_P, "p");
        eq("typing narrows them", FilesKeys.cmpItems.map(x => x.value), ["smb://nas/photos", "pi"]);
        key(Qt.Key_I, "i");
        eq("an exact match is no completion", FilesKeys.cmpItems.length, 0);
        key(Qt.Key_Backspace, "\b");
        key(Qt.Key_Down, "");
        key(Qt.Key_Tab, "\t");
        eq("Tab takes the one under the cursor", FilesKeys.editor.value, "pi");
        key(Qt.Key_Return, "\r");
        eq("Enter connects", [sent?.id, sent?.value, sent?.choice], [22, "pi", undefined]);

        // The mouse (153 round 4): the same commands as the keys.
        const st0 = {
            cursor: 2,
            any: false,
            visual: false
        };
        eq("click moves", M.click(st0, 5, {}), ["arrow 3"]);
        eq("click drops a selection", M.click(Object.assign({}, st0, {
            any: true
        }), 2, {}), ["toggle_all --state=off"]);
        eq("ctrl+click toggles (the first keeps the cursor row)", M.click(st0, 0, {
            ctrl: true
        }), ["toggle --state=on", "arrow -2", "toggle"]);
        eq("shift+click: a range from the cursor", M.click(st0, 4, {
            shift: true
        }), ["visual_mode", "arrow 2", "visual_mode"]);
        eq("click in v applies it first", M.click(Object.assign({}, st0, {
            visual: true
        }), 2, {})[0], "visual_mode");
        eq("band 1..3", M.range(st0, 1, 3, false), ["arrow -1", "visual_mode", "arrow 2", "visual_mode"]);
        eq("quote", M.quote('/a b/"c"\\d'), '"/a b/\\"c\\"\\\\d"');
        eq("drop", M.drop("/x", ["/a b"], "copy"), ['drop "/x" --copy -- "/a b"']);
        eq("drop nothing", M.drop("/x", [], "move"), []);
        eq("how: Qt's action", [M.how(1, false), M.how(2, false), M.how(4, false), M.how(2, true)], ["copy", "move", "link", "copy"]);

        // Date groups (157): label items between rows, never rows.
        const gs = [
            {
                s: 0,
                l: "Today"
            },
            {
                s: 3,
                l: "Yesterday"
            },
            {
                s: 5,
                l: "2025"
            }
        ];
        eq("groups: items are rows and two labels", [G.items(gs, 8), G.items([], 8), G.items(gs, 0)], [10, 8, 0]);
        eq("groups: a row's item", [0, 2, 3, 4, 5, 7].map(i => G.item(gs, i)), [0, 2, 4, 5, 7, 9]);
        eq("groups: label items", [3, 6].map(j => G.at(gs, j).label), ["Yesterday", "2025"]);
        eq("groups: every row once, in order", [...Array(10).keys()].filter(j => G.at(gs, j).label === "").map(j => G.at(gs, j).row), [0, 1, 2, 3, 4, 5, 6, 7]);
        eq("groups: a label gives the row after or before", [G.rowOf(gs, 3, true), G.rowOf(gs, 3, false), G.rowOf(gs, 6, true), G.rowOf(gs, 6, false)], [3, 2, 5, 4]);
        eq("groups: pinned at the top", [0, 2, 3, 4, 6, 7].map(j => G.pinned(gs, j)), ["Today", "Today", "Today", "Yesterday", "Yesterday", "2025"]);
        eq("groups: sizes", [0, 1, 2].map(k => G.size(gs, k, 8)), [3, 2, 3]);
        eq("groups: none", [G.item([], 4), G.at([], 4).row, G.pinned([], 0)], [4, 4, ""]);
        const vg = T.view({
            sort: "btime",
            sort_reverse: true,
            groups: "date",
            sort_kept: false
        }, []);
        eq("View: group by date and the folder's default", [vg.find(x => x.key === "groups").on, vg.find(x => x.key === "groups").run, vg.find(x => x.key === "sortreset").off ?? ""], [true, ["sort --groups=off"], "in use"]);
        eq("View: back to the default once changed", T.view({
            sort: "size",
            sort_kept: true
        }, []).find(x => x.key === "sortreset").run, ["sort --reset"]);
        eq("uri-list", M.uriList(["/a b/é"]), "file:///a%20b/%C3%A9\r\n");
        eq("text of a drag", M.textList(["/a b/é", "/c"]), "/a b/é\n/c");
        eq("paths of a drop", M.pathsOf(["file:///a%20b/%C3%A9", "https://x", "file://host/c"]), ["/a b/é", "/c"]);
        eq("crumbs at home", M.crumbs("/h/me/Pictures", "/h/me").map(c => c.text + ":" + c.path), ["~:/h/me", "Pictures:/h/me/Pictures"]);
        eq("crumbs at /", M.crumbs("/", "/h").map(c => c.path), ["/"]);
        eq("crumbs on a server", M.crumbs("/run/gvfs/sftp:host=nas/srv/a", "", "/srv/a").map(c => c.path), ["/run/gvfs/sftp:host=nas", "/run/gvfs/sftp:host=nas/srv", "/run/gvfs/sftp:host=nas/srv/a"]);
        eq("crumbs at a server's root", M.crumbs("/run/gvfs/sftp:host=nas", "", "/").map(c => c.path), ["/run/gvfs/sftp:host=nas"]);
        eq("parentOf", [M.parentOf("/a/b"), M.parentOf("/a"), M.parentOf("/")], ["/a", "/", "/"]);
        eq("a menu item shows its key", M.hint(mgr, ["yank"]), "y");
        eq("in view at the top: the cursor may be on row 0", M.inView(0, 10, 50, 4, 40), [0, 5]);
        eq("in view in the middle", M.inView(10.5, 10, 50, 4, 40), [15, 15]);
        eq("in view at the end", M.inView(40, 10, 50, 4, 40), [44, 49]);
        const fm = Mn.files({
            row: {
                n: "a.txt"
            },
            path: "/x/a.txt",
            many: false,
            yanked: 0
        });
        eq("a file's menu", fm.map(x => x.key), ["open", "openwith", "cut", "copy", "path", "moveto", "copyto", "rename", "spot", "trash", "delete", "folder", "file"]);
        eq("every menu command is the service's or a window's", fm.concat(Mn.empty({
            yanked: 1
        }), Mn.places({
            row: {
                n: "S",
                sec: "devices",
                k: "usb",
                out: "eject"
            },
            place: {
                can_unmount: true,
                uri: "x"
            }
        }), Mn.files({
            row: {
                n: "d",
                d: true
            },
            path: "/x/d",
            yanked: 2
        })).every(x => x.run.every(c => doc.service.includes(K.nameOf(c)))), true);
        // Phones (170, PF1): one item each; one phone runs `g s`'s command
        // (its key beside it); none for a folder alone.
        const pixel = {
            id: "a1",
            name: "Pixel 8",
            kind: "phone"
        };
        const one = Mn.files({
            row: {
                n: "a.txt"
            },
            path: "/x/a.txt",
            phones: [pixel]
        }).filter(x => x.key.startsWith("phone:"));
        eq("one phone: Send to it, with g s", one.map(x => [x.text, x.icon, x.gap, M.hint(mgr, x.run)]), [["Send to Pixel 8", "smartphone", true, "g s"]]);
        const two = Mn.files({
            row: {
                n: "a.txt"
            },
            path: "/x/a.txt",
            many: true,
            phones: [pixel,
                {
                    id: "t2",
                    name: "Tab",
                    kind: "tablet"
                }
            ]
        }).filter(x => x.key.startsWith("phone:"));
        eq("two phones: one item each, named by id", two.map(x => x.run[0] + " " + x.icon), ["phone_send a1 smartphone", "phone_send t2 tablet_android"]);
        eq("phone items are the service's", two.every(x => doc.service.includes(K.nameOf(x.run[0]))), true);
        eq("a folder alone: no phone", Mn.files({
            row: {
                n: "d",
                d: true
            },
            path: "/x/d",
            phones: [pixel]
        }).some(x => x.key.startsWith("phone:")), false);
        // The Nextcloud menu (174): a submenu of service commands; a
        // conflict leads with Resolve conflict…; on the server Sync this folder….
        const ncv = {
            remote: "/Documents",
            emblems: "all",
            activity: true
        };
        const ncm = Mn.files({
            row: {
                n: "b (conflicted copy 2026-12-10 101512).ods",
                nc: "conflict"
            },
            path: "/x/b",
            yanked: 0,
            nc: ncv
        });
        eq("a conflict's menu leads with Resolve conflict…", ncm.slice(0, 2).map(x => x.key), ["nchead", "ncresolve"]);
        const ncsub = ncm.find(x => x.key === "nextcloud").sub;
        eq("the Nextcloud submenu", ncsub.map(x => x.key), ["ncshare", "ncoptions", "nclink", "ncbrowser", "ncversions", "ncactivity", "ncsync"]);
        eq("the submenu runs the service's commands", ncsub.concat(ncm).every(x => x.run.every(c => doc.service.includes(K.nameOf(c)))), true);
        eq("on the server: Sync this folder…, no versions", Mn.files({
            row: {
                n: "Archive",
                d: true
            },
            path: "/g/Archive",
            nc: {
                remote: "/",
                server: true
            }
        }).find(x => x.key === "nextcloud").sub.map(x => x.key), ["ncadd", "ncshare", "ncoptions", "nclink", "ncbrowser"]);
        // A subfolder out of sync and back (180, FM1 and NS1).
        const skipSub = (n, nc) => Mn.files({
                row: {
                    n: n,
                    d: true,
                    nc: nc
                },
                path: "/p/" + n,
                yanked: 0,
                nc: Object.assign({}, ncv, {
                    config_skips: ["Raw"]
                })
            }).find(x => x.key === "nextcloud").sub;
        const fm1 = skipSub("Screenshots", "synced");
        eq("FM1: a subfolder leads with Don't sync this folder…", fm1.slice(0, 2).map(x => [x.key, x.gap]), [["ncskip", false], ["ncshare", true]]);
        eq("NS1: a skipped folder's copy", skipSub("Wallpapers", "skipped").map(x => [x.key, x.off ?? ""]), [["ncunskip", ""], ["ncbrowser", ""]]);
        eq("NS1: a config skip is off", skipSub("Raw", "skipped")[0].off, "Set in the config");
        eq("the skip items run the service's commands", fm1.concat(skipSub("Wallpapers", "skipped")).every(x => x.run.every(c => doc.service.includes(K.nameOf(c)))), true);
        eq("no Nextcloud outside a synced folder", Mn.files({
            row: {
                n: "a"
            },
            path: "/a"
        }).some(x => x.key === "nextcloud"), false);
        // A synced folder's own row in its parent (~/Documents in home).
        const rootMenu = (paused, many) => Mn.files({
                row: {
                    n: "Documents",
                    d: true,
                    nc: paused ? "paused" : "synced"
                },
                path: "/h/Documents",
                many: many,
                roots: [
                    {
                        name: "Documents",
                        paused: paused,
                        activity: true
                    }
                ]
            });
        const rootSub = rootMenu(false, false).find(x => x.key === "nextcloud").sub;
        eq("a synced folder's own row: the pair's items", rootSub.map(x => x.key), ["ncbrowser", "ncshare", "ncoptions", "ncactivity", "ncpause", "ncsync"]);
        eq("paused: Resume, no Sync now", rootMenu(true, false).find(x => x.key === "nextcloud").sub.map(x => x.key + " " + x.run[0]).slice(-1), ["ncresume nc_resume --hovered"]);
        eq("the root's items are the service's commands", rootSub.every(x => x.run.every(c => doc.service.includes(K.nameOf(c)))), true);
        eq("several selected: no root menu", rootMenu(false, true).some(x => x.key === "nextcloud"), false);
        eq("another folder in home: none", Mn.files({
            row: {
                n: "Music",
                d: true
            },
            path: "/h/Music",
            roots: [
                {
                    name: "Documents"
                }
            ]
        }).some(x => x.key === "nextcloud"), false);
        eq("versions: Enter opens a copy, r restores", [Nk.key({
                kind: "versions",
                versions: [
                    {
                        id: "7"
                    }
                ]
            }, "<Enter>", 0, "mine", "").run, Nk.key({
                kind: "versions",
                versions: [
                    {
                        id: "7"
                    }
                ]
            }, "r", 0, "mine", "").run], [["nc_versions --open=\"7\""], ["nc_versions --restore=\"7\""]]);
        eq("a conflict: j the next, Enter keeps the selected card", [Nk.key({
                kind: "conflict"
            }, "j", 0, "mine", "next").run, Nk.key({
                kind: "conflict"
            }, "<Enter>", 0, "theirs", "").run, Nk.key({
                kind: "conflict"
            }, "l", 0, "mine", "").side], [["nc_conflict --next"], ["nc_conflict --keep=theirs"], "theirs"]);
        eq("a link's c copies it in the window", Nk.key({
            kind: "share",
            shares: [
                {
                    id: "1",
                    kind: "link",
                    url: "https://x/s/1"
                }
            ]
        }, "c", 0, "mine", "").copy, "https://x/s/1");
        eq("the header chip: only problems, none with the official client", [Nk.chip({
                emblems: "problems",
                state: "idle",
                last_sync: 1000,
                conflicts: 0,
                remote: "/D"
            }), Nk.chip({
                emblems: "all",
                remote: "/D",
                conflicts: 2
            }).text, Nk.chip({
                state: "error",
                reason: "Server unreachable",
                conflicts: 1
            }).text, Nk.chip({
                client: true,
                state: "error"
            })], [null, "2 conflicts", "Server unreachable · 1 conflict", null]);
        const ncc = {
            client: true,
            menu_for: "a.txt",
            menu: [
                {
                    command: "SHARE",
                    text: "Share options"
                },
                {
                    command: "DISABLED",
                    text: "Resharing this file is not allowed",
                    disabled: true
                }
            ]
        };
        const cm = r => Mn.files({
                row: {
                    n: r
                },
                nc: ncc
            }).find(x => x.key === "nextcloud").sub;
        eq("the official client's menu verbatim (179 OM1)", cm("a.txt").map(x => [x.text, x.icon, x.run[0] ?? "", x.disabled]), [["Share options", "", "nc_client SHARE", false], ["Resharing this file is not allowed", "", "", true]]);
        eq("its menu not come yet: one dimmed line", cm("b.txt").map(x => x.disabled), [true]);
        eq("no Sync now with the official client", Mn.empty({
            nc: ncc
        }).some(x => x.key === "ncsync"), false);
        eq("a device's menu", Mn.places({
            row: {
                n: "S",
                sec: "devices",
                k: "usb",
                out: "eject"
            },
            place: null
        }).map(x => x.key + (x.gap ? "|" : "")), ["open", "eject|", "hide|"]);

        // The header's toolbar (156): every item is a command a key runs
        // (the service's or the window's), with that key beside it.
        const ownCmd = c => doc.service.includes(K.nameOf(c)) || (doc.window.mgr ?? []).includes(K.nameOf(c));
        const vw = {
            sort: "mtime",
            sort_reverse: false,
            sort_dir_first: true,
            linemode: "mtime",
            hidden: false
        };
        const tb = T.news({
            yanked: 0
        }).concat(T.view(vw, mgr), T.more(), T.search({
            filter: "x"
        }, mgr), T.tabs([
            {
                name: "a"
            },
            {
                name: "b"
            }
        ], 1), T.places([
            {
                n: "KINGSTON",
                k: "usb",
                sec: "devices",
                out: "eject"
            },
            {
                n: "Connect to server…",
                k: "connect",
                sec: "network"
            }
        ]), T.chips());
        eq("every toolbar command is the service's or a window's", tb.filter(x => !x.head && !x.off).every(x => x.run.every(ownCmd) && (x.out?.run ?? []).every(ownCmd)), true);
        const view = T.view(vw, mgr);
        eq("View: the sort is the , key's (with its linemode)", view.filter(x => x.on).map(x => x.key), ["sort:mtime", "dirfirst", "line:mtime"]);
        eq("View: Size runs , s", M.hint(mgr, view.find(x => x.key === "sort:size").run), ", s");
        eq("View: reverse runs , M here", M.hint(mgr, view.find(x => x.key === "reverse").run), ", M");
        eq("View: folders first off keeps the sort", view.find(x => x.key === "dirfirst").run, ["sort mtime --reverse=no --dir-first=no"]);
        eq("View: hidden files is .", M.hint(mgr, view.find(x => x.key === "hidden").run), ".");
        eq("search: f / s S z Z, each mode's item sets it", T.search({}, mgr).map(x => (M.hint(mgr, x.run) || x.off) + (x.mode ? ":" + x.mode : "")), ["f:filter", "/", "s:fd", "S:rg", "z", "Z"]);
        eq("search: a search can be left (Ctrl+s)", M.hint(mgr, T.search({
            search: {
                subject: "x"
            }
        }, mgr).pop().run), "<C-s>");
        eq("the field's modes", ["filter", "fd", "rg", "?"].map(m => T.searchMode(m).run[0]), ["filter --smart", "plugin fd", "plugin rg", "filter --smart"]);
        FilesMouse.openMenu("search", 0, 0);
        FilesMouse.menuRun(FilesMouse.menuItems.findIndex(x => x.key === "search:rg"));
        eq("S in the menu sets the field to contents", [FilesBar.searchMode, FilesBar.search.run], ["rg", ["plugin rg"]]);
        FilesBar.searchMode = "filter";

        // Fuzzy lists (z, Z): fzf's matching and keys.
        const fz = ["src/main.rs", "docs/notes.md", "Cargo.toml", "src/manager/mod.rs", "README.md"];
        const low = fz.map(s => s.toLowerCase());
        const best = q => Z.rank(fz, low, q, null, 10).top.map(m => fz[m.i]);
        eq("fuzzy: in order, smart case", [best("mrs").sort(), best("Mrs"), best("Ct"), best("CT")], [["src/main.rs", "src/manager/mod.rs"], [], ["Cargo.toml"], []]);
        eq("fuzzy: a word start beats a middle", best("md")[0], "README.md");
        eq("fuzzy: unsorted keeps the list's order (Z)", Z.rank(fz, low, "md", null, 10, false).top.map(m => fz[m.i]), ["docs/notes.md", "src/manager/mod.rs", "README.md"]);
        eq("fuzzy: words all match (fzf's AND)", best("src mod"), ["src/manager/mod.rs"]);
        eq("fuzzy: positions", Z.match("src/main.rs", "src/main.rs", Z.terms("main")[0]).pos, [4, 5, 6, 7]);
        eq("fuzzy: marked", Z.marked("a<b", [0], "[", "]"), "[a]&lt;b");
        sent = null;
        FilesLink.asked({
            kind: "fuzzy",
            id: 40,
            title: "Jump with zoxide",
            items: [FilesKeys.home + "/Projects/spectra", "/etc/nixos"],
            done: false
        });
        eq("Z opens the fuzzy layer, ~ for home", [FilesKeys.layer, FilesKeys.fuzzy.at(0).text, FilesKeys.fuzzy.loading], ["fuzzy", "~/Projects/spectra", true]);
        FilesLink.askMore({
            id: 40,
            items: ["/srv/media"],
            done: true
        });
        eq("more items come", [FilesKeys.fuzzy.count, FilesKeys.fuzzy.loading], [3, false]);
        key(Qt.Key_N, "n");
        key(Qt.Key_I, "i");
        key(Qt.Key_X, "x");
        eq("typing filters", [FilesKeys.fuzzy.query, FilesKeys.fuzzy.total, FilesKeys.fuzzy.at(0).value], ["nix", 1, "/etc/nixos"]);
        key(Qt.Key_Backspace, "");
        key(Qt.Key_Backspace, "");
        key(Qt.Key_Backspace, "");
        key(Qt.Key_J, "", Qt.ControlModifier);
        eq("Ctrl+j moves, j would type", [FilesKeys.fuzzy.query, FilesKeys.fuzzy.cursor], ["", 1]);
        key(Qt.Key_Return, "\r");
        eq("Enter answers with the value", [sent?.id, sent?.value, FilesKeys.ask], [40, "/etc/nixos", null]);
        FilesLink.asked({
            kind: "fuzzy",
            id: 41,
            title: "Jump to a file or folder",
            base: "/x",
            items: ["a/"],
            done: true
        });
        key(Qt.Key_Escape, "");
        eq("Esc cancels", [sent?.id, sent?.ok, FilesKeys.layer], [41, false, "mgr"]);
        const seqEsc = Files.seq;
        Files.selected = {
            "1": true
        };
        Files.run(["escape --search"]);
        eq("Ctrl+s leaves a search, the selection stays", [Files.isSelected(1), Files.seq], [true, seqEsc + 1]);
        Files.selected = {};
        eq("New: paste is always on (the clipboard may hold something)", T.news({
            yanked: 0
        }).map(x => x.off ?? ""), ["", "", "", ""]);
        const pp = T.places([
            {
                n: "Home",
                k: "home",
                sec: "places"
            },
            {
                n: "KINGSTON",
                k: "usb",
                sec: "devices",
                out: "eject"
            }
        ]);
        eq("Places popup: sections, rows by name, eject, Open Places", pp.map(x => x.head ? "#" + x.text : x.run.join("; ") + (x.out ? " | " + x.out.run.join("; ") : "")), ["#Places", 'places "Home"', "#Devices", 'places "KINGSTON" | eject "KINGSTON"', "places"]);
        eq("more: undo and redo dimmed with nothing to undo", T.more({}).slice(0, 2).map(x => [x.key, x.off]), [["undo", "nothing to undo"], ["redo", "nothing to redo"]]);
        eq("more: undo names what it undoes", T.more({
            undo: "rename of a.txt → b.txt"
        })[0].tip, "Undo rename of a.txt → b.txt");
        eq("the empty space: undo and redo only when there is one", [Mn.empty({}).some(x => x.key === "undo" || x.key === "redo"), Mn.empty({
                redo: "copy of a.txt → docs"
            }).filter(x => x.key === "undo" || x.key === "redo").map(x => x.tip)], [false, ["Redo copy of a.txt → docs"]]);
        eq("more: keys", T.more().map(x => M.hint(mgr, x.run)), ["u", "<C-r>", "t t", "g n", "<C-l>", "g t", ";", ":", "", "c d", "w", "~", "", "q"]);
        eq("the empty space's menu inverts", Mn.empty({
            yanked: 0
        }).find(x => x.key === "invert").run, ["toggle_all"]);

        // The mouse against the offline engine: a click moves at once,
        // the menu takes keys and its items run.
        FilesKeys.ask = null;
        FilesKeys.overlay = "";
        FilesLink.view = {
            ack: Files.seq,
            rev: 9,
            cursor: 0,
            selected: [],
            mode: "normal",
            cwd: "/x"
        };
        FilesMouse.click(3, {});
        eq("a click moves the cursor at once", Files.cursor, 3);
        FilesMouse.click(1, {
            ctrl: true
        });
        eq("ctrl+click selects it and the row clicked before", [Files.cursor, Files.isSelected(1), Files.isSelected(3)], [1, true, true]);
        FilesMouse.click(3, {
            shift: true
        });
        eq("shift+click selects the range", [1, 2, 3].map(i => Files.isSelected(i)), [true, true, true]);
        FilesMouse.clickEmpty();
        eq("a click on empty space drops it", Files.selectedCount, 0);
        let sentRun = [];
        FilesMouse.context(4, 10, 10);
        eq("right click: the row and a menu", [Files.cursor, FilesMouse.menu?.kind], [4, "files"]);
        key(Qt.Key_J, "j");
        key(Qt.Key_J, "j");
        eq("j j in the menu", FilesMouse.menuCursor, 1);
        eq("the cursor stayed", Files.cursor, 4);
        const seqMenu = Files.seq;
        key(Qt.Key_Return, "\r");
        eq("Enter runs the item and closes", [FilesMouse.menu, Files.seq], [null, seqMenu + 1]);
        FilesMouse.context(4, 10, 10);
        key(Qt.Key_K, "k", 0);
        key(Qt.Key_Escape, "");
        eq("Esc closes the menu", FilesMouse.menu, null);
        FilesMouse.context(4, 10, 10);
        key(Qt.Key_Y, "y");
        eq("another key closes it and works", [FilesMouse.menu, FilesKeys.pending], [null, []]);
        FilesKeys.overlay = "tasks";
        FilesMouse.dismiss();
        eq("a click outside closes an overlay", FilesKeys.layer, "mgr");
        FilesLink.asked({
            kind: "input",
            id: 31,
            title: "Rename:",
            value: "notes.txt",
            cursor: 9,
            origin: "hovered"
        });
        FilesMouse.caret(2, null);
        eq("a click puts the caret", FilesKeys.editor.cursor, 2);
        FilesMouse.caret(5, 0);
        eq("a drag while inserting: a desktop selection", Ed.range(FilesKeys.editor), [0, 5]);
        key(Qt.Key_D, "d");
        eq("typing replaces it", FilesKeys.editor.value, "d.txt");
        key(Qt.Key_Escape, "");
        FilesMouse.caret(1, null);
        FilesMouse.caret(4, 0);
        eq("in normal mode a drag is vi's visual", [FilesKeys.editor.mode, FilesKeys.editor.anchor, FilesKeys.editor.cursor], ["visual", 0, 3]);
        key(Qt.Key_D, "d");
        eq("d deletes it", FilesKeys.editor.value, "t");
        FilesMouse.caret(1, null);
        eq("a click after: insert again", FilesKeys.editor.mode, "normal");
        FilesMouse.dismiss();
        eq("a click outside cancels an input", FilesKeys.ask, null);
        FilesMouse.tabNew();
        FilesMouse.history(false);
        FilesMouse.crumb("/");
        eq("tabs, back, crumbs are commands", Files.seq > seqMenu + 2, true);

        // The toolbar against the engine: a menu opens and closes, an item
        // runs its key's command, help is the window's, Settings a page.
        FilesBar.open("view", 10, 10, true);
        eq("a toolbar menu opens", [FilesMouse.menu?.kind, FilesMouse.menu?.right], ["view", true]);
        FilesBar.open("view", 10, 10, true);
        eq("again: closed", FilesMouse.menu, null);
        FilesBar.open("view", 10, 10, true);
        const seqView = Files.seq;
        FilesMouse.menuRun(FilesMouse.menuItems.findIndex(x => x.key === "hidden"));
        eq("Hidden files runs its command", [FilesMouse.menu, Files.seq], [null, seqView + 1]);
        FilesBar.open("view", 10, 10, true);
        FilesMouse.menuRun(0);
        eq("a section's name does nothing", FilesMouse.menu?.kind, "view");
        FilesMouse.closeMenu();
        FilesBar.open("more", 10, 10, true);
        FilesMouse.menuRun(FilesMouse.menuItems.findIndex(x => x.key === "help"));
        eq("Keys and help is the window's", [FilesKeys.overlay, FilesKeys.helpLayer], ["help", "mgr"]);
        FilesKeys.overlay = "";
        FilesLink.settings = {
            rows: [
                {
                    key: "mgr.sort_by",
                    value: "\"natural\"",
                    set: true
                }
            ]
        };
        FilesLink.settingsCame();
        eq("the settings page shows and moves like help", [FilesKeys.overlay, FilesKeys.layer, FilesKeys.helpRows.length], ["settings", "help", 1]);
        const seqSet = Files.seq;
        key(Qt.Key_Return, "\r");
        eq("Enter on it closes and runs nothing", [FilesKeys.overlay, Files.seq], ["", seqSet]);

        // Phase 2: several files rename in $EDITOR (r), A, Tab, the trash
        // view's menus and chips, the shell prompt's kept history.
        const many = Mn.files({
            row: {
                n: "a"
            },
            many: true,
            yanked: 0
        });
        eq("several: Rename all… is r", [many.find(x => x.key === "rename").text, M.hint(mgr, many.find(x => x.key === "rename").run)], ["Rename all…", "r"]);
        eq("Details is Tab, several files (New, the empty space) is A", [M.hint(mgr, many.find(x => x.key === "spot").run), M.hint(mgr, Mn.empty({}).find(x => x.key === "several").run)], ["<Tab>", "A"]);
        eq("the trash view's file menu", Mn.files({
            row: {
                n: "a"
            },
            trash: true
        }).map(x => x.run.join(";")), ["open", "trash_restore", "yank", "copy path", "spot", "remove --permanently"]);
        eq("the trash view's empty space", Mn.empty({
            trash: true
        })[0].run, ["trash_empty"]);
        eq("the trash view's chips", T.chips(true).map(x => x.run[0]), ["trash_restore", "remove --permanently"]);
        eq("every phase 2 item is a command", Mn.files({
            row: {
                n: "a"
            },
            trash: true
        }).concat(T.chips(true), Mn.empty({
            trash: true
        })).every(x => x.run.every(ownCmd)), true);
        FilesKeys.overlay = "";
        FilesLink.asked({
            kind: "input",
            id: 41,
            title: "Shell:",
            value: "",
            cursor: 0,
            origin: "top",
            history: ["du -sh %s", "ls"]
        });
        key(Qt.Key_Up, "");
        eq("Up recalls the service's history", FilesKeys.editor.value, "ls");
        FilesKeys.answer(false, "");
        FilesLink.spot = {
            path: "/x/a",
            name: "a",
            kind: "text",
            sections: [
                {
                    title: "Base",
                    rows: [["Size", "1 B"], ["Mimetype", "text/plain"]]
                }
            ]
        };
        FilesLink.spotCame();
        eq("spot: its layer, the cursor on the first value", [FilesKeys.layer, FilesKeys.spotCursor], ["spot", 1]);
        key(Qt.Key_J, "j");
        eq("spot: j moves", FilesKeys.spotCursor, 2);
        const seqSpot = Files.seq;
        key(Qt.Key_L, "l");
        eq("spot: l swipes (the next file, spotted again)", Files.seq, seqSpot + 1);
        key(Qt.Key_Tab, "\t");
        eq("spot: Tab closes", FilesKeys.layer, "mgr");

        // Pasting (164): Ctrl+V, Ctrl+Shift+V and Shift+Insert put the
        // clipboard at the caret in every input (one line), yazi's y and
        // p use the clipboard.
        FilesKeys.overlay = "";
        eq("Ctrl+L: the path bar", K.find(mgr, ["<C-l>"]).exact.run, ["goto"]);
        Quickshell.clipboardText = "/srv/my media\n";
        eq("the clipboard works here", Quickshell.clipboardText, "/srv/my media\n");
        FilesLink.asked({
            kind: "input",
            id: 40,
            title: "Change directory:",
            value: "",
            cursor: 0,
            origin: "top",
            complete: "folders"
        });
        key(Qt.Key_V, "\x16", C);
        eq("Ctrl+V pastes into cd", [FilesKeys.editor.value, FilesKeys.editor.cursor], ["/srv/my media", 13]);
        key(Qt.Key_Insert, "", S);
        eq("Shift+Insert pastes", FilesKeys.editor.value, "/srv/my media/srv/my media");
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");
        eq("cd cancelled", FilesKeys.ask, null);
        FilesLink.asked({
            kind: "input",
            id: 41,
            title: "Rename:",
            value: "a.txt",
            cursor: 1,
            origin: "hovered"
        });
        Quickshell.clipboardText = "bc";
        key(Qt.Key_V, "", C | S);
        eq("Ctrl+Shift+V pastes into rename", FilesKeys.editor.value, "abc.txt");
        key(Qt.Key_Escape, "");
        key(Qt.Key_V, "V", S);
        key(Qt.Key_Y, "y");
        eq("y copies to the clipboard", Quickshell.clipboardText, "abc.txt");
        Quickshell.clipboardText = "X";
        key(Qt.Key_P, "p");
        eq("p pastes the clipboard", FilesKeys.editor.value, "aXbc.txt");
        key(Qt.Key_Escape, "");
        FilesLink.asked({
            kind: "input",
            id: 42,
            title: "Password for me@nas",
            value: "secret",
            cursor: 6,
            origin: "top",
            secret: true
        });
        key(Qt.Key_Escape, "");
        key(Qt.Key_V, "V", S);
        key(Qt.Key_Y, "y");
        eq("a password never reaches the clipboard", Quickshell.clipboardText, "X");
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");

        // The path bar: all selected, a paste or typing replaces it, Tab
        // completes from the service (cycling), Esc closes it.
        const bar = {
            kind: "input",
            id: 43,
            title: "Location:",
            value: "/home/me/docs",
            cursor: 13,
            origin: "bar",
            select: true,
            complete: "folders"
        };
        sent = null;
        FilesLink.asked(bar);
        eq("the bar is open, all selected", [FilesKeys.bar, Ed.range(FilesKeys.editor)], [true, [0, 13]]);
        Quickshell.clipboardText = "'file:///tmp/a b'";
        key(Qt.Key_V, "\x16", C);
        eq("a paste replaces it", [FilesKeys.editor.value, Ed.range(FilesKeys.editor)], ["'file:///tmp/a b'", null]);
        key(Qt.Key_Return, "\r");
        eq("Enter sends it as pasted (the service reads it)", [sent?.id, sent?.ok, sent?.value], [43, true, "'file:///tmp/a b'"]);
        FilesLink.asked(bar);
        key(Qt.Key_Slash, "/");
        eq("typing replaces it", FilesKeys.editor.value, "/");
        key(Qt.Key_Tab, "\t");
        eq("Tab asks the service", FilesKeys.completions, {
            asked: "/"
        });
        FilesLink.askMore({
            id: 43,
            items: ["/etc/", "/home/"],
            done: true
        });
        eq("the first completion", FilesKeys.editor.value, "/etc/");
        key(Qt.Key_Tab, "\t");
        eq("Tab again: the next", FilesKeys.editor.value, "/home/");
        key(Qt.Key_Tab, "\t");
        eq("and round", FilesKeys.editor.value, "/etc/");
        key(Qt.Key_X, "x");
        eq("typing drops them", [FilesKeys.editor.value, FilesKeys.completions], ["/etc/x", null]);
        sent = null;
        key(Qt.Key_Escape, "");
        eq("Esc closes the bar at once", [FilesKeys.ask, sent?.ok], [null, false]);

        // A desktop field on top of yazi's keys (164): Ctrl+A, Shift with a
        // move, the clipboard, word moves, Ctrl+Z.
        const field = v => FilesLink.asked({
                kind: "input",
                id: 50,
                title: "Rename:",
                value: v,
                cursor: v.length,
                origin: "hovered"
            });
        const ed = () => FilesKeys.editor;
        eq("Ctrl+A: select all (yazi: line start)", K.find(doc.layers.input, ["<C-a>"]).exact.run, ["select_all"]);
        eq("Home stays the line start", K.find(doc.layers.input, ["<Home>"]).exact.run, ["move bol"]);
        field("notes.txt");
        Quickshell.clipboardText = "b.md";
        key(Qt.Key_A, "\x01", C);
        eq("Ctrl+A selects all", Ed.range(ed()), [0, 9]);
        key(Qt.Key_V, "\x16", C);
        eq("Ctrl+A, Ctrl+V replaces all", [ed().value, ed().cursor, Ed.range(ed())], ["b.md", 4, null]);
        key(Qt.Key_A, "\x01", C);
        key(Qt.Key_Backspace, "\b");
        eq("Ctrl+A, Backspace empties", ed().value, "");
        key(Qt.Key_Z, "\x1a", C);
        eq("Ctrl+Z undoes", ed().value, "b.md");
        key(Qt.Key_Z, "", C | S);
        eq("Ctrl+Shift+Z redoes", ed().value, "");
        key(Qt.Key_Z, "\x1a", C);
        key(Qt.Key_Y, "\x19", C);
        eq("Ctrl+Y redoes", ed().value, "");
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");
        field("hello world");
        for (let i = 0; i < 5; i++)
            key(Qt.Key_Left, "", S);
        eq("Shift+Left selects", Ed.range(ed()), [6, 11]);
        key(Qt.Key_X, "\x18", C);
        eq("Ctrl+X cuts it", [ed().value, Quickshell.clipboardText], ["hello ", "world"]);
        key(Qt.Key_Home, "", S);
        eq("Shift+Home selects to the start", Ed.range(ed()), [0, 6]);
        key(Qt.Key_C, "\x03", C);
        eq("Ctrl+C copies, the input stays", [Quickshell.clipboardText, FilesKeys.ask !== null], ["hello ", true]);
        key(Qt.Key_End, "", S);
        key(Qt.Key_H, "h");
        eq("typing replaces the selection", ed().value, "hello h");
        key(Qt.Key_Left, "", C);
        eq("Ctrl+Left: a word back", ed().cursor, 6);
        key(Qt.Key_Left, "", C);
        key(Qt.Key_Right, "", C);
        eq("Ctrl+Right: after the word", ed().cursor, 5);
        key(Qt.Key_Right, "", C | S);
        key(Qt.Key_Right, "", C | S);
        eq("Ctrl+Shift+Right selects by word", Ed.range(ed()), [5, 7]);
        key(Qt.Key_Delete, "");
        eq("Delete deletes the selection", ed().value, "hello");
        key(Qt.Key_Backspace, "", C);
        eq("Ctrl+Backspace deletes a word", ed().value, "");
        key(Qt.Key_C, "\x03", C);
        eq("Ctrl+C without a selection cancels (yazi's)", FilesKeys.ask, null);
        // The mouse: a drag while inserting, a double click a word, a
        // triple click all.
        field("~/Pictures/beach.jpg");
        FilesMouse.caret(2, null);
        FilesMouse.caret(10, 2);
        eq("a drag selects", Ed.range(ed()), [2, 10]);
        FilesMouse.word(4);
        eq("a double click: the word", Ed.range(ed()), [2, 10]);
        FilesMouse.word(13);
        eq("a double click: the word (not the extension)", Ed.range(ed()), [11, 16]);
        FilesMouse.selectAll();
        eq("a triple click: all", Ed.range(ed()), [0, 20]);
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");
        // A password: selected and copied, never on the clipboard.
        Quickshell.clipboardText = "kept";
        FilesLink.asked({
            kind: "input",
            id: 51,
            title: "Password for me@nas",
            value: "secret",
            cursor: 6,
            origin: "top",
            secret: true
        });
        key(Qt.Key_A, "\x01", C);
        key(Qt.Key_C, "\x03", C);
        key(Qt.Key_X, "\x18", C);
        eq("a password: Ctrl+C, Ctrl+X never copy", Quickshell.clipboardText, "kept");
        key(Qt.Key_Escape, "");
        key(Qt.Key_Escape, "");

        // Every command the table says the window runs has a handler here.
        for (const layer of Object.keys(doc.window)) {
            for (const cmd of doc.window[layer]) {
                FilesKeys.ask = layer === "input" ? {
                    kind: "input",
                    id: 1,
                    title: "t",
                    live: false
                } : layer === "confirm" ? {
                    kind: "confirm",
                    id: 1,
                    lines: []
                } : layer === "pick" ? {
                    kind: "pick",
                    id: 1,
                    options: ["a"]
                } : null;
                FilesKeys.editor = Ed.make("x", 0);
                eq("window runs " + layer + ": " + cmd, FilesKeys.local(layer, cmd), true);
            }
        }

        console.log(fails === 0 ? "KEYS OK " + n : "KEYS FAILED " + fails + " of " + n);
        Qt.quit();
    }
}
