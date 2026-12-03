pragma Singleton

import Quickshell
import QtQuick
import "keys.js" as K
import "lists.js" as L

// The list overlays move like the main view (Files' own `list` layer, on
// top of each yazi layer, which wins): help, tasks, pick and confirm get
// j k, g g G, Ctrl+u/d/b/f, `/` search with n N; the which popup gets the
// moves and Enter. FilesKeys asks here first. Data only.
//   query, typing, label (for the overlay's head), whichCursor; pages
Singleton {
    id: root

    property string query: ""
    // Keys type into the search line (after `/`, until Enter or Esc).
    property bool typing: false
    // The which popup's row; -1: none yet.
    property int whichCursor: -1
    // Rows each overlay shows (half and full page moves).
    property int helpPage: 10
    property int askPage: 8
    property int tasksPage: 10

    readonly property int found: L.count(L.texts(FilesKeys.layer, rows(FilesKeys.layer)), query)
    readonly property string label: typing || query !== "" ? "/" + query + (typing ? "_" : "") + " · " + found + " found" : ""

    function rows(l: string): var {
        switch (l) {
        case "help":
            return FilesKeys.helpRows;
        case "tasks":
            return FilesLink.tasks;
        case "pick":
            return FilesKeys.ask?.options ?? [];
        case "confirm":
            return FilesKeys.ask?.lines ?? [];
        }
        return [];
    }
    function cursor(l: string): int {
        return l === "help" ? FilesKeys.helpCursor : l === "tasks" ? FilesKeys.tasksCursor : FilesKeys.askCursor;
    }
    function setCursor(l: string, c: int): void {
        if (l === "help")
            FilesKeys.helpCursor = c;
        else if (l === "tasks")
            FilesKeys.tasksCursor = c;
        else
            FilesKeys.askCursor = c;
    }
    function page(l: string): int {
        return l === "help" ? helpPage : l === "tasks" ? tasksPage : askPage;
    }

    function reset(): void {
        query = "";
        typing = false;
    }

    function jump(l: string, dir: int, here: bool): void {
        const j = L.next(L.texts(l, rows(l)), query, cursor(l), dir, here);
        if (j >= 0)
            setCursor(l, j);
    }

    // A `list` command on layer `l` (true: the window ran it).
    function run(l: string, cmd: string): bool {
        if (!L.isList(l))
            return true;
        const n = K.nameOf(cmd);
        const a = K.argsOf(cmd);
        if (n === "arrow")
            setCursor(l, K.arrow(cursor(l), rows(l).length, a.args[0] ?? "0", page(l)));
        else if (n === "find") {
            query = "";
            typing = true;
        } else if (n === "find_arrow")
            jump(l, K.flag(a.opts, "previous") ? -1 : 1, false);
        return true;
    }

    // A key while the search line is open: typed, Backspace, Enter keeps
    // the search (n N then move), Esc drops it. True: taken.
    function type(l: string, k: string): bool {
        if (!typing)
            return false;
        if (k === "<Enter>")
            typing = false;
        else if (k === "<Esc>" || k === "<C-[>" || k === "<C-c>")
            reset();
        else if (k === "<Backspace>") {
            query = query.slice(0, -1);
            jump(l, 1, true);
        } else if (K.printable(k)) {
            query += k === "<Space>" ? " " : k;
            jump(l, 1, true);
        }
        return true;
    }

    // Esc with a kept search drops the search first (as yazi's help).
    function drop(k: string): bool {
        if (query === "" || (k !== "<Esc>" && k !== "<C-[>"))
            return false;
        query = "";
        return true;
    }

    // The which popup: a `list` move or Enter on its row. True: taken.
    function which(k: string, items: var, list: var): bool {
        if (k === "<Enter>") {
            const b = items[whichCursor] ?? null;
            if (b !== null)
                FilesKeys.runWhich(b);
            return b !== null;
        }
        const f = K.find(list, [k]);
        if (f.exact === null || K.nameOf(f.exact.run[0] ?? "") !== "arrow")
            return false;
        const step = K.argsOf(f.exact.run[0]).args[0] ?? "0";
        whichCursor = whichCursor < 0 ? (step === "prev" || step === "bot" ? items.length - 1 : 0) : K.arrow(whichCursor, items.length, step, items.length);
        return true;
    }
}
