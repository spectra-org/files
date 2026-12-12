.pragma library
.import "mouse.js" as M

// The right-click menus of the files window: a normal file manager's
// items, each the manager command its key runs (so the key shows beside
// it). Pure: tools/files-keys-test runs them.
//   item: {key, text, icon, run: [commands], danger, gap (a line above)}

function item(key, text, icon, run, more) {
    return Object.assign({
        key: key,
        text: text,
        icon: icon,
        run: run,
        danger: false,
        gap: false
    }, more ?? {});
}

// A file or folder (the selection when it is one of it).
//   c: {row, path, many (several files), yanked (count), trash (the trash view),
//       phones (the view's: [{id, name, kind}]), nc (the view's `nextcloud`),
//       roots (the view's `nc_roots`)}
function files(c) {
    if (c.trash)
        return trashed(c);
    const dir = c.row?.d ?? false;
    const out = [item("open", "Open", "open_in_new", ["open"])];
    if (!dir && !c.many)
        out.push(item("openwith", "Open with…", "apps", ["open --interactive"]));
    if (dir && !c.many)
        out.push(item("tab", "Open in new tab", "tab", M.newTab(c.path)));
    out.push(item("cut", "Cut", "content_cut", ["yank --cut"], {
        gap: true
    }), item("copy", "Copy", "content_copy", ["yank"]));
    if (c.yanked > 0)
        out.push(item("paste", "Paste here", "content_paste", ["paste"]));
    out.push(item("path", c.many ? "Copy paths" : "Copy path", "link", ["copy path"]));
    out.push(item("moveto", "Move to…", "drive_file_move", ["move_to"]), item("copyto", "Copy to…", "file_copy", ["copy_to"]));
    // Phones in reach (Spectra Connect, shell decision 170 PF1): one item
    // each; one alone runs `g s`'s command. Not for a folder alone (only
    // files go to a phone).
    const ph = dir && !c.many ? [] : (c.phones ?? []);
    ph.forEach((p, i) => out.push(item("phone:" + p.id, "Send to " + p.name, p.kind === "tablet" ? "tablet_android" : "smartphone", ph.length === 1 ? ["phone_send"] : ["phone_send " + p.id], {
            gap: i === 0
        })));
    // Several: yazi's bulk rename in $EDITOR.
    out.push(item("rename", c.many ? "Rename all…" : "Rename…", "edit", ["rename --cursor=before_ext"], {
        gap: true
    }));
    out.push(item("spot", "Details", "info", ["spot"]));
    // In a synced Nextcloud folder or on the account (174): its submenu;
    // a conflict leads with Resolve conflict….
    if (c.nc?.client && !c.many) {
        out.push(item("nextcloud", "Nextcloud", "cloud", [], {
            gap: true,
            sub: clientMenu(c)
        }));
    } else if (c.nc && !c.many) {
        if (c.row?.nc === "conflict" && !(c.row?.d ?? false)) {
            out.unshift(Object.assign(item("nchead", "Nextcloud", "", []), {
                head: true
            }), item("ncresolve", "Resolve conflict…", "call_split", ["nc_conflict"], {
                nc: "conflict"
            }));
            out[2].gap = true;
        }
        out.push(item("nextcloud", "Nextcloud", "cloud", [], {
            gap: true,
            sub: nextcloud(c)
        }));
    } else if (!c.many && dir) {
        // A synced folder's own row outside its pair (~/Documents in home).
        const root = (c.roots ?? []).find(r => r.name === c.row?.n);
        if (root)
            out.push(item("nextcloud", "Nextcloud", "cloud", [], {
                gap: true,
                sub: nextcloudRoot(root)
            }));
    }
    out.push(item("trash", "Move to trash", "delete", ["remove"], {
        gap: true
    }), item("delete", "Delete permanently", "delete_forever", ["remove --permanently"], {
        danger: true
    }));
    return out.concat(news().slice(0, 2));
}

// A row of the trash view: open it where the trash keeps it, put it back,
// copy it out, delete it for good.
function trashed(c) {
    return [item("open", "Open", "open_in_new", ["open"]), item("restore", "Restore", "restore_from_trash", ["trash_restore"]), item("copy", "Copy", "content_copy", ["yank"], {
            gap: true
        }), item("path", c.many ? "Copy paths" : "Copy path", "link", ["copy path"]), item("spot", "Details", "info", ["spot"]), item("delete", "Delete permanently", "delete_forever", ["remove --permanently"], {
            gap: true,
            danger: true
        })];
}

function news() {
    return [item("folder", "New folder…", "create_new_folder", ["create --dir"], {
            gap: true
        }), item("file", "New file…", "note_add", ["create"]), item("several", "Several files…", "post_add", ["bulk_create"])];
}

// Undo and redo (vim's u, Ctrl+r): each only when there is one, its
// tooltip naming the operation. `off`: shown dimmed with why instead.
//   c: {undo, redo (the view's: what they would undo, "" nothing)}
function history(c, off) {
    const out = [];
    for (const [key, text, icon, what, none] of [["undo", "Undo", "undo", c.undo ?? "", "nothing to undo"], ["redo", "Redo", "redo", c.redo ?? "", "nothing to redo"]]) {
        if (what !== "")
            out.push(item(key, text, icon, [key], {
                tip: text + " " + what
            }));
        else if (off)
            out.push(item(key, text, icon, [key], {
                off: none
            }));
    }
    return out;
}

// The column's empty space: this folder (the trash view: emptying it).
//   c: {yanked, hidden (hidden files shown), trash, undo, redo}
function empty(c) {
    if (c.trash)
        return [item("empty", "Empty trash…", "delete_forever", ["trash_empty"], {
                danger: true
            }), item("all", "Select all", "select_all", ["toggle_all --state=on"], {
                gap: true
            }), item("invert", "Invert selection", "flip", ["toggle_all"])];
    const out = news();
    out[0].gap = false;
    if (c.yanked > 0)
        out.push(item("paste", "Paste", "content_paste", ["paste"]));
    // This folder on Nextcloud (174): synced now, or synced from here on.
    if (c.nc?.server && c.nc.remote !== "/")
        out.push(item("ncadd", "Sync this folder…", "sync", ["nc_add_folder"], {
            gap: true
        }));
    else if (c.nc && !c.nc.server && !c.nc.client)
        out.push(item("ncsync", "Sync now", "sync", ["nc_sync"], {
            gap: true
        }));
    const h = history(c, false);
    if (h.length > 0) {
        h[0].gap = true;
        out.push(...h);
    }
    out.push(item("all", "Select all", "select_all", ["toggle_all --state=on"], {
        gap: true
    }), item("invert", "Invert selection", "flip", ["toggle_all"]), item("hidden", c.hidden ? "Hide hidden files" : "Show hidden files", c.hidden ? "visibility_off" : "visibility", ["hidden toggle"]), item("tab", "Open in new tab", "tab", ["tab_create --current"], {
        gap: true
    }));
    return out;
}

// A row of Places; `place` is the service's preview of it when it came
// (what it can do), else the row alone.
//   c: {row, place}
function places(c) {
    const r = c.row ?? {};
    const p = c.place ?? {};
    const net = r.sec === "network" || r.sec === "nextcloud";
    if (r.k === "connect")
        return [item("open", "Connect to server…", "add_link", ["enter"])];
    const open = [item("open", "Open", "open_in_new", ["enter"])];
    if (p.path && (p.mounted || r.sec === "places"))
        open.push(item("tab", "Open in new tab", "tab", M.newTab(p.path)));
    const drive = [];
    if (p.can_mount && !p.mounted)
        drive.push(item("mount", net ? "Connect" : "Mount", net ? "link" : "hard_drive", ["mount"]));
    if (p.can_unmount || r.out === "unmount")
        drive.push(item("unmount", net ? "Disconnect" : "Unmount", "link_off", ["unmount"]));
    if (p.can_eject || r.out === "eject")
        drive.push(item("eject", "Eject", "eject", ["eject"]));
    const mark = [];
    if ((p.uri || net) && !r.lock && r.sec !== "nextcloud")
        mark.push(item("pin", r.pin ? "Unpin" : "Pin", "push_pin", ["pin"]));
    if (r.k === "recent")
        mark.push(item("forget", "Forget", "history", ["yank --cut"]));
    if (!r.lock && r.k !== "home")
        mark.push(item("hide", r.hid ? "Show again" : "Hide", r.hid ? "visibility" : "visibility_off", ["remove"]));
    return groups([open, drive, mark]);
}

// Groups one after the other, a line between them.
function groups(gs) {
    const out = [];
    for (const g of gs.filter(g => g.length > 0)) {
        if (out.length > 0)
            g[0].gap = true;
        for (const x of g)
            out.push(x);
    }
    return out;
}

// The "Nextcloud ▸" submenu (174, NF1): each item a Files command on the
// hovered file (no default keys). In a synced folder every item; on the
// account's WebDAV (Places) "Sync this folder…" on a folder, and no
// versions or Sync now.
//   c: {row, nc (the view's `nextcloud`)}
function nextcloud(c) {
    const nc = c.nc ?? {};
    const dir = c.row?.d ?? false;
    const browser = item("ncbrowser", "Open in browser", "open_in_new", ["nc_browser"]);
    // A skipped folder's copy here (180, NS1), or inside one: nothing
    // syncs there; one set in the config can't be synced again from here.
    const config = (nc.config_skips ?? []).includes(c.row?.n);
    if (c.row?.nc === "skipped")
        return [item("ncunskip", config ? "Sync again" : "Sync this folder again…", "cloud_download", ["nc_unskip_folder"], {
                off: config ? "Set in the config" : ""
            }), Object.assign(browser, {
                gap: true
            })];
    if (nc.skipped)
        return [browser];
    const out = [];
    if (nc.server && dir)
        out.push(item("ncadd", "Sync this folder…", "sync", ["nc_add_folder"]));
    // FM1: a subfolder out of sync (its copy here to the trash, 180).
    if (!nc.server && dir && (c.row?.nc ?? "") !== "")
        out.push(item("ncskip", "Don't sync this folder…", "cloud_off", ["nc_skip_folder"]));
    out.push(item("ncshare", "Copy share link", "link", ["nc_share"], {
        gap: out.length > 0
    }), item("ncoptions", "Share options…", "group_add", ["nc_share_options"]), item("nclink", "Copy internal link", "tag", ["nc_internal_link"]), browser);
    if (!dir && !nc.server)
        out.push(item("ncversions", "Versions…", "history", ["nc_versions"]));
    if (nc.activity)
        out.push(item("ncactivity", "Activity…", "timeline", ["nc_activity"]));
    if (!nc.server)
        out.push(item("ncsync", "Sync now", "sync", ["nc_sync"]));
    return out;
}

// The submenu on a synced folder's own row in its parent (the view's
// `nc_roots`): what applies to the whole pair, on the hovered row.
//   root: {name, paused, activity}
function nextcloudRoot(root) {
    const out = [item("ncbrowser", "Open in browser", "open_in_new", ["nc_browser"]), item("ncshare", "Copy share link", "link", ["nc_share"]), item("ncoptions", "Share options…", "group_add", ["nc_share_options"])];
    if (root.activity)
        out.push(item("ncactivity", "Activity…", "timeline", ["nc_activity"]));
    out.push(root.paused ? item("ncresume", "Resume sync", "play_arrow", ["nc_resume --hovered"], {
        gap: true
    }) : item("ncpause", "Pause sync", "pause", ["nc_pause --hovered"], {
        gap: true
    }));
    if (!root.paused)
        out.push(item("ncsync", "Sync now", "sync", ["nc_sync --hovered"]));
    return out;
}

// The official desktop client's own menu for the hovered row (179 OM1):
// its items verbatim, text only; a disabled one dimmed. Each sends its
// command back to the client (`nc_client`), which opens its own dialog.
//   c: {row, nc (the view's `nextcloud`: menu, menu_for)}
function clientMenu(c) {
    const nc = c.nc ?? {};
    if ((nc.menu_for ?? "") === "" || nc.menu_for !== c.row?.n)
        return [item("ncwait", "Asking the Nextcloud client…", "", [], {
                disabled: true
            })];
    return (nc.menu ?? []).map((m, i) => item("ncc" + i, m.text, "", m.disabled ? [] : ["nc_client " + m.command], {
            disabled: m.disabled === true
        }));
}
