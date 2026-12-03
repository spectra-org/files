.pragma library

// yazi's key notation and sequence matching, for the files window. Pure
// functions: tools/files-keys-test runs them in qs.
//
// A key is yazi's notation: a printable character as typed ("a", "A", "~"),
// a named key in angle brackets ("<Enter>", "<Space>", "<F1>"), modifiers
// as C- A- S- in front ("<C-a>", "<A-x>", "<S-Enter>"); Shift is written
// only for named keys, a shifted letter with Ctrl is upper case ("<C-A>").
// A binding's `on` is a list: a sequence. There is no timeout (yazi has
// none): after a prefix the which popup waits for the next key.

var mod = {
    shift: 0x02000000,
    ctrl: 0x04000000,
    alt: 0x08000000,
    meta: 0x10000000
};
// [Qt key code, name] (pairs, not object keys: qmlformat rounds hex keys).
var named = [[0x20, "Space"], [0x01000000, "Esc"], [0x01000001, "Tab"], [0x01000002, "BackTab"], [0x01000003, "Backspace"], [0x01000004, "Enter"], [0x01000005, "Enter"], [0x01000006, "Insert"], [0x01000007, "Delete"], [0x01000010, "Home"], [0x01000011, "End"], [0x01000012, "Left"], [0x01000013, "Up"], [0x01000014, "Right"], [0x01000015, "Down"], [0x01000016, "PageUp"], [0x01000017, "PageDown"]];
var modifierKeys = [0x01000020, 0x01000021, 0x01000022, 0x01000023, 0x01001103];

function named_(key) {
    if (key >= 0x01000030 && key <= 0x0100003b)
        return "F" + (key - 0x01000030 + 1);
    const p = named.find(p => p[0] === key);
    return p ? p[1] : "";
}

// A Qt key event (key code, its text, modifiers) in yazi's notation; ""
// for a modifier alone, Super combinations (Hyprland's) and unknown keys.
function notation(key, text, mods) {
    if (modifierKeys.includes(key) || (mods & mod.meta))
        return "";
    const ctrl = (mods & mod.ctrl) !== 0;
    const alt = (mods & mod.alt) !== 0;
    const shift = (mods & mod.shift) !== 0;
    const n = named_(key);
    let pre = (ctrl ? "C-" : "") + (alt ? "A-" : "");
    if (n !== "") {
        // Shift+Tab arrives as BackTab already.
        if (shift && n !== "BackTab")
            pre += "S-";
        return "<" + pre + n + ">";
    }
    if (ctrl || alt) {
        let c = "";
        if (key >= 0x41 && key <= 0x5a)
            c = shift ? String.fromCharCode(key) : String.fromCharCode(key).toLowerCase();
        else if (key > 0x20 && key < 0x7f)
            c = String.fromCharCode(key);
        return c === "" ? "" : "<" + pre + c + ">";
    }
    if (text && text.length === 1 && text >= " ")
        return text === " " ? "<Space>" : text;
    return "";
}

// Whether a key types a character (the input line's insert mode).
function printable(k) {
    return k.length === 1 || k === "<Space>";
}

function same(a, b) {
    return a.length === b.length && a.every((x, i) => x === b[i]);
}

// The bindings for the keys so far: `exact` (the binding these keys are)
// and `more` (bindings these keys start).
function find(bindings, seq) {
    let exact = null;
    const more = [];
    for (const b of bindings) {
        const on = b.on ?? [];
        if (on.length < seq.length || !seq.every((k, i) => on[i] === k))
            continue;
        if (on.length === seq.length) {
            if (exact === null)
                exact = b;
        } else
            more.push(b);
    }
    return {
        exact: exact,
        more: more
    };
}

// A binding's keys for help and the which popup: "g g", "<C-a>".
function show(on) {
    return (on ?? []).join(" ");
}

// A command's name: "arrow" of "arrow next"; "tasks:show" stays whole.
function nameOf(run) {
    return String(run).trim().split(/\s+/)[0] ?? "";
}

function argsOf(run) {
    const w = String(run).trim().split(/\s+/);
    const opts = {};
    for (const a of w.slice(1).filter(a => a.startsWith("--"))) {
        const kv = a.slice(2).split("=");
        opts[kv[0]] = kv.length > 1 ? kv.slice(1).join("=") : "";
    }
    return {
        args: w.slice(1).filter(a => !a.startsWith("--")),
        opts: opts
    };
}

function flag(opts, k) {
    return k in opts && (opts[k] === "" || opts[k] === "yes" || opts[k] === "true");
}

// yazi's `arrow` on a list of `count` rows, `page` of them visible.
function arrow(cursor, count, step, page) {
    if (count <= 0)
        return 0;
    const last = count - 1;
    if (step === "prev")
        return (cursor - 1 + count) % count;
    if (step === "next")
        return (cursor + 1) % count;
    if (step === "top")
        return 0;
    if (step === "bot")
        return last;
    let d = 0;
    if (String(step).endsWith("%"))
        d = Math.trunc(parseInt(step) * Math.max(1, page) / 100);
    else
        d = parseInt(step) || 0;
    return Math.max(0, Math.min(last, cursor + d));
}

// The first visible row so the cursor keeps `off` rows from either edge.
function scrollTop(top, cursor, count, visible, off) {
    const so = Math.min(off, Math.floor((visible - 1) / 2));
    let t = top;
    if (cursor < t + so)
        t = cursor - so;
    if (cursor > t + visible - 1 - so)
        t = cursor - visible + 1 + so;
    return Math.max(0, Math.min(t, Math.max(0, count - visible)));
}
