pragma Singleton

import Quickshell
import QtQuick
import "keys.js" as K
import "mouse.js" as M
import "menus.js" as Mn
import "input.js" as Ed

// The files window's mouse, as Nautilus and Dolphin do it, mapped onto the
// manager's commands (the ones the keys run): every click goes through
// Files.run, so the cursor moves at once and the service stays the one
// state. Also what is under the pointer, the right-click menu, a rubber
// band and a drag in flight (the design draws them). Data only.
//   hot: "<column>:<row>" under the pointer; menu, menuItems, menuCursor;
//   band {a, b}; drag {paths, name, kind; drawn by the window: over (the
//   folder lit), x, y, shown}
Singleton {
    id: root

    property string hot: ""
    // The right-click menu: {kind: files | empty | places, x, y} or null.
    property var menu: null
    property int menuCursor: -1
    // The open submenu (Nextcloud ▸, 174): its item's index, its cursor.
    property int subOpen: -1
    property int subCursor: -1
    property var band: null
    property var drag: null

    readonly property var menuItems: {
        const m = menu;
        if (m === null)
            return [];
        let items = [];
        if (FilesBar.isTool(m.kind))
            items = FilesBar.items(m.kind);
        else if (m.kind === "places")
            items = Mn.places({
                row: Files.hovered,
                place: FilesLink.preview?.kind === "place" && FilesLink.preview.path === FilesKeys.hoveredPath ? FilesLink.preview.place : null
            });
        else if (m.kind === "files")
            items = Mn.files({
                row: Files.hovered,
                path: FilesKeys.hoveredPath,
                many: Files.selectedCount > 1 && Files.isSelected(Files.cursor),
                yanked: Files.view?.yanked_count ?? 0,
                trash: Files.view?.trash ?? false,
                phones: Files.view?.phones ?? [],
                nc: Files.view?.nextcloud ?? null,
                roots: Files.view?.nc_roots ?? []
            });
        else
            items = Mn.empty({
                nc: Files.view?.nextcloud ?? null,
                yanked: Files.view?.yanked_count ?? 0,
                hidden: Files.view?.hidden ?? false,
                trash: Files.view?.trash ?? false,
                undo: Files.view?.undo ?? "",
                redo: Files.view?.redo ?? ""
            });
        const keys = FilesLink.keymap.mgr ?? [];
        return items.map(x => Object.assign(x, {
                hint: x.head || x.off || x.disabled ? "" : M.hint(keys, x.run)
            }));
    }
    readonly property var subItems: {
        const s = menuItems[subOpen]?.sub ?? [];
        const keys = FilesLink.keymap.mgr ?? [];
        return s.map(x => Object.assign(x, {
                hint: x.head || x.off || x.disabled ? "" : M.hint(keys, x.run)
            }));
    }

    function st(): var {
        return {
            cursor: Files.cursor,
            any: Files.selectedCount > 0,
            visual: Files.mode !== "normal"
        };
    }
    function pathAt(i: int): string {
        const r = Files.row(i);
        return r ? (r.at ?? M.join(Files.cwd, r.n)) : "";
    }
    // Anything open over the columns goes first (a click elsewhere).
    function settle(): void {
        closeMenu();
        FilesKeys.pending = [];
    }

    // A click outside an overlay or an input: it closes, as Esc would
    // (a question is answered no).
    function dismiss(): void {
        closeMenu();
        FilesLists.reset();
        if (FilesKeys.ask !== null)
            FilesKeys.answer(false, FilesKeys.ask.kind === "pick" ? FilesKeys.askCursor : "");
        else if (FilesKeys.overlay === "nextcloud")
            FilesNc.close();
        else
            FilesKeys.overlay = "";
        FilesKeys.pending = [];
    }

    // The current column.
    function click(i: int, mods: var): void {
        settle();
        Files.run(M.click(st(), i, mods));
    }
    function doubleClick(i: int): void {
        settle();
        Files.run(M.moveTo(Files.cursor, i).concat(["open"]));
    }
    function clickEmpty(): void {
        settle();
        Files.run(M.clickEmpty(st()));
    }
    function middle(i: int): void {
        settle();
        const r = Files.row(i);
        if (r?.d)
            Files.run(M.newTab(pathAt(i)));
    }
    // The wheel scrolled the cursor's row out of sight: it comes along.
    function scrolled(i: int): void {
        Files.run(M.moveTo(Files.cursor, i));
    }
    function bandDone(a: int, b: int, add: bool): void {
        band = null;
        settle();
        Files.run(M.range(st(), a, b, add));
    }
    // Right click on a row: the row (the selection when it is in it).
    function context(i: int, x: real, y: real): void {
        settle();
        const keep = Files.isSelected(i);
        Files.run(M.click(st(), i, {
            ctrl: keep,
            shift: false
        }).filter(c => c !== "toggle"));
        openMenu(Files.view?.places ? "places" : "files", x, y);
    }
    function contextEmpty(x: real, y: real): void {
        settle();
        if (Files.view?.places)
            return;
        openMenu("empty", x, y);
    }

    // The parent column: a folder is gone to, a file shown in its folder.
    function parentClick(row: var): void {
        settle();
        if (!row)
            return;
        const p = M.join(M.parentOf(Files.cwd), row.n);
        if (p !== Files.cwd)
            Files.run([(row.d ? "cd " : "reveal ") + M.quote(p)]);
    }
    // The preview's rows (a folder's): the row in its folder; twice: in.
    function previewClick(row: var, twice: bool): void {
        settle();
        if (!row || FilesKeys.hoveredPath === "")
            return;
        const p = M.join(FilesKeys.hoveredPath, row.n);
        Files.run(twice ? (row.d ? ["cd " + M.quote(p)] : ["reveal " + M.quote(p), "open"]) : ["reveal " + M.quote(p)]);
    }
    function previewOpen(): void {
        settle();
        Files.run(["open"]);
    }

    // Places: a click opens; the row's eject or unmount button.
    function placeClick(i: int): void {
        settle();
        Files.run(M.moveTo(Files.cursor, i).concat(["enter"]));
    }
    function placeOut(i: int): void {
        settle();
        const out = Files.row(i)?.out ?? "";
        if (out !== "")
            Files.run(M.moveTo(Files.cursor, i).concat([out]));
    }

    // The header, the status line, the mouse's side buttons.
    function crumb(path: string): void {
        settle();
        if (path !== Files.cwd)
            Files.run(["cd " + M.quote(path)]);
    }
    function tab(i: int): void {
        settle();
        Files.run(["tab_switch " + i]);
    }
    function tabClose(i: int): void {
        settle();
        Files.run(["tab_close " + i]);
    }
    function tabNew(): void {
        settle();
        Files.run(["tab_create --current"]);
    }
    function history(forward: bool): void {
        settle();
        Files.run([forward ? "forward" : "back"]);
    }
    function run(cmds: var): void {
        settle();
        Files.run(cmds);
    }
    // The status line's "n selected": all of it (in other folders too).
    function clearSelection(): void {
        settle();
        const plain = Files.mode === "normal" && !(Files.view?.find) && !(Files.view?.filter);
        Files.run(plain ? ["escape"] : M.clickEmpty(st()));
    }
    function tasks(): void {
        settle();
        FilesKeys.tasksCursor = 0;
        FilesKeys.overlay = "tasks";
    }

    // Drag and drop. What a drag from row `i` carries: the selection when
    // the row is in it, else the row.
    function dragPaths(i: int): var {
        if (!Files.isSelected(i))
            return [pathAt(i)];
        const out = [];
        for (let j = Files.offset; j < Files.offset + Files.rows.length; j++)
            if (Files.isSelected(j))
                out.push(pathAt(j));
        return out;
    }
    // Files dropped on folder `dir` (urls: the drop's); `action` Qt's.
    function dropOn(dir: string, urls: var, action: int, external: bool): bool {
        const paths = M.pathsOf(urls);
        drag = null;
        if (dir === "" || paths.length === 0)
            return false;
        settle();
        Files.run(M.drop(dir, paths, M.how(action, external)));
        return true;
    }

    // The menu.
    function openMenu(kind: string, x: real, y: real): void {
        menu = {
            kind: kind,
            x: x,
            y: y
        };
        menuCursor = -1;
        subOpen = -1;
        subCursor = -1;
    }
    function closeMenu(): void {
        menu = null;
        subOpen = -1;
    }
    // The pointer on a row: its submenu opens, another row closes it.
    function subHover(i: int): void {
        if (menuItems[i]?.sub !== undefined) {
            if (subOpen !== i) {
                subOpen = i;
                subCursor = -1;
            }
        } else {
            subOpen = -1;
        }
    }
    function subRun(j: int): void {
        const it = subItems[j];
        if (!it || it.head || it.off || it.disabled)
            return;
        closeMenu();
        FilesBar.run(it.run);
    }
    // An item runs its commands as its key would (help and the task list
    // are the window's); a section's name or an item not there yet does
    // nothing. `out`: the button at its end (eject).
    function menuRun(i: int): void {
        const it = menuItems[i];
        if (!it || it.head || it.off || it.disabled)
            return;
        if (it.sub !== undefined) {
            subOpen = i;
            subCursor = 0;
            return;
        }
        closeMenu();
        if (it.mode)
            FilesBar.searchMode = it.mode;
        FilesBar.run(it.run);
    }
    function menuOut(i: int): void {
        const it = menuItems[i];
        closeMenu();
        if (it?.out)
            FilesBar.run(it.out.run);
    }
    // A key while the menu is open: the list moves, Enter runs, Esc
    // closes; any other key closes it and works as usual (the hints are
    // those keys). True: taken.
    function menuKey(k: string): bool {
        if (menu === null)
            return false;
        if (k === "<Esc>" || k === "<C-[>" || k === "<C-c>") {
            closeMenu();
            return true;
        }
        const f = K.find(FilesLink.keymap.list ?? [], [k]);
        const run = f.exact?.run?.[0] ?? "";
        // In a submenu: its rows move, Enter or l runs, h goes back.
        if (subOpen >= 0 && subCursor >= 0) {
            if (k === "<Enter>" || k === "l" || k === "<Right>") {
                subRun(subCursor);
            } else if (k === "h" || k === "<Left>") {
                subCursor = -1;
                subOpen = -1;
            } else if (K.nameOf(run) === "arrow") {
                subCursor = K.arrow(subCursor, subItems.length, K.argsOf(run).args[0] ?? "0", subItems.length);
            } else {
                closeMenu();
                return false;
            }
            return true;
        }
        if (k === "<Enter>" || ((k === "l" || k === "<Right>") && menuItems[menuCursor]?.sub !== undefined)) {
            menuRun(menuCursor);
            return true;
        }
        if (K.nameOf(run) === "arrow") {
            const step = K.argsOf(run).args[0] ?? "0";
            subOpen = -1;
            menuCursor = menuCursor < 0 ? (step === "prev" || step === "bot" ? menuItems.length - 1 : 0) : K.arrow(menuCursor, menuItems.length, step, menuItems.length);
            return true;
        }
        closeMenu();
        return false;
    }

    // The path bar (Ctrl+L): a click on the folder's own crumb or beside
    // the crumbs.
    function pathBar(): void {
        settle();
        Files.run(["goto"]);
    }
    // A middle click in the input line: the primary selection there.
    function pasteAt(pos: int, text: string): void {
        const e = FilesKeys.editor;
        if (!e || text === "")
            return;
        Ed.point(e, pos, null);
        Ed.run(e, "paste --before", text);
        FilesKeys.edited();
    }
    // The input line: a double click selects the word there, a triple
    // click all.
    function word(pos: int): void {
        const e = FilesKeys.editor;
        if (!e)
            return;
        const r = Ed.wordAt(e, pos);
        Ed.selectRange(e, r[0], r[1]);
        FilesKeys.editorRev += 1;
    }
    function selectAll(): void {
        const e = FilesKeys.editor;
        if (!e)
            return;
        Ed.selectRange(e, 0, e.value.length);
        FilesKeys.editorRev += 1;
    }
    // The input line: the caret to `pos`, or a selection from `from`.
    function caret(pos: int, from: var): void {
        const e = FilesKeys.editor;
        if (!e)
            return;
        Ed.point(e, pos, from);
        FilesKeys.editorRev += 1;
    }
}
