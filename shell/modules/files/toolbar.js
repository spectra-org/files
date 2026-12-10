.pragma library
.import "mouse.js" as M
.import "menus.js" as Mn

// The header's toolbar (156, MS1): what its menus hold, each item the
// command its key runs (so the key shows beside it), as the right-click
// menus. Pure: tools/files-keys-test runs them.
//   item (menus.js) plus: head (a section's name, not a button), off (why
//   it does nothing yet: shown instead of the key), mark ("radio" |
//   "check", shown while `on`), out ({icon, text, run}: a button at the
//   row's end, the Places popup's eject)

const item = Mn.item;

function head(text) {
    return item("head:" + text, text, "", [], {
        head: true
    });
}

// The first binding running `run` (its whole command list), or null.
function binding(bindings, run) {
    return (bindings ?? []).find(b => (b.run ?? [])[0] === run && !b.unsupported) ?? null;
}

// New: a folder, a file, paste here.
//   c: {yanked}
function news(c) {
    const out = Mn.news();
    out[0].gap = false;
    out.push(item("paste", "Paste here", "content_paste", ["paste"], c.yanked > 0 ? {
        gap: true
    } : {
        gap: true,
        off: "nothing copied"
    }));
    return out;
}

// The sorts the View menu offers (yazi's names).
const sorts = [["alphabetical", "Name"], ["mtime", "Modified"], ["size", "Size"], ["extension", "Type"], ["btime", "Created · arrived here"]];
const lines = [["size", "Size"], ["mtime", "Modified"], ["btime", "Created"], ["permissions", "Permissions"], ["owner", "Owner"], ["none", "Nothing"]];

// A sort as its key's commands (with the linemode yazi's , m sets), the
// plain `sort` when no key has it.
function sortRun(bindings, by, reverse) {
    const run = "sort " + by + " --reverse=" + (reverse ? "yes" : "no");
    return binding(bindings, run)?.run ?? [run];
}

// View: sort, reverse, folders first, what shows beside names, hidden files.
//   v: the view (sort, sort_reverse, sort_dir_first, groups, sort_kept,
//   linemode, hidden); date groups and the folder's default: 157
function view(v, bindings) {
    const by = v.sort === "natural" ? "alphabetical" : v.sort;
    const rev = v.sort_reverse ?? false;
    const out = [head("Sort by")];
    for (const s of sorts)
        out.push(item("sort:" + s[0], s[1], "", sortRun(bindings, s[0], rev), {
            mark: "radio",
            on: by === s[0]
        }));
    out.push(item("reverse", "Reverse order", "swap_vert", sortRun(bindings, by, !rev), {
        gap: true,
        mark: "check",
        on: rev
    }), item("dirfirst", "Folders first", "folder", ["sort " + by + " --reverse=" + (rev ? "yes" : "no") + " --dir-first=" + (v.sort_dir_first ? "no" : "yes")], {
        mark: "check",
        on: v.sort_dir_first ?? true
    }), item("groups", "Group by date", "calendar_month", ["sort --groups=" + (v.groups === "date" ? "off" : "date")], {
        mark: "check",
        on: v.groups === "date"
    }), item("sortreset", v.sort_kept ? "Back to this folder's default" : "This folder's default", "undo", ["sort --reset"], v.sort_kept ? {} : {
        off: "in use"
    }));
    out.push(Object.assign(head("Shown beside each name"), {
        gap: true
    }));
    for (const l of lines)
        out.push(item("line:" + l[0], l[1], "", ["linemode " + l[0]], {
            mark: "radio",
            on: (v.linemode ?? "none") === l[0]
        }));
    out.push(item("hidden", "Hidden files", "visibility", ["hidden toggle"], {
        gap: true,
        mark: "check",
        on: v.hidden ?? false
    }));
    return out;
}

// The search field's modes: what a click on the field starts (its menu
// picks one): [mode, the command, its text, icon].
const searchModes = [["filter", "filter --smart", "Filter this folder", "filter_alt"], ["fd", "plugin fd", "Search names in subfolders", "travel_explore"], ["rg", "plugin rg", "Search inside files", "manage_search"]];

function searchMode(mode) {
    const m = searchModes.find(m => m[0] === mode) ?? searchModes[0];
    return {
        mode: m[0],
        run: [m[1]],
        text: m[2],
        icon: m[3]
    };
}

// The search field's menu: filter, find, search names and contents (each
// mode sets the field's), the jumps, leaving a search.
//   c: {filter, find, search (the view's or null)}
function search(c, bindings) {
    const b = run => binding(bindings, run);
    const off = run => b(run) ? {} : {
            off: "not bound"
        };
    const out = [];
    for (const m of searchModes) {
        out.push(item("search:" + m[0], m[2], m[3], [m[1]], Object.assign({
            mode: m[0]
        }, off(m[1]))));
        if (m[0] === "filter")
            out.push(item("find", "Find the next name", "search", ["find --smart"]));
    }
    out.push(item("jump:z", "Jump to a file or folder", "bolt", ["plugin fzf"], Object.assign({
        gap: true
    }, off("plugin fzf"))), item("jump:Z", "Jump with zoxide", "history", ["plugin zoxide"], off("plugin zoxide")));
    if (c.search)
        out.push(item("leave", "Leave the search", "search_off", ["escape --search"], {
            gap: true
        }));
    else if ((c.filter ?? "") !== "" || (c.find ?? "") !== "")
        out.push(item("clear", "Clear filter and find", "filter_alt_off", ["escape"], {
            gap: true
        }));
    return out;
}

// ⋯: what has no button of its own; undo and redo first (dimmed when
// there is nothing).
//   c: {undo, redo} (the view)
function more(c) {
    const h = Mn.history(c ?? {}, true);
    return h.concat([item("tab", "New tab", "tab", ["tab_create --current"], {
            gap: h.length > 0
        }), item("connect", "Connect to server…", "add_link", ["connect"]), item("goto", "Go to location…", "edit_location", ["goto"]), item("trash", "Trash", "delete", ["plugin trash"]), item("run", "Run command…", "play_arrow", ["shell --interactive"], {
            gap: true
        }), item("runblock", "Run command in a terminal…", "open_in_new", ["shell --block --interactive"]), item("terminal", "Open terminal here", "terminal", ["terminal"]), item("dirpath", "Copy folder path", "link", ["copy dirpath"]), item("tasks", "Tasks", "checklist", ["tasks:show"], {
            gap: true
        }), item("help", "Keys and help", "keyboard", ["help"]), item("settings", "Settings", "settings", ["settings"]), item("quit", "Close window", "close", ["quit"], {
            gap: true
        })]);
}

// The tabs as a menu (a narrow window): a click switches, × closes.
//   tabs [{name, cwd}], tab
function tabs(list, tab) {
    const out = list.map((t, i) => item("tab:" + i, (i + 1) + "  " + t.name, i === tab ? "tab" : "tab_unselected", ["tab_switch " + i], {
            mark: "radio",
            on: i === tab,
            out: {
                icon: "close",
                text: "Close tab",
                run: ["tab_close " + i]
            }
        }));
    out.push(item("new", "New tab", "add", ["tab_create --current"], {
        gap: true
    }));
    return out;
}

// The Places popup: every shown row of Places by section, eject or
// unmount on a device's row, Open Places at its foot.
// A synced Nextcloud folder (174) shows its state at the end.
//   rows: the service's `places --list` (an item's `place`: its kind, the
//   design's icon)
const sections = [["places", "Places"], ["nextcloud", "Nextcloud"], ["devices", "Devices"], ["network", "Network"]];

function places(rows) {
    const out = [];
    for (const s of sections) {
        const mine = (rows ?? []).filter(r => r.sec === s[0]);
        if (mine.length === 0)
            continue;
        out.push(head(s[1]));
        for (const r of mine) {
            if (r.k === "connect") {
                out.push(item("connect", r.n, "", ["connect"], {
                    place: r.k
                }));
                continue;
            }
            out.push(item("place:" + r.n, r.n, "", ["places " + M.quote(r.n)], Object.assign({
                place: r.k,
                sync: r.nc ?? ""
            }, r.out ? {
                out: {
                    icon: r.out === "eject" ? "eject" : "link_off",
                    text: r.out === "eject" ? "Eject" : "Disconnect",
                    run: [r.out + " " + M.quote(r.n)]
                }
            } : {})));
        }
    }
    out.push(item("open", "Open Places", "explore", ["places"], {
        gap: out.length > 0
    }));
    return out;
}

// The action chips a selection grows in the status line (the trash
// view: restore and delete).
//   trash
function chips(trash) {
    if (trash)
        return [item("restore", "Restore", "restore_from_trash", ["trash_restore"]), item("delete", "Delete", "delete_forever", ["remove --permanently"])];
    return [item("cut", "Cut", "content_cut", ["yank --cut"]), item("copy", "Copy", "content_copy", ["yank"]), item("move", "Move to…", "drive_file_move", ["move_to"]), item("trash", "Trash", "delete", ["remove"])];
}

// The bar while files are carried ("Move to…"): its buttons' commands.
function carryHere(cwd) {
    return ["move_to " + M.quote(cwd)];
}
