.pragma library

// The input line's editing, yazi's `[input]` layer: insert, normal, visual
// and replace modes, motions, the delete / yank operators with a motion
// (`d w`, `x`, `D`, `c c`), paste, undo / redo, case, kill, history. Pure:
// a state object in, the same object changed; tools/files-keys-test runs it.
// The register is the clipboard, as yazi's: `run` gets its text (`clip`)
// for a paste; after a yank or a cut `copied` holds what goes to it.
// On top, a desktop field's selection (164): `mark` to the cursor, made by
// Ctrl+A, Shift with a move or a drag; typing, a paste or a delete
// replaces it, `copy` and `cut` take it, any other move drops it.
//   make(value, cursor, history, all) -> state; run(state, command, clip)
//   state: value, cursor, mode (insert|normal|visual|replace), anchor,
//          op (a pending operator), reg (the yanked text), history, mark
//          (null: no selection); range(state) -> [from, to) or null

function make(value, cursor, history, all) {
    return {
        mark: (all ?? false) && (value ?? "") !== "" ? 0 : null,
        copied: null,
        value: value ?? "",
        cursor: Math.max(0, Math.min(cursor ?? 0, (value ?? "").length)),
        mode: "insert",
        anchor: 0,
        op: null,
        reg: "",
        undo: [],
        redo: [],
        history: history ?? [],
        hpos: (history ?? []).length
    };
}

function words(s) {
    return s.trim().split(/\s+/);
}

function kind(c, wide) {
    if (c === undefined || /\s/.test(c))
        return 0;
    if (wide)
        return 1;
    return /\w/.test(c) ? 1 : 2;
}

// w / W: the start of the next word; with end: e / E.
function forward(v, i, wide, end) {
    const n = v.length;
    if (end) {
        let j = i + 1;
        while (j < n && kind(v[j], wide) === 0)
            j++;
        const k = kind(v[j], wide);
        while (j + 1 < n && kind(v[j + 1], wide) === k)
            j++;
        return Math.min(j, n);
    }
    let j = i;
    const k = kind(v[j], wide);
    while (j < n && k !== 0 && kind(v[j], wide) === k)
        j++;
    while (j < n && kind(v[j], wide) === 0)
        j++;
    return j;
}

// b / B: the start of the current or previous word.
function backward(v, i, wide) {
    let j = i - 1;
    while (j > 0 && kind(v[j], wide) === 0)
        j--;
    const k = kind(v[j], wide);
    while (j > 0 && kind(v[j - 1], wide) === k)
        j--;
    return Math.max(0, j);
}

function save(s) {
    s.undo.push({
        value: s.value,
        cursor: s.cursor
    });
    if (s.undo.length > 100)
        s.undo.shift();
    s.redo = [];
}

function clampNormal(s) {
    const max = s.mode === "insert" ? s.value.length : Math.max(0, s.value.length - 1);
    s.cursor = Math.max(0, Math.min(s.cursor, max));
}

// Applies the pending operator (or the visual selection) to [a, b).
function apply(s, op, a, b) {
    const lo = Math.min(a, b), hi = Math.max(a, b);
    s.reg = s.value.slice(lo, hi);
    if (op.name === "yank" || op.cut)
        s.copied = s.reg;
    if (op.name === "delete") {
        save(s);
        s.value = s.value.slice(0, lo) + s.value.slice(hi);
        s.cursor = lo;
        s.mode = op.insert ? "insert" : "normal";
    } else {
        s.cursor = lo;
        s.mode = "normal";
    }
    s.op = null;
    clampNormal(s);
}

function move(s, to, inOperating) {
    to = Math.max(0, Math.min(to, s.value.length));
    if (s.op !== null) {
        const from = s.cursor;
        // An operator with a motion: the range up to (or through) the motion.
        apply(s, s.op, from, inOperating ? Math.max(to, from + 1) : to);
        return;
    }
    s.cursor = to;
    clampNormal(s);
}

function selection(s) {
    return [Math.min(s.anchor, s.cursor), Math.max(s.anchor, s.cursor) + 1];
}

// The desktop selection: [from, to), or null.
function marked(s) {
    if (s.mark === null || s.mark === undefined || s.mark === s.cursor)
        return null;
    return [Math.min(s.mark, s.cursor), Math.max(s.mark, s.cursor)];
}

// What a field draws as selected: vi's visual range or the desktop one.
function range(s) {
    if (!s)
        return null;
    if (s.mode === "visual")
        return selection(s);
    return marked(s);
}

// The selection taken out (undoable); the caret where it was.
function cutOut(s, r) {
    save(s);
    s.value = s.value.slice(0, r[0]) + s.value.slice(r[1]);
    s.cursor = r[0];
    s.mark = null;
}

// Pasted text as one line: no line breaks at its end, others as spaces.
function oneLine(t) {
    return String(t ?? "").replace(/[\r\n]+$/, "").replace(/\r?\n/g, " ");
}

// One command of the `[input]` layer (window-run; close and escape are the
// caller's: they end the input). `clip`: the clipboard's text, for a paste.
function run(s, cmd, clip) {
    const w = words(cmd);
    const name = w[0];
    s.copied = null;
    const opt0 = k => w.includes("--" + k);
    const sel = marked(s);
    switch (name) {
    case "select_all":
        s.mode = "insert";
        s.op = null;
        s.mark = s.value === "" ? null : 0;
        s.cursor = s.value.length;
        return s;
    case "copy":
    case "cut":
        {
            // vi's visual range too.
            const r = range(s);
            if (r) {
                s.reg = s.value.slice(r[0], r[1]);
                s.copied = s.reg;
                if (name === "cut") {
                    cutOut(s, r);
                    if (s.mode === "visual") {
                        s.mode = "normal";
                        clampNormal(s);
                    }
                }
            }
        }
        return s;
    case "move":
    case "forward":
    case "backward":
        if (opt0("select")) {
            s.mode = "insert";
            s.op = null;
            if (s.mark === null)
                s.mark = s.cursor;
        } else
            s.mark = null;
        break;
    case "paste":
        // Replaces the selection only when there is something to paste.
        if (sel && oneLine((clip ?? "") !== "" ? clip : s.reg) !== "") {
            cutOut(s, sel);
            s.mode = "insert";
        }
        s.mark = null;
        break;
    case "backspace":
    case "kill":
        if (sel) {
            cutOut(s, sel);
            return s;
        }
        break;
    default:
        s.mark = null;
    }
    const args = w.slice(1).filter(a => !a.startsWith("--"));
    const opt = k => w.includes("--" + k);
    const v = s.value;
    switch (name) {
    case "insert":
        s.mode = "insert";
        s.op = null;
        if (opt("append"))
            s.cursor = Math.min(s.cursor + 1, v.length);
        break;
    case "visual":
        s.mode = "visual";
        s.anchor = s.cursor;
        break;
    case "replace":
        s.mode = "replace";
        break;
    case "move":
        {
            const a = args[0] ?? "0";
            let to = s.cursor;
            if (a === "bol")
                to = 0;
            else if (a === "eol")
                to = v.length;
            else if (a === "first-char")
                to = v.length - v.trimStart().length;
            else
                to = s.cursor + (parseInt(a) || 0);
            move(s, to, opt("in-operating"));
        }
        break;
    case "forward":
        // While inserting (Ctrl+Right) the caret lands after the word.
        move(s, forward(v, s.cursor, args.includes("wide"), opt("end-of-word")) + ((s.op || s.mode === "insert") && opt("end-of-word") ? 1 : 0), false);
        break;
    case "backward":
        move(s, backward(v, s.cursor, args.includes("wide")), false);
        break;
    case "delete":
    case "yank":
        {
            const op = {
                name: name,
                insert: opt("insert"),
                cut: opt("cut")
            };
            if (s.mode === "visual") {
                const r = selection(s);
                apply(s, op, r[0], r[1]);
            } else if (s.op !== null && s.op.name === name) {
                // dd, yy, cc: the whole line.
                apply(s, s.op, 0, v.length);
            } else
                s.op = op;
        }
        break;
    case "paste":
        {
            const text = oneLine((clip ?? "") !== "" ? clip : s.reg);
            if (text === "")
                break;
            save(s);
            const at = opt("before") || s.value === "" ? s.cursor : Math.min(s.cursor + 1, s.value.length);
            s.value = s.value.slice(0, at) + text + s.value.slice(at);
            s.cursor = at + (s.mode === "insert" ? text.length : Math.max(0, text.length - 1));
            clampNormal(s);
        }
        break;
    case "undo":
        if (s.mode !== "visual" && s.undo.length > 0) {
            s.redo.push({
                value: s.value,
                cursor: s.cursor
            });
            const u = s.undo.pop();
            s.value = u.value;
            s.cursor = u.cursor;
            clampNormal(s);
        }
        break;
    case "redo":
        if (s.redo.length > 0) {
            s.undo.push({
                value: s.value,
                cursor: s.cursor
            });
            const r = s.redo.pop();
            s.value = r.value;
            s.cursor = r.cursor;
        }
        break;
    case "casefy":
        if (s.mode === "visual") {
            save(s);
            const r = selection(s);
            const part = v.slice(r[0], r[1]);
            s.value = v.slice(0, r[0]) + (args[0] === "upper" ? part.toUpperCase() : part.toLowerCase()) + v.slice(r[1]);
            s.mode = "normal";
            s.cursor = r[0];
        }
        break;
    case "backspace":
        save(s);
        if (opt("under")) {
            s.value = v.slice(0, s.cursor) + v.slice(s.cursor + 1);
        } else if (s.cursor > 0) {
            s.value = v.slice(0, s.cursor - 1) + v.slice(s.cursor);
            s.cursor -= 1;
        }
        break;
    case "kill":
        {
            save(s);
            const a = args[0];
            let lo = s.cursor, hi = s.cursor;
            if (a === "bol")
                lo = 0;
            else if (a === "eol")
                hi = v.length;
            else if (a === "backward")
                lo = backward(v, s.cursor, false);
            else if (a === "forward")
                hi = forward(v, s.cursor, false, true) + 1;
            hi = Math.min(hi, v.length);
            s.reg = v.slice(lo, hi);
            s.value = v.slice(0, lo) + v.slice(hi);
            s.cursor = lo;
        }
        break;
    case "recall":
        {
            const n = s.history.length;
            if (n === 0)
                break;
            s.hpos = Math.max(0, Math.min(n, s.hpos + (parseInt(args[0]) || 0)));
            s.value = s.hpos < n ? s.history[s.hpos] : "";
            s.cursor = s.value.length;
            clampNormal(s);
        }
        break;
    }
    return s;
}

// A typed character: inserted, or (replace mode) put over the one there.
function type(s, ch) {
    const sel = marked(s);
    if (sel)
        cutOut(s, sel);
    else
        save(s);
    if (s.mode === "replace") {
        s.value = s.value.slice(0, s.cursor) + ch + s.value.slice(s.cursor + 1);
        s.mode = "normal";
        return s;
    }
    s.value = s.value.slice(0, s.cursor) + ch + s.value.slice(s.cursor);
    s.cursor += ch.length;
    return s;
}

// The whole text replaced (a completion taken), undoable.
function replace(s, text) {
    save(s);
    s.value = text;
    s.cursor = text.length;
    s.mode = "insert";
    s.op = null;
    s.mark = null;
    return s;
}

// Esc: insert or visual goes to normal mode (true); in normal mode the
// input ends (false).
function escape(s) {
    s.mark = null;
    if (s.op !== null) {
        s.op = null;
        return true;
    }
    if (s.mode === "normal")
        return false;
    if (s.mode === "insert")
        s.cursor = Math.max(0, s.cursor - 1);
    s.mode = "normal";
    clampNormal(s);
    return true;
}

// The mouse: a click puts the caret before character `pos`; a drag from
// `from` selects what it went over: while inserting a desktop selection
// (typing replaces it), else vi's visual mode (d, y, c act on it). After a
// visual selection the next click goes back to insert mode.
function point(s, pos, from) {
    const n = s.value.length;
    const at = Math.max(0, Math.min(pos, n));
    s.op = null;
    if (from === undefined || from === null || from === at) {
        if (s.mode === "visual" && s.mouse)
            s.mode = "insert";
        s.mouse = false;
        s.mark = null;
        s.cursor = at;
        if (s.mode !== "insert")
            clampNormal(s);
        return s;
    }
    const f = Math.max(0, Math.min(from, n));
    if (s.mode === "insert") {
        s.mark = f;
        s.cursor = at;
        return s;
    }
    s.mode = "visual";
    s.mouse = true;
    s.anchor = at > f ? f : Math.max(0, f - 1);
    s.cursor = at > f ? at - 1 : at;
    return s;
}

// A desktop selection of [from, to) (a double click: a word; a triple
// click: all), the caret at its end.
function selectRange(s, from, to) {
    const n = s.value.length;
    s.op = null;
    s.mode = "insert";
    s.mark = Math.max(0, Math.min(from, n));
    s.cursor = Math.max(0, Math.min(to, n));
    if (s.mark === s.cursor)
        s.mark = null;
    return s;
}

// The word (or run of punctuation, or of blanks) at character `pos`.
function wordAt(s, pos) {
    const v = s.value;
    const i = Math.max(0, Math.min(pos < v.length ? pos : v.length - 1, v.length - 1));
    if (v === "")
        return [0, 0];
    const k = kind(v[i], false);
    let a = i, b = i + 1;
    while (a > 0 && kind(v[a - 1], false) === k)
        a--;
    while (b < v.length && kind(v[b], false) === k)
        b++;
    return [a, b];
}
