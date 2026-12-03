.pragma library

// The files window's mouse as the manager's own commands: what a click, a
// drag, a drop or a menu item runs, so the mouse goes through the service
// like every key and the cursor moves at once (Files.predict). Pure
// functions: tools/files-keys-test runs them.

// A path as one word of a command (the service splits like a shell).
function quote(p) {
    return '"' + String(p).replace(/\\/g, "\\\\").replace(/"/g, '\\"') + '"';
}

function join(dir, name) {
    return dir === "/" ? "/" + name : dir.replace(/\/$/, "") + "/" + name;
}

function parentOf(path) {
    const i = path.replace(/\/$/, "").lastIndexOf("/");
    return i <= 0 ? "/" : path.slice(0, i);
}

// The cursor from `cursor` to row `i`.
function moveTo(cursor, i) {
    return i === cursor ? [] : ["arrow " + (i - cursor)];
}

// What a click starts with: a visual range applied first (v), then the
// selection dropped unless kept.
function settle(st, keep) {
    const out = st.visual ? ["visual_mode"] : [];
    if (!keep && (st.any || st.visual))
        out.push("toggle_all --state=off");
    return out;
}

// Rows `a` to `b` selected (Shift+click, a rubber band); `add` keeps the
// selection there was (Ctrl). The cursor ends on `b`.
//   st: {cursor, any (something selected), visual (v mode)}
function range(st, a, b, add) {
    return settle(st, add).concat(moveTo(st.cursor, a), ["visual_mode"], moveTo(a, b), ["visual_mode"]);
}

// A left click on row `i` of the current column, as Nautilus: the row
// alone; Ctrl toggles it (the first Ctrl+click keeps the row clicked
// before, which Nautilus shows selected), Shift selects from the cursor
// to it.
//   mods: {ctrl, shift}
function click(st, i, mods) {
    if (mods.shift)
        return range(st, st.cursor, i, mods.ctrl);
    if (mods.ctrl) {
        const first = !st.any && !st.visual && i !== st.cursor ? ["toggle --state=on"] : [];
        return settle(st, true).concat(first, moveTo(st.cursor, i), ["toggle"]);
    }
    return settle(st, false).concat(moveTo(st.cursor, i));
}

// A click on the column's empty space: the selection goes.
function clickEmpty(st) {
    return settle(st, false);
}

// Middle click on a folder: a new tab behind this one.
function newTab(path) {
    return ["tab_create " + quote(path), "tab_switch -1 --relative"];
}

// Files dropped on a folder: moved (copied, linked) by a task.
//   how: "move" | "copy" | "link"
function drop(dir, paths, how) {
    if (paths.length === 0)
        return [];
    const opt = how === "copy" ? " --copy" : how === "link" ? " --link" : "";
    return ["drop " + quote(dir) + opt + " -- " + paths.map(quote).join(" ")];
}

// Paths as `text/uri-list` (RFC 2483: percent-encoded, CRLF).
function uriList(paths) {
    return paths.map(p => "file://" + p.split("/").map(encodeURIComponent).join("/")).join("\r\n") + "\r\n";
}

// Paths as a drag's `text/plain`: one per line (GTK's file list as text).
function textList(paths) {
    return paths.join("\n");
}

// Local paths from a drop's URLs (others are skipped).
function pathsOf(urls) {
    const out = [];
    for (const u of urls ?? []) {
        const s = String(u);
        if (!s.startsWith("file://"))
            continue;
        const rest = s.slice(7);
        const p = rest.startsWith("/") ? rest : rest.slice(rest.indexOf("/"));
        try {
            out.push(decodeURIComponent(p));
        } catch (e) {
            out.push(p);
        }
    }
    return out;
}

// Qt's drop action as a drop's kind: Ctrl copies, Ctrl+Shift links, else
// it moves (Nautilus and Dolphin); from another app always a copy.
function how(action, external) {
    if (external)
        return "copy";
    return action === 0x1 ? "copy" : action === 0x4 ? "link" : "move";
}

// The key a binding table gives `run` (shown beside a menu item), "".
function hint(bindings, run) {
    const want = run.join("; ");
    const b = (bindings ?? []).find(b => (b.run ?? []).join("; ") === want && !b.unsupported);
    return b ? (b.on ?? []).join(" ") : "";
}

// The breadcrumbs of a folder: [{text, path}], home as ~; on a server
// (`shown` the path there) the server's own folders.
function crumbs(cwd, home, shown) {
    const out = [];
    let base = "", rest = cwd;
    if (shown !== undefined && shown !== null && shown !== cwd) {
        base = shown === "/" ? cwd : cwd.slice(0, cwd.length - shown.length);
        rest = shown;
        out.push({
            text: "/",
            path: base === "" ? "/" : base
        });
    } else if (home && (cwd === home || cwd.startsWith(home + "/"))) {
        base = home;
        rest = cwd.slice(home.length);
        out.push({
            text: "~",
            path: home
        });
    } else
        out.push({
            text: "/",
            path: "/"
        });
    let at = base;
    for (const part of rest.split("/").filter(p => p !== "")) {
        at = at.replace(/\/$/, "") + "/" + part;
        out.push({
            text: part,
            path: at
        });
    }
    return out;
}

// The rows the cursor may be on while the list shows from row `top`
// (fractional; `maxTop` its end): `so` rows from either edge, except at
// the list's own ends (yazi's scrolloff). [lo, hi].
function inView(top, shown, count, so, maxTop) {
    const lo = top <= 0.01 ? 0 : Math.ceil(top - 0.01) + so;
    const hi = top >= maxTop - 0.01 ? count - 1 : Math.floor(top + shown - 1 + 0.01) - so;
    const l = Math.max(0, Math.min(count - 1, lo));
    return [l, Math.max(l, Math.min(count - 1, hi))];
}
