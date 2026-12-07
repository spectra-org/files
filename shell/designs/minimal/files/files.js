.pragma library

// Formatting for the files window: sizes, times, permissions, the scroll
// position, a path with ~.

function size(b) {
    if (b === undefined || b === null)
        return "";
    const u = ["B", "kB", "MB", "GB", "TB"];
    let v = b, i = 0;
    while (v >= 1000 && i < u.length - 1) {
        v /= 1000;
        i++;
    }
    return (i === 0 ? String(v) : v.toFixed(v < 10 ? 1 : 0)) + " " + u[i];
}

function time(secs) {
    if (!secs)
        return "";
    const d = new Date(secs * 1000);
    const p = n => String(n).padStart(2, "0");
    return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + " " + p(d.getHours()) + ":" + p(d.getMinutes());
}

// "drwxr-xr-x" from st_mode.
function perms(mode) {
    const t = (mode & 0o170000) === 0o040000 ? "d" : (mode & 0o170000) === 0o120000 ? "l" : "-";
    let s = t;
    for (const shift of [6, 3, 0]) {
        const b = (mode >> shift) & 7;
        s += (b & 4 ? "r" : "-") + (b & 2 ? "w" : "-") + (b & 1 ? "x" : "-");
    }
    return s;
}

// The text at a row's end for a linemode.
function linemode(row, mode) {
    if (!row)
        return "";
    switch (mode) {
    case "size":
        return row.d ? "" : size(row.s);
    case "mtime":
        return time(row.m);
    case "btime":
        return time(row.b);
    case "permissions":
        return perms(row.p ?? 0);
    case "owner":
        return row.o ?? "";
    }
    return "";
}

// yazi's Top / Bot / NN%.
function scroll(top, visible, count) {
    if (count <= visible || top <= 0)
        return "Top";
    if (top + visible >= count)
        return "Bot";
    return Math.round(top * 100 / (count - visible)) + "%";
}

// The folder's parent with ~ for home, and its name.
function split(path, home) {
    let p = path;
    if (home && (p === home || p.startsWith(home + "/")))
        p = "~" + p.slice(home.length);
    const i = p.lastIndexOf("/");
    if (i < 0)
        return ["", p];
    return [p.slice(0, i + 1), p.slice(i + 1) || "/"];
}

// The status line's owner and group beside the permissions: "me users"
// (names from the service; a number when the system has none).
function who(row) {
    if (!row)
        return "";
    return [row.o ?? "", row.g ?? ""].filter(s => s !== "").join(" ");
}

// A file's icon kind by its name alone (a fuzzy list's items have no row):
// the service's `fs/mime.rs` table (`kind_of`), executables aside.
var kinds = {
    image: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "avif", "jxl", "tif", "tiff", "ico"],
    video: ["mp4", "mkv", "webm", "mov", "avi", "m4v"],
    audio: ["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac"],
    archive: ["zip", "tar", "gz", "xz", "zst", "bz2", "7z", "rar", "tgz", "txz", "tbz2", "lzma", "cab", "cpio", "iso", "cbz", "cbr"],
    pdf: ["pdf"],
    text: ["md", "txt", "rst", "org", "log"],
    code: ["rs", "qml", "js", "ts", "py", "sh", "nix", "c", "h", "cpp", "go", "java", "lua", "fish", "toml", "json", "yaml", "yml", "html", "css"],
    doc: ["doc", "docx", "odt", "xls", "xlsx", "ods", "ppt", "pptx", "odp"],
    font: ["ttf", "otf", "woff", "woff2"]
};

function kindOf(name) {
    const base = String(name).split("/").pop();
    const i = base.lastIndexOf(".");
    if (i <= 0)
        return "file";
    const ext = base.slice(i + 1).toLowerCase();
    for (const k in kinds)
        if (kinds[k].includes(ext))
            return k;
    return "file";
}
