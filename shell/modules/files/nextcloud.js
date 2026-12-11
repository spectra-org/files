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

// The header's chip in a synced folder: where it is on the server, or
// with `emblems = "problems"` (NF3) how the folder is ("Synced 2 min ago ·
// 2 conflicts"); a failed folder its reason. {icon, text, state}; null: none (on the server the
// server's chip says it).
//   nc: the view's `nextcloud`; now: Unix seconds
function chip(nc, now) {
    if (!nc || nc.server)
        return null;
    const conflicts = nc.conflicts > 0 ? " · " + nc.conflicts + " conflict" + (nc.conflicts === 1 ? "" : "s") : "";
    // A failed folder says why (the service's reason) with every emblems setting.
    if (nc.state === "error" && (nc.reason ?? "") !== "")
        return {
            icon: "cloud_off",
            text: nc.reason + conflicts,
            state: "error"
        };
    if (nc.emblems !== "problems")
        return {
            icon: "cloud",
            text: "Nextcloud · " + nc.remote + conflicts,
            state: ""
        };
    const ago = s => {
        const m = Math.floor(Math.max(0, now - s) / 60);
        return m < 1 ? "just now" : m < 60 ? m + " min ago" : m < 1440 ? Math.floor(m / 60) + " h ago" : Math.floor(m / 1440) + " d ago";
    };
    switch (nc.state) {
    case "syncing":
        return {
            icon: "cloud_sync",
            text: "Syncing…" + conflicts,
            state: "syncing"
        };
    case "pending":
        return {
            icon: "cloud_upload",
            text: "Changes waiting" + conflicts,
            state: "pending"
        };
    case "error":
    case "signin":
        return {
            icon: "cloud_off",
            text: nc.state === "signin" ? "Sign in to Nextcloud" : "Sync error",
            state: "error"
        };
    case "paused":
        return {
            icon: "pause_circle",
            text: "Sync paused" + conflicts,
            state: "paused"
        };
    }
    return {
        icon: "cloud_done",
        text: (nc.last_sync ? "Synced " + ago(nc.last_sync) : "Synced") + conflicts,
        state: nc.conflicts > 0 ? "conflict" : "synced"
    };
}
