.pragma library

// The list overlays' moves (Files' own `list` layer): one table for help,
// tasks, pick and confirm on top of their yazi layer, and the moves of the
// which popup. Pure functions: tools/files-keys-test runs them in qs.

// The layers that are lists.
var layers = ["help", "tasks", "pick", "confirm"];

function isList(layer) {
    return layers.includes(layer);
}

// A layer's bindings with the list's after them (the layer's win: K.find
// takes the first exact one); list ones are marked `list`.
function combine(own, list) {
    return own.concat(list.map(b => Object.assign({}, b, {
            list: true
        })));
}

// The search text of each row.
function texts(layer, rows) {
    return (rows ?? []).map(r => {
        if (typeof r === "string")
            return r;
        if (layer === "tasks")
            return r.title ?? "";
        // The settings page's rows.
        if (r.key !== undefined)
            return r.key + " " + r.value;
        return (r.on ?? []).join(" ") + " " + (r.desc ?? "") + " " + (r.run ?? []).join(" ");
    });
}

// Case-insensitive unless the query has a capital (yazi's smart case).
function hit(text, q) {
    if (q === "")
        return false;
    return q === q.toLowerCase() ? text.toLowerCase().includes(q) : text.includes(q);
}

// The next row matching `q` from `cursor` (`dir` 1 or -1; `here`: the
// cursor's own row counts), wrapping; -1 when none does.
function next(texts, q, cursor, dir, here) {
    const n = texts.length;
    if (n === 0)
        return -1;
    for (let i = here ? 0 : 1; i <= n; i++) {
        const j = (((cursor + dir * i) % n) + n) % n;
        if (hit(texts[j], q))
            return j;
    }
    return -1;
}

function count(texts, q) {
    return texts.filter(t => hit(t, q)).length;
}
