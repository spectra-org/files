pragma Singleton

import Quickshell
import QtQuick
import "keys.js" as K

// The window's view of the files manager: what the service sent (rows,
// view, preview) plus the cursor and selection, which move here at once
// and are sent on (153: no key waits on a round trip). The service's own
// cursor and selection are taken back only once it has applied every
// command sent (its view's `ack`), or when the listing changed under them.
// Data only.
//   cursor, count, offset, rows, groups, row(i), hovered, mode, anchor
//   isSelected(i), isYanked(i), run(cmds): predict and send
Singleton {
    id: root

    readonly property var view: FilesLink.view
    readonly property var listing: FilesLink.rows
    readonly property int offset: listing.offset ?? 0
    readonly property int count: listing.count ?? 0
    readonly property var rows: listing.rows ?? []
    // Date groups over the listing (157): where each starts, its label.
    readonly property var groups: listing.groups ?? []
    readonly property string cwd: view?.cwd ?? listing.path ?? ""

    property int cursor: 0
    // Selected indices (absolute) -> true.
    property var selected: ({})
    property int anchor: -1
    // normal | select | unset (yazi's NOR, SEL, UNS)
    property string mode: "normal"
    property int seq: 0
    property int lastRev: -1
    // Rows the current column shows (half and full page moves).
    property int page: 20

    function row(i: int): var {
        const r = rows[i - offset];
        return r === undefined ? null : r;
    }
    readonly property var hovered: row(cursor)

    readonly property var yankedMap: {
        const m = {};
        for (const i of view?.yanked ?? [])
            m[i] = true;
        return m;
    }

    function isSelected(i: int): bool {
        if (mode !== "normal" && anchor >= 0) {
            const lo = Math.min(anchor, cursor), hi = Math.max(anchor, cursor);
            if (i >= lo && i <= hi)
                return mode === "select";
        }
        return selected[i] === true;
    }
    function isYanked(i: int): bool {
        return yankedMap[i] === true;
    }
    readonly property int selectedCount: {
        let n = 0;
        for (let i = offset; i < offset + rows.length; i++)
            if (isSelected(i))
                n++;
        return Math.max(n, view?.selected_count ?? 0);
    }

    onViewChanged: {
        const v = view;
        if (!v)
            return;
        if (v.ack >= seq || v.rev !== lastRev) {
            cursor = v.cursor;
            const m = {};
            for (const i of v.selected ?? [])
                m[i] = true;
            selected = m;
            anchor = v.anchor ?? -1;
            mode = v.mode ?? "normal";
            lastRev = v.rev;
        }
    }
    onPageChanged: FilesLink.send({
        type: "viewport",
        rows: page
    })

    function commitVisual(): void {
        const m = Object.assign({}, selected);
        const lo = Math.min(anchor, cursor), hi = Math.max(anchor, cursor);
        for (let i = lo; i <= hi; i++) {
            if (mode === "select")
                m[i] = true;
            else
                delete m[i];
        }
        selected = m;
        anchor = -1;
        mode = "normal";
    }

    // What the service will do with these, done here first.
    function predict(cmd: string): void {
        const n = K.nameOf(cmd);
        const a = K.argsOf(cmd);
        if (n === "arrow") {
            cursor = K.arrow(cursor, count, a.args[0] ?? "0", page);
        } else if (n === "toggle" || n === "toggle_all") {
            const m = Object.assign({}, selected);
            const idx = n === "toggle" ? [cursor] : rows.map((_, i) => i + offset);
            for (const i of idx) {
                const on = a.opts.state === "on" ? true : a.opts.state === "off" ? false : m[i] !== true;
                if (on)
                    m[i] = true;
                else
                    delete m[i];
            }
            selected = m;
        } else if (n === "visual_mode") {
            if (mode !== "normal")
                commitVisual();
            else if (count > 0) {
                anchor = cursor;
                mode = K.flag(a.opts, "unset") ? "unset" : "select";
            }
        } else if (n === "escape" && !K.flag(a.opts, "search")) {
            if (mode !== "normal")
                commitVisual();
            else if (!(view?.find) && !(view?.filter))
                selected = {};
        }
    }

    readonly property var predicted: ["arrow", "toggle", "toggle_all", "visual_mode", "escape"]

    // Runs commands: predicted here up to the first one only the service
    // does (it may change the listing: `cd`, then `arrow` is in another
    // folder), then sent in one message.
    function run(cmds: var): void {
        if (cmds.length === 0)
            return;
        for (const c of cmds) {
            if (!predicted.includes(K.nameOf(c)))
                break;
            predict(c);
        }
        seq += 1;
        FilesLink.send({
            type: "run",
            seq: seq,
            run: cmds
        });
    }
}
