.pragma library

// A fuzzy matcher in fzf's manner (its v1 algorithm and bonuses, simplified)
// for the fuzzy lists (`z`, `Z`; later help search and completions). Pure
// functions: tools/files-keys-test runs them.
//   terms(query) -> [{t, exact}]: words, all must match (fzf's extended
//     search: AND); smart case per word
//   match(text, low, term) -> {score, pos} | null
//   rank(texts, lows, query, pool, limit, sorted) -> {top: [{i, score,
//     pos}], all: [indices matching]}: the best `limit`, best first (ties:
//     the list's own order); not `sorted`: the first `limit` in the
//     list's order (zoxide's, as its fzf runs with --no-sort)

var scoreMatch = 16;
var gapStart = -3;
var gapExtend = -1;
var bonusBoundary = 8;
var bonusSlash = 10;
var bonusCamel = 7;
var bonusConsecutive = 4;
var bonusBase = 2;

function terms(query) {
    return String(query).split(/\s+/).filter(w => w !== "").map(w => ({
                t: w,
                exact: w !== w.toLowerCase()
            }));
}

function bonusAt(text, i) {
    if (i === 0)
        return bonusSlash;
    const p = text[i - 1], c = text[i];
    if (p === "/")
        return bonusSlash;
    if (p === " " || p === "_" || p === "-" || p === "." || p === "~")
        return bonusBoundary;
    if (p >= "a" && p <= "z" && c >= "A" && c <= "Z")
        return bonusCamel;
    return 0;
}

// One word against one text; `low` is the text in lower case.
function match(text, low, term) {
    const hay = term.exact ? text : low;
    const t = term.t;
    const m = t.length;
    if (m === 0)
        return {
            score: 0,
            pos: []
        };
    // Forward: the first place every character fits, in order (native
    // indexOf: the engine's own loops are slow).
    let end = -1;
    for (let k = 0; k < m; k++) {
        end = hay.indexOf(t[k], end + 1);
        if (end < 0)
            return null;
    }
    // Backward from there: the shortest span ending at `end`.
    let start = end;
    for (let k = m - 2; k >= 0; k--)
        start = hay.lastIndexOf(t[k], start - 1);
    // The positions in that span and the score.
    const pos = [];
    let score = 0, prev = -2, firstBonus = 0;
    const base = text.lastIndexOf("/", text.length - 2) + 1;
    let k = 0;
    for (let i = start; i <= end && k < m; i++) {
        if (hay[i] !== t[k])
            continue;
        let s = scoreMatch;
        const b = bonusAt(text, i);
        if (prev === i - 1) {
            s += Math.max(bonusConsecutive, firstBonus, b);
        } else {
            if (prev >= 0)
                s += gapStart + gapExtend * (i - prev - 2);
            firstBonus = b;
            s += b * 2;
        }
        if (i >= base)
            s += bonusBase;
        score += s;
        pos.push(i);
        prev = i;
        k++;
    }
    return {
        score: score,
        pos: pos
    };
}

// The texts at `pool` (all when null) matching `query`, the best `limit`
// of them first, and every index that matched (the next, longer query
// only looks at those).
function rank(texts, lows, query, pool, limit, sorted) {
    const ts = terms(query);
    const n = pool === null ? texts.length : pool.length;
    if (ts.length === 0) {
        const all = [];
        const top = [];
        for (let j = 0; j < n; j++) {
            const i = pool === null ? j : pool[j];
            all.push(i);
            if (top.length < limit)
                top.push({
                    i: i,
                    score: 0,
                    pos: []
                });
        }
        return {
            top: top,
            all: all
        };
    }
    const all = [];
    const top = [];
    for (let j = 0; j < n; j++) {
        const i = pool === null ? j : pool[j];
        let score = 0;
        let pos = [];
        let ok = true;
        for (const t of ts) {
            const r = match(texts[i], lows[i], t);
            if (r === null) {
                ok = false;
                break;
            }
            score += r.score;
            pos = pos.concat(r.pos);
        }
        if (!ok)
            continue;
        all.push(i);
        if (sorted === false) {
            if (top.length < limit)
                top.push({
                    i: i,
                    score: score,
                    pos: pos
                });
            continue;
        }
        // Shorter texts first among equals (fzf's tiebreak), then order.
        score -= texts[i].length / 1000;
        if (top.length === limit && score <= top[top.length - 1].score)
            continue;
        // Insert in order (best first; equal scores keep the list's order).
        let lo = 0, hi = top.length;
        while (lo < hi) {
            const mid = (lo + hi) >> 1;
            if (top[mid].score >= score)
                lo = mid + 1;
            else
                hi = mid;
        }
        top.splice(lo, 0, {
            i: i,
            score: score,
            pos: pos
        });
        if (top.length > limit)
            top.pop();
    }
    return {
        top: top,
        all: all
    };
}

// The text with the matched characters wrapped for Text.StyledText.
function marked(text, pos, open, close) {
    const at = {};
    for (const p of pos)
        at[p] = true;
    let out = "";
    let on = false;
    for (let i = 0; i < text.length; i++) {
        if (at[i] && !on) {
            out += open;
            on = true;
        } else if (!at[i] && on) {
            out += close;
            on = false;
        }
        const c = text[i];
        out += c === "&" ? "&amp;" : c === "<" ? "&lt;" : c === ">" ? "&gt;" : c;
    }
    return on ? out + close : out;
}
