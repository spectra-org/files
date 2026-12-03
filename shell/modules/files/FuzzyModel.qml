import QtQuick
import "fuzzy.js" as Z

// A fuzzy list's state, fzf's way: the items, what is typed, the best
// matches and the cursor, with fzf's keys. No drawing and nothing of Files
// in it, so any list can use it (`z` and `Z` now; help search and
// completions later). Items may come in parts while `loading`; a longer
// query only looks at what the shorter one matched.
//   open(values, texts), append(values, texts, done), key(k) -> "" (not a
//   fuzzy key) | "taken" | "accept" | "cancel", value(): the value under
//   the cursor, at(i): the i-th shown match {text, pos, value}
//   query, cursor, top [{i, score, pos}], total, count, loading, rev
QtObject {
    id: root

    // Matches drawn at most (fzf draws all; nobody scrolls past these).
    property int limit: 500
    property int page: 10
    // Best first (fzf); false: the list's own order, only filtered.
    property bool sorted: true
    property var values: []
    property var texts: []
    property var lows: []
    property int count: 0
    property bool loading: false
    property string query: ""
    property int cursor: 0
    property var top: []
    property int total: 0
    // Bumped whenever `top` changes (the arrays are changed in place).
    property int rev: 0
    // What the last query matched (all of it, not only `top`).
    property var matched: []
    property string matchedQuery: ""
    // A big list is matched once typing pauses (its first scan takes a
    // while: ~1.5 µs an item); a small one at once.
    property int bigList: 20000
    readonly property Timer later: Timer {
        interval: 60
        onTriggered: root.refilter()
    }

    function open(vals: var, txts: var): void {
        later.stop();
        values = [];
        texts = [];
        lows = [];
        count = 0;
        query = "";
        cursor = 0;
        top = [];
        total = 0;
        matched = [];
        matchedQuery = "";
        loading = true;
        append(vals, txts, false);
    }

    // More items: only they are matched, then merged into the best.
    function append(vals: var, txts: var, done: bool): void {
        const from = values.length;
        for (let j = 0; j < vals.length; j++) {
            const t = String((txts ?? vals)[j]);
            values.push(vals[j]);
            texts.push(t);
            lows.push(t.toLowerCase());
        }
        count = values.length;
        if (done)
            loading = false;
        if (vals.length === 0 || later.running) {
            rev += 1;
            return;
        }
        const fresh = [];
        for (let i = from; i < count; i++)
            fresh.push(i);
        const r = Z.rank(texts, lows, query, fresh, limit, sorted);
        matched = matched.concat(r.all);
        top = top.concat(r.top).sort((a, b) => (sorted ? b.score - a.score : 0) || a.i - b.i).slice(0, limit);
        total = matched.length;
        rev += 1;
    }

    function refilter(): void {
        const narrower = matchedQuery !== "" && query.startsWith(matchedQuery);
        const r = Z.rank(texts, lows, query, narrower ? matched : null, limit, sorted);
        matched = r.all;
        matchedQuery = query;
        top = r.top;
        total = matched.length;
        cursor = 0;
        rev += 1;
    }

    function setQuery(q: string): void {
        if (q === query)
            return;
        query = q;
        if (count > bigList)
            later.restart();
        else
            refilter();
    }

    function at(i: int): var {
        const m = top[i];
        return m === undefined ? null : {
            text: texts[m.i],
            pos: m.pos,
            value: values[m.i]
        };
    }

    function value(): var {
        return at(cursor)?.value ?? null;
    }

    function move(d: int): void {
        cursor = Math.max(0, Math.min(top.length - 1, cursor + d));
    }

    // fzf's keys (yazi's notation); "" leaves the key to the caller.
    function key(k: string): string {
        switch (k) {
        case "<Enter>":
            if (later.running) {
                later.stop();
                refilter();
            }
            return "accept";
        case "<Esc>":
        case "<C-[>":
        case "<C-c>":
        case "<C-g>":
        case "<C-q>":
            return "cancel";
        case "<Down>":
        case "<C-j>":
        case "<C-n>":
            move(1);
            return "taken";
        case "<Up>":
        case "<C-k>":
        case "<C-p>":
            move(-1);
            return "taken";
        case "<PageDown>":
            move(page);
            return "taken";
        case "<PageUp>":
            move(-page);
            return "taken";
        case "<Home>":
            cursor = 0;
            return "taken";
        case "<End>":
            cursor = Math.max(0, top.length - 1);
            return "taken";
        case "<Backspace>":
        case "<C-h>":
            setQuery(query.slice(0, -1));
            return "taken";
        case "<C-u>":
            setQuery("");
            return "taken";
        case "<C-w>":
            setQuery(query.replace(/\S*\s*$/, ""));
            return "taken";
        }
        if (k.length === 1 || k === "<Space>") {
            setQuery(query + (k === "<Space>" ? " " : k));
            return "taken";
        }
        return "";
    }
}
