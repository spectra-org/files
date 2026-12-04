#!/usr/bin/env bash
# The file chooser, keys only (158): the real portal backend on the
# sandbox's private bus (never the session's, never its xdg-desktop-portal)
# and the real picker window (files-pick.qml) on a private Xvfb, driven by
# xdotool keys alone, no clicks. Inside tools/sandbox: temp HOME, private
# bus and runtime dir; the service limited to the sandbox's folders.
#   nix develop -c tools/files-live/picker.sh <outdir> [spectra-files binary]
# 1. SaveFile: the file is a row: r renames it, x cuts it, h j l go to
#    another folder, p puts it there, Enter saves; nothing is written.
# 2. SaveFile over an existing file: Enter on it, y; the old one in the trash.
# 3. OpenFile, multiple: Space Space Enter chooses two ("Open 2").
# 4. Esc with nothing to escape cancels.
# Prints PICKER OK when every answer is right; screenshots in <outdir>.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../lib/sandbox.sh"
sandbox_reexec "$0" "$@"
. "$here/limited.sh"

out=${1:?usage: picker.sh <outdir> [binary]}
bin=${2:-${CARGO_TARGET_DIR:-$here/../../target}/debug/spectra-files}
mkdir -p "$out"
cp "$bin" "$out/spectra-files"
bin=$out/spectra-files
shell=$(cd "$here/../../shell" && pwd)
export SPECTRA_FILES=$bin SPECTRA_FILES_SHELL_DIR=$shell PATH=$out:$PATH
pids=()
cleanup() { for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; }
trap cleanup EXIT

w=$HOME/work
mkdir -p "$w/docs" "$w/pics" "$XDG_DATA_HOME"
printf 'a\n' >"$w/docs/a.txt"
printf 'b\n' >"$w/docs/b.md"
printf 'old\n' >"$w/pics/old.png"
cd "$w"

spectra-files serve >"$out/service.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    spectra-files status >/dev/null 2>&1 && break
    sleep 0.1
done
assert_limited

. "$here/../lib/xvfb.sh"
xvfb_up 1400x900x24 "$out/xvfb.log"
pids+=("$XVFB_PID")
export DISPLAY=$XVFB_DISPLAY QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
SPECTRA_QS=$(command -v qs) spectra-files portal >"$out/portal.log" 2>&1 &
pids+=($!)
sleep 1

fail=0
check() {
    if [[ $2 == *"$3"* ]]; then
        echo "ok   $1"
    else
        echo "FAIL $1: wanted $3 in: $2"
        fail=1
    fi
}
call() {
    gdbus call --session --timeout 30 --dest org.freedesktop.impl.portal.desktop.spectra.files \
        --object-path /org/freedesktop/portal/desktop \
        --method "org.freedesktop.impl.portal.FileChooser.$1" \
        "/org/freedesktop/portal/desktop/request/1_1/t$RANDOM" org.example.App "" "$2" "$3"
}
# A path as the portal's bytes (ay, NUL-ended).
ay() {
    printf '<@ay [%s byte 0x00]>' "$(printf '%s' "$1" | od -An -tx1 -v | tr -s ' \n' ' ' | sed 's/^ //; s/\([0-9a-f][0-9a-f]\) */byte 0x\1, /g')"
}
keys() {
    for k in "$@"; do
        xdotool key --clearmodifiers "$k"
        sleep 0.2
    done
    sleep 0.6
}
# Runs a portal call, waits for its window titled $2, shoots it, types keys.
pick() {
    local method=$1 title=$2 opts=$3 shot=$4
    shift 4
    call "$method" "$title" "$opts" >"$out/answer.txt" 2>&1 &
    local asker=$! win=""
    for _ in $(seq 100); do
        win=$(xdotool search --name "^$title\$" 2>/dev/null | head -n 1 || true)
        [ -n "$win" ] && break
        sleep 0.1
    done
    [ -n "$win" ] || {
        echo "FAIL no window $title" >&2
        return 1
    }
    xdotool windowfocus --sync "$win"
    sleep 1.2
    "$@"
    import -window root "$out/$shot.png" 2>/dev/null || true
    keys Return
    wait "$asker" || true
    cat "$out/answer.txt"
}

echo "== 1. SaveFile: r, x, h j l, p, Enter"
save1() {
    # The stem's end is the caret: type "-edit", Enter.
    keys r minus e d i t Return
    keys x h j l p
}
a=$(pick SaveFile "Save Image" "{'current_name': <'sunset.png'>, 'current_folder': $(ay "$w/docs")}" save-moved save1)
check "saved in pics as sunset-edit.png" "$a" "file://$w/pics/sunset-edit.png"
check "nothing written" "$(ls "$w/docs" "$w/pics" | tr '\n' ' ')" "old.png"
[ ! -e "$w/pics/sunset-edit.png" ] && [ ! -e "$w/docs/sunset.png" ] || {
    echo "FAIL a file was written"
    fail=1
}

echo "== 2. SaveFile over old.png: j Enter y"
call SaveFile "Save Again" "{'current_name': <'new.png'>}" >"$out/answer.txt" 2>&1 &
asker=$!
for _ in $(seq 100); do
    win=$(xdotool search --name '^Save Again$' 2>/dev/null | head -n 1 || true)
    [ -n "$win" ] && break
    sleep 0.1
done
xdotool windowfocus --sync "$win"
sleep 1.2
# Opens in pics (the last folder): the row, then old.png.
keys j Return
import -window root "$out/save-over.png" 2>/dev/null || true
keys y
wait "$asker" || true
a=$(cat "$out/answer.txt")
check "saved over old.png" "$a" "file://$w/pics/old.png"
check "old.png in the trash" "$(ls "$XDG_DATA_HOME/Trash/files" 2>/dev/null)" "old.png"

echo "== 3. OpenFile, multiple: Space Space Enter"
open3() { keys space space; }
a=$(pick OpenFile "Upload" "{'multiple': <true>, 'current_folder': $(ay "$w/docs")}" open-two open3)
check "two files" "$a" "file://$w/docs/a.txt"
check "two files" "$a" "file://$w/docs/b.md"

echo "== 4. Esc cancels"
call OpenFile "Cancel Me" "{}" >"$out/answer.txt" 2>&1 &
asker=$!
for _ in $(seq 100); do
    win=$(xdotool search --name '^Cancel Me$' 2>/dev/null | head -n 1 || true)
    [ -n "$win" ] && break
    sleep 0.1
done
xdotool windowfocus --sync "$win"
sleep 1.2
keys Escape
wait "$asker" || true
check "cancelled (1)" "$(cat "$out/answer.txt")" "(uint32 1,"
grep -E "TypeError|ReferenceError" "$out/portal.log" "$out/service.log" || true
[ "$fail" = 0 ] && echo "PICKER OK" || {
    echo "PICKER FAILED"
    exit 1
}
