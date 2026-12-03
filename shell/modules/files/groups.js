.pragma library

// Date groups in the current column (157, DG2): the service sends where
// each group starts (`[{s, l}]`, row indices); the column shows the first
// group's label pinned above the list and every later one as a label item
// before its first row. Labels are list items, never rows: the cursor,
// counts, visual ranges and the mouse only ever see rows, so every row
// index here maps to a list item and back. Pure: tools/files-keys-test
// runs them.
//   gs: the groups (empty: no groups, items are rows)

// Label items in the list (the first group's label is pinned instead).
function labels(gs) {
    return Math.max(0, (gs ?? []).length - 1);
}

function items(gs, count) {
    return count + (count > 0 ? labels(gs) : 0);
}

// The list item of row `i`.
function item(gs, i) {
    let n = 0;
    for (let k = 1; k < (gs ?? []).length && gs[k].s <= i; k++)
        n++;
    return i + n;
}

// List item `j`: {row, label} — a label item names its group and its
// `row` is the group's first row.
function at(gs, j) {
    const g = gs ?? [];
    for (let k = 1; k < g.length; k++) {
        const li = g[k].s + k - 1;
        if (j < li)
            return {
                row: j - (k - 1),
                label: ""
            };
        if (j === li)
            return {
                row: g[k].s,
                label: g[k].l
            };
    }
    return {
        row: j - labels(g),
        label: ""
    };
}

// The row for item `j`; a label gives the row after it (`down`) or before.
function rowOf(gs, j, down) {
    const a = at(gs, j);
    return a.label === "" || down ? a.row : a.row - 1;
}

// The group (index) row `i` is in.
function groupOf(gs, i) {
    const g = gs ?? [];
    let k = 0;
    while (k + 1 < g.length && g[k + 1].s <= i)
        k++;
    return k;
}

// The pinned label while item `j` is at the list's top: its row's group;
// a label item at the top still belongs to the group above it.
function pinned(gs, j) {
    const g = gs ?? [];
    if (g.length === 0)
        return "";
    const a = at(g, j);
    const k = groupOf(g, a.row);
    return g[a.label === "" ? k : Math.max(0, k - 1)].l;
}

// How many rows group `k` has.
function size(gs, k, count) {
    const g = gs ?? [];
    if (k < 0 || k >= g.length)
        return 0;
    return (k + 1 < g.length ? g[k + 1].s : count) - g[k].s;
}
