.pragma library
.import "mouse.js" as M

// The Nextcloud overlays' keys and buttons (174): what a key or a button
// does in Share options, Versions, Activity and a conflict, as the Files
// commands it runs (on the panel's file, the service keeps which). Pure:
// tools/files-keys-test runs them.
//   panel: the service's `nextcloud` message; cursor: the list's row;
//   side: a conflict's selected card (mine | theirs)

// The list a panel moves in.
function rows(panel) {
    switch (panel?.kind) {
    case "share":
        return panel.shares ?? [];
    case "versions":
        return panel.versions ?? [];
    case "activity":
        return panel.activity ?? [];
    }
    return [];
}

// A panel's buttons: {key, text, icon, run, primary, copy (a link the
// window copies itself)}. `row`: the list's row under the cursor.
function buttons(panel, row) {
    const b = (key, text, icon, run, more) => Object.assign({
            key: key,
            text: text,
            icon: icon,
            run: run
        }, more ?? {});
    switch (panel?.kind) {
    case "share":
        {
            const link = row?.kind === "link" ? row : null;
            const out = [];
            if (link)
                out.push(b("c", "Copy", "content_copy", [], {
                    copy: link.url
                }), b("p", "Password…", "lock", ["nc_share_options --password=" + M.quote(link.id)]), b("e", "Expiry…", "event", ["nc_share_options --expires=" + M.quote(link.id)]));
            else
                out.push(b("n", "New link", "add_link", ["nc_share_options --link"]));
            out.push(b("a", "Add a person…", "person_add", ["nc_share_options --add"]));
            if (row)
                out.push(b("d", "Remove", "link_off", ["nc_share_options --remove=" + M.quote(row.id)]));
            out.push(b("o", "More in the browser", "open_in_new", ["nc_browser"]));
            return out;
        }
    case "versions":
        if (!row)
            return [b("o", "In the browser", "open_in_new", ["nc_browser"])];
        return [b("<Enter>", "Open this version", "open_in_new", ["nc_versions --open=" + M.quote(row.id)])].concat(row.current ? [] : [b("r", "Restore", "restore", ["nc_versions --restore=" + M.quote(row.id)], {
                primary: true
            })]);
    case "activity":
        return [b("o", "All activity in the browser", "open_in_new", ["nc_browser"])];
    case "conflict":
        return [b("m", "Keep mine", "computer", ["nc_conflict --keep=mine"]), b("t", "Keep theirs", "cloud", ["nc_conflict --keep=theirs"]), b("b", "Keep both", "content_copy", ["nc_conflict --keep=both"]), b("O", "Open both", "open_in_new", ["nc_conflict --open"])];
    }
    return [];
}

// A key in a panel: {run (commands), copy (text), move (+1 | -1: the
// list or the conflict), side (a conflict's card), close}; null: not
// the panel's.
//   move: the list layer's arrow step for this key ("" none)
function key(panel, k, cursor, side, step) {
    if (k === "<Esc>" || k === "q" || k === "<C-[>")
        return {
            close: true
        };
    if (panel?.kind === "conflict") {
        if (step === "next" || step === "prev")
            return {
                run: ["nc_conflict --" + step]
            };
        if (k === "h" || k === "<Left>")
            return {
                side: "mine"
            };
        if (k === "l" || k === "<Right>")
            return {
                side: "theirs"
            };
        if (k === "<Enter>")
            return {
                run: ["nc_conflict --keep=" + side]
            };
    } else if (step !== "") {
        return {
            step: step
        };
    }
    const r = rows(panel)[cursor] ?? null;
    const hit = buttons(panel, r).find(b => b.key === k);
    if (!hit)
        return null;
    return hit.copy !== undefined ? {
        copy: hit.copy
    } : {
        run: hit.run
    };
}

// The header's chip in a synced folder: only problems (179), never
// "Synced" (the badges say that): a failed folder (its reason when the
// service gave one), signing in, conflicts. None with the official client
// (HC3: badges only) or on the server (the server's chip says it).
// {icon, text, state}; null: none.
//   nc: the view's `nextcloud`
function chip(nc) {
    if (!nc || nc.server || nc.client)
        return null;
    const n = nc.conflicts ?? 0;
    const conflicts = n > 0 ? n + " conflict" + (n === 1 ? "" : "s") : "";
    const and = conflicts === "" ? "" : " · " + conflicts;
    if (nc.state === "error" || nc.state === "signin")
        return {
            icon: "cloud_off",
            text: nc.state === "signin" ? "Sign in to Nextcloud" : (nc.reason ?? "") !== "" ? nc.reason + and : "Sync error" + and,
            state: "error"
        };
    // A run held up by something the user can fix (the desktop client): a
    // warning in yellow, not a failure.
    if (nc.state === "syncing" && (nc.reason ?? "") !== "")
        return {
            icon: "cloud_sync",
            text: "Syncing · " + nc.reason + and,
            state: "conflict"
        };
    if (n > 0)
        return {
            icon: "cloud_sync",
            text: conflicts,
            state: "conflict"
        };
    return null;
}
