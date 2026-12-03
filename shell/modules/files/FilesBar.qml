pragma Singleton

import Quickshell
import QtQuick
import "mouse.js" as M
import "toolbar.js" as T

// The header's toolbar (156, MS1) as data: its buttons' commands (the
// keys' own, through FilesKeys like a key), its menus' items (FilesMouse
// shows them as its menu), the Places popup's rows, the settings page,
// what "Move to…" carries, the tooltip under the pointer. Data only.
//   tip {item, text, key}; isTool(kind), items(kind), hint(run);
//   open(kind, x, y, right), run(cmds), back(), forward(), up();
//   carry, carryHere(), carryCancel(); settingsRows; searchMode, search
//   ({mode, run, text, icon}), searchRun()
Singleton {
    id: root

    // The menus the toolbar opens (FilesMouse.menu's kind).
    readonly property var tools: ["new", "view", "more", "search", "tabs", "placelist"]
    property var tip: null
    readonly property var carry: Files.view?.carry ?? null
    readonly property var settingsRows: FilesLink.settings?.rows ?? []
    // The search field's mode: what a click on it starts (`filter`, the
    // default; `fd`, `rg`), set by its menu.
    property string searchMode: "filter"
    readonly property var search: T.searchMode(searchMode)

    function isTool(kind: string): bool {
        return tools.includes(kind);
    }
    function keys(): var {
        return FilesLink.keymap.mgr ?? [];
    }
    // The key a command list has ("" none): a button's tooltip.
    function hint(run: var): string {
        return M.hint(keys(), run);
    }

    // The first key of the bindings running `name…` (`,` for sort).
    function prefix(name: string): string {
        const b = keys().find(b => (b.run ?? [])[0]?.startsWith(name) && (b.on ?? []).length > 1);
        return b ? b.on[0] : "";
    }

    function items(kind: string): var {
        const v = Files.view ?? {};
        switch (kind) {
        case "new":
            return T.news({
                yanked: v.yanked_count ?? 0
            });
        case "view":
            return T.view(v, keys());
        case "more":
            return T.more(v);
        case "search":
            return T.search({
                filter: v.filter ?? "",
                find: v.find ?? "",
                search: v.search ?? null
            }, keys());
        case "tabs":
            return T.tabs(v.tabs ?? [], v.tab ?? 0);
        case "placelist":
            return T.places(FilesLink.places);
        }
        return [];
    }

    // A toolbar button: its menu at (x, y) (`right`: the menu's right edge
    // there); again: closed.
    function open(kind: string, x: real, y: real, right: bool): void {
        tip = null;
        if (FilesMouse.menu?.kind === kind) {
            FilesMouse.closeMenu();
            return;
        }
        FilesMouse.settle();
        if (kind === "placelist")
            Files.run(["places --list"]);
        FilesMouse.openMenu(kind, x, y);
        FilesMouse.menu = Object.assign({}, FilesMouse.menu, {
            right: right
        });
    }

    // Commands as a key runs them (help and the task list are the window's).
    function run(cmds: var): void {
        tip = null;
        FilesMouse.settle();
        FilesKeys.exec("mgr", {
            run: cmds
        });
    }
    // A click on the search field: its mode's command.
    function searchRun(): void {
        run(search.run);
    }
    function back(): void {
        run(["back"]);
    }
    function forward(): void {
        run(["forward"]);
    }
    function up(): void {
        run(["leave"]);
    }

    // "Move to…" / "Copy to…": the bar's buttons.
    function carryHere(): void {
        run(T.carryHere(Files.cwd));
    }
    function carryCancel(): void {
        run(["move_to --cancel"]);
    }

    function showTip(item: var, text: string, key: string): void {
        if (FilesMouse.menu !== null)
            return;
        tip = {
            item: item,
            text: text,
            key: key
        };
    }
    function hideTip(item: var): void {
        if (tip?.item === item)
            tip = null;
    }

    // The service's page came: shown over the window (Esc closes).
    Connections {
        target: FilesLink
        function onSettingsCame() {
            FilesKeys.helpCursor = 0;
            FilesKeys.overlay = "settings";
        }
    }
}
