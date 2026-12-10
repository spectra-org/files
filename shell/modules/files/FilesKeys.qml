pragma Singleton

import Quickshell
import QtQuick
import "keys.js" as K
import "input.js" as Ed
import "lists.js" as L

// The files window's key engine: one dispatcher for every yazi layer
// (mgr, tasks, pick, input, confirm, help; a fuzzy list has fzf's keys),
// the key table from the service (yazi's defaults with the config merged),
// pending sequences with the which popup and no timeout. Commands the
// window runs itself (help, the task list, the input line's editing, the
// confirm and pick layers) run here; the rest go to the service through
// Files.run. Data only.
//   key(event) -> accepted; layer, pending, which; ask, editor (input),
//   overlay ("" | tasks | inspect | help | settings | spot), cursors of each
//   list; spotRows (the spot's table: sections, then the preview's facts)
Singleton {
    id: root

    property var pending: []
    property var ask: null
    property var editor: null
    // Bumped on every edit (the editor is a plain object).
    property int editorRev: 0
    property int askCursor: 0
    property string overlay: ""
    property string helpLayer: "mgr"
    property int helpCursor: 0
    property int tasksCursor: 0
    property int previewSeek: 0
    property int spotCursor: 0
    property var notice: null
    // Inputs typed before, by title (yazi's recall; never a password).
    property var history: ({})
    // yazi's cmp layer over an input (155): its completions (`suggest`,
    // those matching what is typed) or its choices (a password's
    // "remember"), the one under the cursor.
    property int cmpCursor: 0
    property bool cmpClosed: false
    // Tab's folder completions of a path input (the bar, `g <Space>`): the
    // text they were asked for (`asked`), then the items, the one shown
    // (`at`) and the text it made (`value`); typing drops them.
    property var completions: null
    // The clipboard's text (a paste in the input line; the keys test sets it).
    function clip(): string {
        return Quickshell.clipboardText ?? "";
    }
    // The path bar (Ctrl+L) is open: an input drawn in the header.
    readonly property bool bar: ask?.kind === "input" && ask.origin === "bar"
    property int askChoice: 0
    readonly property var cmpItems: {
        const a = ask;
        if (a?.kind !== "input")
            return [];
        if ((a.choices ?? []).length > 0)
            return a.choices;
        if (cmpClosed)
            return [];
        const v = ((editorRev, editor?.value) ?? "").toLowerCase();
        return (a.suggest ?? []).filter(s => s.value.toLowerCase().includes(v) && s.value.toLowerCase() !== v);
    }
    readonly property bool cmpActive: cmpItems.length > 0
    // A fuzzy ask's list (`z`, `Z`): fzf's keys, filtered here.
    readonly property FuzzyModel fuzzy: FuzzyModel {}
    readonly property string home: Quickshell.env("HOME") ?? ""
    // What a fuzzy list shows of its items: ~ for home (`Z`'s are absolute).
    function fuzzyTexts(items: var): var {
        const h = home;
        return items.map(i => h !== "" && (i === h || i.startsWith(h + "/")) ? "~" + i.slice(h.length) : i);
    }
    // Every answer as sent (the keys test reads it offline).
    signal answered(var msg)

    readonly property string layer: {
        if (ask?.kind === "fuzzy")
            return "fuzzy";
        if (ask !== null)
            return ask.kind === "input" ? "input" : ask.kind === "confirm" ? "confirm" : "pick";
        // The settings page (156) moves and closes like help.
        if (overlay === "help" || overlay === "settings")
            return "help";
        if (overlay === "spot")
            return "spot";
        if (overlay === "nextcloud")
            return "nextcloud";
        if (overlay !== "")
            return "tasks";
        return "mgr";
    }
    // A list overlay's layer has Files' `list` moves after its own (FilesLists).
    function bindings(l: string): var {
        const own = FilesLink.keymap[l] ?? [];
        return L.isList(l) ? L.combine(own, FilesLink.keymap.list ?? []) : own;
    }
    onLayerChanged: FilesLists.reset()
    onPendingChanged: FilesLists.whichCursor = -1
    readonly property var which: pending.length > 0 ? K.find(bindings(layer), pending).more : []
    readonly property var helpRows: overlay === "settings" ? FilesBar.settingsRows : bindings(helpLayer)
    // The spot's rows: a section's title (head), then its label and value;
    // the preview's facts (duration, EXIF) when it is of the same file.
    readonly property var spotRows: {
        const s = FilesLink.spot;
        if (!s)
            return [];
        const out = [];
        const add = (title, rows) => {
            out.push({
                head: true,
                k: title,
                v: ""
            });
            for (const r of rows)
                out.push({
                    head: false,
                    k: r[0],
                    v: r[1]
                });
        };
        for (const sec of s.sections ?? [])
            add(sec.title, sec.rows ?? []);
        const p = FilesLink.preview;
        if (p?.path === s.path && (p.meta ?? []).length > 0)
            add("Preview", p.meta);
        return out;
    }

    function say(level: string, text: string): void {
        notice = {
            level: level,
            text: text
        };
        noticeTimer.restart();
    }
    Timer {
        id: noticeTimer
        interval: 3000
        onTriggered: root.notice = null
    }

    // The service sees shares through Hyprland's socket or Spectra; without
    // either a share would not hide previews: said once, after the watch had time.
    readonly property bool shareBlind: FilesLink.view !== null && !(FilesLink.view.share_known ?? true) && FilesLink.view.conf?.sharing !== "shown"
    property bool shareBlindSaid: false
    onShareBlindChanged: shareBlind ? blindTimer.restart() : blindTimer.stop()
    Timer {
        id: blindTimer
        interval: 3000
        onTriggered: {
            if (root.shareBlind && !root.shareBlindSaid) {
                root.shareBlindSaid = true;
                root.say("warn", "Screen shares can't be seen here: previews won't hide");
            }
        }
    }

    Connections {
        target: FilesLink
        function onAsked(a) {
            root.pending = [];
            root.ask = a;
            root.askCursor = 0;
            root.cmpCursor = 0;
            root.cmpClosed = false;
            root.askChoice = a.choice ?? 0;
            if (a.kind === "fuzzy") {
                // `Z` keeps zoxide's order (its fzf runs with --no-sort).
                root.fuzzy.sorted = (a.base ?? "") !== "";
                root.fuzzy.open(a.items ?? [], root.fuzzyTexts(a.items ?? []));
            }
            if (a.kind === "input") {
                root.completions = null;
                root.editor = Ed.make(a.value, a.cursor, (a.history ?? []).length > 0 ? a.history : root.history[a.title] ?? [], a.select ?? false);
                root.editorRev += 1;
            }
        }
        function onAskMore(m) {
            if (root.ask?.kind === "input" && root.ask.id === m.id && root.completions?.asked === root.editor?.value) {
                const items = m.items ?? [];
                if (items.length === 0)
                    root.say("info", "No folder to complete");
                else
                    root.takeCompletion(items, 0);
                return;
            }
            if (root.ask?.kind === "fuzzy" && root.ask.id === m.id)
                root.fuzzy.append(m.items ?? [], root.fuzzyTexts(m.items ?? []), m.done ?? false);
        }
        function onAskDone(id) {
            if (root.ask?.id === id)
                root.ask = null;
        }
        function onNoticed(n) {
            root.say(n.level, n.text);
        }
        function onClipboard(text) {
            Quickshell.clipboardText = text;
        }
        function onSpotCame() {
            if (root.overlay !== "spot")
                root.spotCursor = 1;
            root.spotCursor = Math.min(root.spotCursor, Math.max(0, root.spotRows.length - 1));
            root.overlay = "spot";
        }
    }
    // A trashed file's row says where it is (`at`).
    readonly property string hoveredPath: Files.hovered ? (Files.hovered.at ?? Files.cwd + "/" + Files.hovered.n) : ""
    onHoveredPathChanged: previewSeek = 0

    function key(ev: var): bool {
        return press(K.notation(ev.key, ev.text, ev.modifiers));
    }

    // One key in yazi's notation (typed, or a key hint clicked).
    function press(k: string): bool {
        if (k === "")
            return false;
        if (layer === "fuzzy") {
            const r = fuzzy.key(k);
            if (r === "accept")
                answer(true, fuzzy.value() ?? "");
            else if (r === "cancel")
                answer(false, "");
            return true;
        }
        if (FilesMouse.menuKey(k))
            return true;
        if (layer === "nextcloud")
            return FilesNc.key(k);
        const ed = editor;
        if (layer === "input" && ed && (ed.mode === "insert" || ed.mode === "replace") && pending.length === 0 && K.printable(k)) {
            Ed.type(ed, k === "<Space>" ? " " : k);
            edited();
            return true;
        }
        if (FilesLists.type(layer, k))
            return true;
        if (pending.length === 0 && L.isList(layer) && FilesLists.drop(k))
            return true;
        // An input with completions or choices: the cmp layer's keys first.
        if (layer === "input" && cmpActive && pending.length === 0) {
            const c = K.find(bindings("cmp"), [k]);
            if (c.exact !== null) {
                exec("cmp", c.exact);
                return true;
            }
        }
        const seq = pending.concat([k]);
        const f = K.find(bindings(layer), seq);
        if (f.more.length > 0) {
            pending = seq;
            return true;
        }
        if (f.exact === null && pending.length > 0 && FilesLists.which(k, which, FilesLink.keymap.list ?? []))
            return true;
        pending = [];
        if (f.exact !== null) {
            exec(layer, f.exact);
            return true;
        }
        return seq.length > 1;
    }

    // The which popup's Enter: its row's binding.
    function runWhich(b: var): void {
        pending = [];
        exec(layer, b);
    }

    function exec(l: string, b: var): void {
        if (b.list) {
            for (const cmd of b.run)
                FilesLists.run(l, cmd);
            return;
        }
        if (b.unsupported) {
            say("warn", "Not yet: " + b.unsupported);
            return;
        }
        const out = [];
        for (const cmd of b.run) {
            if (!local(l, cmd) && l === "mgr")
                out.push(cmd);
        }
        Files.run(out);
    }

    function answer(ok: bool, value: var): void {
        const a = ask;
        if (a === null)
            return;
        if (ok && a.kind === "input" && !a.secret && String(value) !== "") {
            const h = (history[a.title] ?? []).filter(x => x !== value).concat([value]);
            const all = Object.assign({}, history);
            all[a.title] = h.slice(-50);
            history = all;
        }
        ask = null;
        editor = null;
        const msg = {
            type: "answer",
            id: a.id,
            ok: ok,
            value: String(value)
        };
        if ((a.choices ?? []).length > 0)
            msg.choice = askChoice;
        answered(msg);
        FilesLink.send(msg);
    }

    function edited(): void {
        editorRev += 1;
        completions = null;
        if (ask?.live)
            FilesLink.send({
                type: "typing",
                id: ask.id,
                value: editor.value
            });
    }

    // Tab: the next of several completions, else asks the service for them
    // (they come back as the ask's items, onAskMore).
    function complete(): void {
        if ((ask?.complete ?? "") === "")
            return;
        const c = completions;
        if (c?.items && c.items.length > 1 && editor.value === c.value) {
            takeCompletion(c.items, (c.at + 1) % c.items.length);
            return;
        }
        completions = {
            asked: editor.value
        };
        FilesLink.send({
            type: "complete",
            id: ask.id,
            value: editor.value
        });
    }
    function takeCompletion(items: var, at: int): void {
        Ed.replace(editor, items[at]);
        edited();
        completions = {
            items: items,
            at: at,
            value: items[at]
        };
    }

    function step(cur: int, n: int, cmd: string): int {
        return K.arrow(cur, n, K.argsOf(cmd).args[0] ?? "0", 10);
    }

    // A command the window runs itself; false: the service's.
    function local(l: string, cmd: string): bool {
        const n = K.nameOf(cmd);
        const submit = K.flag(K.argsOf(cmd).opts, "submit");
        // Another layer's command (the cmp layer's `input:close`).
        const at = n.indexOf(":");
        if (at > 0 && n !== "tasks:show" && FilesLink.keymap[n.slice(0, at)] !== undefined)
            return local(n.slice(0, at), cmd.trim().slice(at + 1));
        if (n === "help") {
            helpLayer = l === "help" ? helpLayer : l;
            helpCursor = 0;
            overlay = "help";
            return true;
        }
        switch (l) {
        case "list":
            return FilesLists.run(layer, cmd);
        case "mgr":
            if (n === "tasks:show") {
                tasksCursor = 0;
                overlay = "tasks";
                return true;
            }
            if (n === "seek") {
                previewSeek = Math.max(0, previewSeek + (parseInt(K.argsOf(cmd).args[0]) || 0));
                return true;
            }
            return false;
        case "tasks":
            if (n === "close")
                overlay = "";
            else if (n === "arrow")
                tasksCursor = step(tasksCursor, FilesLink.tasks.length, cmd);
            else if (n === "inspect")
                overlay = overlay === "inspect" ? "tasks" : "inspect";
            else if (n === "cancel" && FilesLink.tasks[tasksCursor])
                Files.run(["task_cancel " + FilesLink.tasks[tasksCursor].id]);
            return true;
        case "pick":
        case "confirm":
            if (n === "close")
                answer(submit, ask.kind === "pick" ? askCursor : "");
            else if (n === "arrow")
                askCursor = step(askCursor, ask.kind === "pick" ? ask.options.length : ask.lines.length, cmd);
            return true;
        case "input":
            if (n === "close")
                answer(submit, editor.value);
            else if (n === "complete")
                complete();
            else if (n === "copy" && Ed.range(editor) === null) {
                // yazi's Ctrl+C: nothing selected, so it cancels.
                answer(false, "");
            } else if (n === "escape") {
                // The bar is a location field: Esc gives the crumbs back.
                if (bar || !Ed.escape(editor))
                    answer(false, "");
                else
                    edited();
            } else {
                Ed.run(editor, cmd, clip());
                // yazi's yank and cut go to the clipboard (never a password).
                if (editor.copied !== null && !(ask.secret ?? false))
                    Quickshell.clipboardText = editor.copied;
                edited();
            }
            return true;
        case "cmp":
            if (ask?.kind !== "input")
                return true;
            if (n === "arrow") {
                if ((ask.choices ?? []).length > 0)
                    askChoice = step(askChoice, ask.choices.length, cmd);
                else
                    cmpCursor = step(cmpCursor, cmpItems.length, cmd);
            } else if (n === "close") {
                const item = cmpItems[cmpCursor];
                if (submit && item && typeof item === "object") {
                    editor = Ed.make(item.value, item.value.length, history[ask.title] ?? []);
                    edited();
                }
                if ((ask.choices ?? []).length === 0)
                    cmpClosed = true;
            }
            return true;
        case "spot":
            if (n === "close")
                overlay = "";
            else if (n === "arrow")
                spotCursor = step(spotCursor, spotRows.length, cmd);
            else if (n === "swipe")
                Files.run([(K.argsOf(cmd).args[0] === "prev" ? "arrow prev" : "arrow next"), "spot"]);
            else if (n === "copy" && spotRows[spotCursor] && !spotRows[spotCursor].head) {
                Quickshell.clipboardText = spotRows[spotCursor].v;
                say("info", "Copied " + spotRows[spotCursor].k.toLowerCase());
            }
            return true;
        case "help":
            if (n === "arrow")
                helpCursor = step(helpCursor, helpRows.length, cmd);
            else if (n === "close" || n === "escape") {
                const keysPage = overlay === "help";
                const b = helpRows[helpCursor];
                overlay = "";
                if (submit && b && keysPage && helpLayer === "mgr")
                    exec("mgr", b);
            }
            return true;
        }
        return true;
    }
}
